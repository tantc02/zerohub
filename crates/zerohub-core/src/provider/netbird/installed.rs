//! Finds the NetBird that the user installed without ZeroHub, and tells whether it is NetBird's.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The oldest one ZeroHub runs. Older ones start as well, down to 0.54, but have no way to keep
/// their routes apart (`NB_ROUTE_PROTO_FLAG`).
pub const MIN_INSTALLED: &str = "0.60.0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub path: PathBuf,
    /// Signed by NetBird. Otherwise it may come from Homebrew or be built by the user.
    pub official: bool,
    pub version: String,
}

/// On Windows an installed client cannot be shared: all of its daemons use one network adapter.
pub fn places() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["/usr/local/bin/netbird", "/Applications/NetBird.app/Contents/MacOS/netbird", "/opt/homebrew/bin/netbird"]
    } else {
        &[]
    }
}

/// The official one if there are several. Starts nothing.
pub fn find() -> Option<(PathBuf, bool)> {
    let found: Vec<_> = places().iter().map(PathBuf::from).filter(|p| p.is_file()).collect();
    let official = found.iter().find(|p| is_official(p)).cloned();
    official.map(|p| (p, true)).or_else(|| found.into_iter().next().map(|p| (p, false)))
}

/// Starts the program to ask for its version, so never call this as administrator.
pub fn look() -> Option<Installed> {
    let (path, official) = find()?;
    Some(Installed { version: version(&path)?, path, official })
}

/// Apple's rule for a Developer ID, and the team of NetBird GmbH.
const REQUIREMENT: &str = "=anchor apple generic \
    and certificate 1[field.1.2.840.113635.100.6.2.6] \
    and certificate leaf[field.1.2.840.113635.100.6.1.13] \
    and certificate leaf[subject.OU] = \"TA739QLA7A\"";

pub fn is_official(program: &Path) -> bool {
    cfg!(target_os = "macos")
        && Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "-R", REQUIREMENT])
            .arg(program)
            .output()
            .is_ok_and(|out| out.status.success())
}

/// What `netbird version` prints.
pub fn version(program: &Path) -> Option<String> {
    let mut command = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    let out = command.arg("version").output().ok()?;
    let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    // It ends up in the interface.
    (out.status.success() && !version.is_empty() && version.len() <= 40 && !version.contains(char::is_control)).then_some(version)
}

/// Whether `version` is `least` or newer. False for a build without a number.
pub fn is_at_least(version: &str, least: &str) -> bool {
    let numbers = |v: &str| v.trim().split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>();
    numbers(version).is_some_and(|v| Some(v) >= numbers(least))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_at_least("0.60.0\n", MIN_INSTALLED) && is_at_least("0.100.0", MIN_INSTALLED) && is_at_least("1.0.0", MIN_INSTALLED));
        assert!(!is_at_least("0.59.13", MIN_INSTALLED) && !is_at_least("development", MIN_INSTALLED) && !is_at_least("", MIN_INSTALLED));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_signature_of_someone_else_is_not_official() {
        assert!(!is_official(Path::new("/bin/ls")));
        assert!(!is_official(&std::env::current_exe().unwrap()));
        assert!(!is_official(Path::new("/nowhere")));
    }
}
