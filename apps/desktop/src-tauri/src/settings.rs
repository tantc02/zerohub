//! Preferences of the interface. Networks and their options belong to the helper.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use zerohub_core::ipc::write_private;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Clear,
    #[default]
    Regular,
    Solid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub material: Material,
    pub density: Density,
    pub refraction: bool,
    pub tray: bool,
    pub notify: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            material: Material::default(),
            density: Density::default(),
            refraction: true,
            tray: true,
            notify: true,
        }
    }
}

const FILE: &str = "settings.json";

/// Unreadable settings are only preferences, so they fall back to the defaults.
pub fn load(app: &AppHandle) -> Settings {
    let read = || serde_json::from_slice(&std::fs::read(app.path().app_config_dir().ok()?.join(FILE)).ok()?).ok();
    read().unwrap_or_default()
}

pub fn save(app: &AppHandle, settings: &Settings) -> anyhow::Result<()> {
    let dir = app.path().app_config_dir()?;
    std::fs::create_dir_all(&dir)?;
    write_private(&dir.join(FILE), &serde_json::to_vec_pretty(settings)?)
}
