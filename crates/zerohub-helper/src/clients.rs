//! The programs that run the networks: which copy is used, and whether it is in place.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use anyhow::{Result, bail};
use zerohub_core::model::Choice;
use zerohub_core::provider::Binary;
use zerohub_core::provider::netbird::installed;

use crate::platform;

#[derive(Default)]
pub struct Clients {
    /// Development only: this program instead of any other.
    fixed: Option<PathBuf>,
    /// One look at a time, because a look may replace the copy.
    looking: Mutex<()>,
    /// The version of a file, by its path and time of change.
    seen: Mutex<Option<(PathBuf, SystemTime, Option<String>)>>,
}

impl Clients {
    pub fn fixed(program: PathBuf) -> Self {
        Self { fixed: Some(program), ..Default::default() }
    }

    /// For installations from before there was a choice, and until the first setup made one.
    pub fn default_choice(&self) -> Choice {
        let managed = self.fixed.is_none() && platform::client_file(Choice::Managed).is_some_and(|f| f.is_file());
        if managed || cfg!(windows) { Choice::Managed } else { Choice::Installed }
    }

    /// The program to start, brought up to date with the user's own if that is the choice.
    pub fn binary(&self, choice: Choice) -> Result<Binary> {
        let _one = self.looking.lock().unwrap_or_else(|p| p.into_inner());
        let bundled = choice == Choice::Managed;
        if choice == Choice::Off {
            bail!("NetBird is turned off");
        }
        if let Some(path) = &self.fixed {
            return Ok(Binary { path: path.clone(), bundled });
        }
        let path = if bundled { platform::managed_client()? } else { platform::installed_client()? };
        Ok(Binary { path, bundled })
    }

    /// Asked every second, so the program is started only after its file changed.
    pub fn version(&self, choice: Choice) -> Option<String> {
        let path = self.fixed.clone().filter(|_| choice != Choice::Off).or_else(|| platform::ready_client(choice))?;
        let changed = path.metadata().ok()?.modified().ok()?;
        let mut seen = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((p, at, version)) = &*seen
            && *p == path
            && *at == changed
        {
            return version.clone();
        }
        let version = installed::version(&path);
        *seen = Some((path, changed, version.clone()));
        version
    }

    /// Deletes ZeroHub's copy after it went out of use.
    pub fn forget(&self, choice: Choice) -> Result<()> {
        let _one = self.looking.lock().unwrap_or_else(|p| p.into_inner());
        if self.fixed.is_some() { Ok(()) } else { platform::remove_client(choice) }
    }
}
