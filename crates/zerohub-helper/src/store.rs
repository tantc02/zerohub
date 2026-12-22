//! What the helper keeps on disk: the networks and the choices between them.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use zerohub_core::ipc::write_private;
use zerohub_core::model::{Network, Preferences, Provider};

/// The first port tried for a new network. An installed NetBird uses the one before it.
const FIRST_PORT: u16 = 51821;

#[derive(Default, Serialize, Deserialize)]
pub struct Data {
    pub networks: Vec<Network>,
    #[serde(default)]
    pub preferences: Preferences,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum File {
    Current(Data),
    /// The first version stored only the list.
    List(Vec<Network>),
}

pub struct Store {
    file: PathBuf,
    pub data: Data,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = dir.join("networks.json");
        let data = match std::fs::read(&file) {
            Ok(text) => match serde_json::from_slice(&text).with_context(|| format!("read {}", file.display()))? {
                File::Current(data) => data,
                File::List(networks) => Data { networks, ..Default::default() },
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e).with_context(|| format!("read {}", file.display())),
        };
        // Ids name directories that are deleted as root.
        for net in &data.networks {
            ensure!(is_id(&net.id), "{} contains an invalid network id", file.display());
        }
        Ok(Self { file, data })
    }

    pub fn save(&self) -> Result<()> {
        write_private(&self.file, &serde_json::to_vec_pretty(&self.data)?)
    }

    pub fn get(&mut self, id: &str) -> Result<&mut Network> {
        self.data.networks.iter_mut().find(|n| n.id == id).context("no such network")
    }

    pub fn free_slot(&self, capacity: u32) -> Option<u32> {
        (1..=capacity).find(|slot| self.data.networks.iter().all(|n| n.slot != *slot))
    }

    /// Moves networks whose slot is beyond `capacity` to free ones. The caller made sure they fit.
    pub fn fit_slots(&mut self, provider: Provider, capacity: u32) {
        while let Some(at) = self.data.networks.iter().position(|n| n.provider == provider && n.slot > capacity) {
            let Some(slot) = self.free_slot(capacity) else { return };
            self.data.networks[at].slot = slot;
        }
    }

    pub fn free_port(&self) -> Option<u16> {
        (FIRST_PORT..=u16::MAX)
            .filter(|port| self.data.networks.iter().all(|n| n.wg_port != *port))
            .find(|port| std::net::UdpSocket::bind(("0.0.0.0", *port)).is_ok())
    }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_owned()
}

fn is_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_first_format_and_refuses_paths_as_ids() {
        let dir = std::env::temp_dir().join(format!("zerohub-store-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("networks.json");
        let list = r#"[{"id":"2b7e6a05ee5c","name":"A","management_url":"https://a.b","slot":1,"wg_port":60000,"client_routes":true,"enabled":true}]"#;
        std::fs::write(&file, list).unwrap();
        let mut store = Store::open(&dir).unwrap();
        assert_eq!(store.free_slot(2), Some(2));
        assert_eq!(store.free_slot(1), None);
        store.data.networks[0].slot = 7;
        store.fit_slots(Provider::Netbird, 2);
        assert_eq!(store.data.networks[0].slot, 1);
        store.save().unwrap();
        assert_eq!(Store::open(&dir).unwrap().data.networks.len(), 1);
        std::fs::write(&file, list.replace("2b7e6a05ee5c", "../../../etc")).unwrap();
        assert!(Store::open(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
