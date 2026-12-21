//! Einstellungen der App (ohne Geheimnisse): Server und Sync-Ordner.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const DEFAULT_SERVER: &str = "https://api.enten.download";

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub server: String,
    pub folder: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            server: DEFAULT_SERVER.into(),
            folder: dirs::document_dir()
                .map(|d| d.join("EnteLocker").to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }
}

fn path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Konfigurationsordner nicht gefunden")?
        .join("ente-locker-sync")
        .join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .ok()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}
