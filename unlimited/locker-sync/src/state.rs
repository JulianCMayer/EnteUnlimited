//! Zustandsdatei pro Root: der zuletzt gemeinsame Stand jeder Datei (ZIEL.md, "Änderungen und
//! Konflikte"). Sie liegt nicht im Sync-Ordner, sondern unter
//! `~/.local/state/ente-locker-sync/<root-id>.json`, und wird immer atomar geschrieben
//! (temporäre Datei, dann umbenennen).

use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::local::Key;

const FORMAT_VERSION: u32 = 1;
const APP_DIR: &str = "ente-locker-sync";

/// Stand einer Datei beim letzten erfolgreichen Abgleich.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub collection: String,
    pub title: String,
    /// SHA-256 (hex) des gemeinsamen Inhalts.
    pub sha256: String,
    /// Lokale Größe und Änderungszeit: sind beide gleich, gilt die Datei als unverändert und
    /// wird nicht neu gehasht.
    pub size: u64,
    pub mtime_ms: i64,
    pub server_id: i64,
    /// Nur für Server-Dateien ohne mitgeschriebenen Hash (z. B. aus der Locker-App) relevant.
    pub server_updation_time: i64,
}

impl Entry {
    pub fn key(&self) -> Key {
        Key { collection: self.collection.clone(), title: self.title.clone() }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnDisk {
    version: u32,
    root: String,
    user_id: i64,
    entries: Vec<Entry>,
}

pub struct SyncState {
    path: PathBuf,
    root: String,
    user_id: i64,
    pub entries: BTreeMap<Key, Entry>,
    changed: bool,
}

/// Kennung eines Roots für ein Konto: gleicher Ordner mit anderem Konto = anderer Zustand.
pub fn root_id(root: &Path, user_id: i64) -> String {
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let digest = Sha256::digest(format!("{user_id}\n{}", root.display()).as_bytes());
    hex::encode(&digest[..8])
}

fn state_dir() -> PathBuf {
    dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
}

/// Ablage für alte lokale Fassungen, bewusst außerhalb des Sync-Ordners.
pub fn versions_dir(root: &Path, user_id: i64) -> PathBuf {
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
        .join("versionen")
        .join(root_id(root, user_id))
}

impl SyncState {
    /// Lädt den Zustand. Fehlt die Datei, ist er leer. Ist sie kaputt, gibt es einen Fehler
    /// statt eines stillen Neuanfangs (sonst würde alles als "unbekannt" gelten).
    pub fn load(root: &Path, user_id: i64) -> Result<Self> {
        let path = state_dir().join(format!("{}.json", root_id(root, user_id)));
        let root_text = root.display().to_string();
        let mut state = Self { path: path.clone(), root: root_text, user_id, entries: BTreeMap::new(), changed: false };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(state),
            Err(error) => return Err(error).with_context(|| format!("{} nicht lesbar", path.display())),
        };
        let disk: OnDisk = serde_json::from_str(&text)
            .with_context(|| format!("Zustandsdatei {} ist beschädigt", path.display()))?;
        if disk.version != FORMAT_VERSION {
            bail!("Zustandsdatei {} hat unbekanntes Format {}", path.display(), disk.version);
        }
        state.entries = disk.entries.into_iter().map(|e| (e.key(), e)).collect();
        Ok(state)
    }

    pub fn get(&self, key: &Key) -> Option<&Entry> {
        self.entries.get(key)
    }

    pub fn set(&mut self, entry: Entry) {
        if self.entries.get(&entry.key()) != Some(&entry) {
            self.entries.insert(entry.key(), entry);
            self.changed = true;
        }
    }

    pub fn remove(&mut self, key: &Key) {
        self.changed |= self.entries.remove(key).is_some();
    }

    pub fn save_if_changed(&mut self) -> Result<()> {
        if self.changed {
            self.save()?;
            self.changed = false;
        }
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        let dir = self.path.parent().context("Zustandsordner fehlt")?;
        fs::create_dir_all(dir)?;
        let disk = OnDisk {
            version: FORMAT_VERSION,
            root: self.root.clone(),
            user_id: self.user_id,
            entries: self.entries.values().cloned().collect(),
        };
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&serde_json::to_vec_pretty(&disk)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

/// Änderungszeit in Millisekunden.
pub fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64)
}

/// Heutiges Datum (UTC) als `JJJJ-MM-TT`, ohne zusätzliche Abhängigkeit.
pub fn today() -> String {
    let (y, m, d, _) = civil_now();
    format!("{y:04}-{m:02}-{d:02}")
}

/// Zeitstempel (UTC) für Dateinamen: `JJJJ-MM-TT HH-MM-SS`.
pub fn stamp() -> String {
    let (y, m, d, secs) = civil_now();
    format!("{y:04}-{m:02}-{d:02} {:02}-{:02}-{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

fn civil_now() -> (i64, u32, u32, i64) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (days, secs) = (now.div_euclid(86_400), now.rem_euclid(86_400));
    // Algorithmus "civil_from_days" (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_looks_plausible() {
        let today = today();
        assert_eq!(today.len(), 10);
        assert!(today.starts_with("20"));
    }

    #[test]
    fn root_id_depends_on_account() {
        let root = Path::new("/tmp");
        assert_ne!(root_id(root, 1), root_id(root, 2));
        assert_eq!(root_id(root, 1), root_id(root, 1));
    }
}
