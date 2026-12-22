//! Writes DNS rules to the host. Every key starts with `ZeroHub-`, which NetBird never touches.

use anyhow::Result;
use zerohub_core::dns::DnsPlan;

/// Domains per key. Both systems cap the size of one entry; NetBird uses the same number.
const BATCH: usize = 50;

pub fn apply(id: &str, plan: &DnsPlan) -> Result<()> {
    imp::clear(&format!("ZeroHub-{id}-"))?;
    for (i, domains) in plan.domains.chunks(BATCH).enumerate() {
        imp::set(&format!("ZeroHub-{id}-{i}"), &plan.server.to_string(), domains)?;
    }
    imp::flush();
    Ok(())
}

pub fn clear(id: &str) -> Result<()> {
    imp::clear(&format!("ZeroHub-{id}-"))?;
    imp::flush();
    Ok(())
}

/// Removes what an earlier run may have left behind.
pub fn clear_all() -> Result<()> {
    imp::clear("ZeroHub-")
}

#[cfg(target_os = "macos")]
mod imp {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use anyhow::{Result, ensure};

    fn scutil(script: &str) -> Result<String> {
        let mut child =
            Command::new("/usr/sbin/scutil").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        child.stdin.take().expect("piped").write_all(script.as_bytes())?;
        let out = child.wait_with_output()?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        // scutil reports a refused change as text and still exits with 0.
        ensure!(out.status.success() && !text.contains("Permission denied"), "scutil failed: {}", text.trim());
        Ok(text)
    }

    pub fn set(key: &str, server: &str, domains: &[String]) -> Result<()> {
        // scutil takes at most 100 words and about 2000 bytes per line; one value per line
        // would replace the array, so long batches are split over more keys.
        let mut part = 0;
        let mut rest = domains;
        while !rest.is_empty() {
            let mut len = 0;
            let take = rest.iter().take_while(|d| { len += d.len() + 1; len <= 1500 }).count().max(1);
            let (now, later) = rest.split_at(take);
            scutil(&format!(
                "d.init\nd.add ServerAddresses * {server}\nd.add SupplementalMatchDomains * {}\n\
                 d.add SupplementalMatchDomainsNoSearch # 1\nset State:/Network/Service/{key}-{part}/DNS\nquit\n",
                now.join(" ")
            ))?;
            rest = later;
            part += 1;
        }
        Ok(())
    }

    pub fn clear(prefix: &str) -> Result<()> {
        let listed = scutil(&format!("list State:/Network/Service/{prefix}.*\nquit\n"))?;
        let removals: String =
            listed.lines().filter_map(|l| l.split_once(" = ")).map(|(_, key)| format!("remove {}\n", key.trim())).collect();
        if !removals.is_empty() {
            scutil(&format!("{removals}quit\n"))?;
        }
        Ok(())
    }

    pub fn flush() {
        let _ = Command::new("/usr/bin/dscacheutil").arg("-flushcache").status();
    }
}

#[cfg(windows)]
mod imp {
    use std::process::Command;

    use anyhow::{Context, Result};
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ, REG_OPTION_VOLATILE};

    /// Name Resolution Policy Table rules of this machine, and those of group policy. When the
    /// second key exists, Windows ignores the first.
    const LOCAL: &str = r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig";
    const POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient\DnsPolicyConfig";

    fn hklm() -> RegKey {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    }

    pub fn set(key: &str, server: &str, domains: &[String]) -> Result<()> {
        // A leading dot matches the domain and everything below it.
        let names: Vec<String> = domains.iter().map(|d| format!(".{d}")).collect();
        let policy = hklm().open_subkey_with_flags(POLICY, KEY_READ).is_ok();
        for root in [Some(LOCAL), policy.then_some(POLICY)].into_iter().flatten() {
            // Volatile: gone after a reboot, like the tunnel.
            let (rule, _) = hklm()
                .create_subkey_with_options_flags(format!(r"{root}\{key}"), REG_OPTION_VOLATILE, KEY_ALL_ACCESS)
                .with_context(|| format!("create DNS rule {key}"))?;
            rule.set_value("Version", &2u32)?;
            rule.set_value("Name", &names)?;
            rule.set_value("GenericDNSServers", &server)?;
            // The server list is the part of the rule that counts.
            rule.set_value("ConfigOptions", &8u32)?;
        }
        Ok(())
    }

    pub fn clear(prefix: &str) -> Result<()> {
        for root in [LOCAL, POLICY] {
            let Ok(root) = hklm().open_subkey_with_flags(root, KEY_ALL_ACCESS) else { continue };
            let names: Vec<String> = root.enum_keys().flatten().filter(|n| n.starts_with(prefix)).collect();
            for name in names {
                root.delete_subkey_all(&name).with_context(|| format!("remove DNS rule {name}"))?;
            }
        }
        Ok(())
    }

    pub fn flush() {
        let _ = Command::new(r"C:\Windows\System32\ipconfig.exe").arg("/flushdns").output();
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
compile_error!("ZeroHub supports macOS and Windows");
