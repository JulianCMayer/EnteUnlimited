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

/// Vermerk an einer Konflikt-Kopie (LOG-PLAN.md, Teil 2, J): die Kopie bleibt als
/// „Konflikt-Kopie“ sichtbar, bis die Person „Erledigt“ wählt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictNote {
    /// Tag und Titel der Kopie.
    pub collection: String,
    pub title: String,
    /// Titel der Datei, zu der der Konflikt gehört (gleicher Tag).
    pub original: String,
    /// Tag des Konflikts (`JJJJ-MM-TT`).
    pub date: String,
}

impl ConflictNote {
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
    /// Neu in M8; ältere Dateien haben das Feld nicht (gleiches Format, kein Versionssprung).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conflicts: Vec<ConflictNote>,
}

pub struct SyncState {
    path: PathBuf,
    root: String,
    user_id: i64,
    pub entries: BTreeMap<Key, Entry>,
    /// Konflikt-Kopien, nach Schlüssel der Kopie.
    pub conflicts: BTreeMap<Key, ConflictNote>,
    changed: bool,
}

/// Kennung eines Roots für ein Konto: gleicher Ordner mit anderem Konto = anderer Zustand.
pub fn root_id(root: &Path, user_id: i64) -> String {
    let root = match fs::canonicalize(root) {
        Ok(path) => path,
        Err(error) => {
            // Folge: andere Root-ID, also eine andere (meist leere) Zustandsdatei.
            tracing::warn!(
                "Ordner {} nicht auflösbar ({error}); Root-ID wird aus dem Pfad wie angegeben gebildet",
                crate::logging::tilde(root)
            );
            root.to_path_buf()
        }
    };
    let digest = Sha256::digest(format!("{user_id}\n{}", root.display()).as_bytes());
    hex::encode(&digest[..8])
}

pub fn state_dir() -> PathBuf {
    dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .unwrap_or_else(|| {
            warn_fallback("Zustandsordner");
            PathBuf::from(".")
        })
        .join(APP_DIR)
}

/// Einmal pro Lauf warnen, wenn kein Home-Ordner bekannt ist und in `.` abgelegt wird.
fn warn_fallback(what: &str) {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let here = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
        tracing::warn!("{what}: kein Home-Ordner bekannt, weiche auf den aktuellen Ordner {here} aus");
    }
}

/// Datenordner der App (`~/.local/share/ente-locker-sync`).
pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .unwrap_or_else(|| {
            warn_fallback("Datenordner");
            PathBuf::from(".")
        })
        .join(APP_DIR)
}

/// Ablage für alte lokale Fassungen, bewusst außerhalb des Sync-Ordners.
pub fn versions_dir(root: &Path, user_id: i64) -> PathBuf {
    data_dir().join("versionen").join(root_id(root, user_id))
}

/// Legt die Zustandsdatei eines Roots beiseite (umbenennen, nie löschen), z. B. beim Entfernen
/// eines Kontos: Beim Wiederanschließen wird dann frisch gehasht und verglichen (ZIEL.md 8).
pub fn set_aside(root: &Path, user_id: i64) -> Result<Option<PathBuf>> {
    let path = state_dir().join(format!("{}.json", root_id(root, user_id)));
    if !path.exists() {
        return Ok(None);
    }
    let target = path.with_file_name(format!("{}.json.entfernt-{}", root_id(root, user_id), stamp().replace(' ', "_")));
    fs::rename(&path, &target).with_context(|| format!("{} konnte nicht beiseitegelegt werden", path.display()))?;
    Ok(Some(target))
}

impl SyncState {
    /// Lädt den Zustand. Fehlt die Datei, ist er leer. Ist sie kaputt, gibt es einen Fehler
    /// statt eines stillen Neuanfangs (sonst würde alles als "unbekannt" gelten).
    pub fn load(root: &Path, user_id: i64) -> Result<Self> {
        let path = state_dir().join(format!("{}.json", root_id(root, user_id)));
        let state = Self::load_from(path.clone(), root, user_id)?;
        tracing::info!(
            "Zustand geladen: {} ({} Einträge, {} Konflikt-Kopien)",
            crate::logging::tilde(&path),
            state.entries.len(),
            state.conflicts.len()
        );
        Ok(state)
    }

    /// Zustandsdatei mit vorgegebenem Pfad (für Tests).
    pub fn load_from(path: PathBuf, root: &Path, user_id: i64) -> Result<Self> {
        let root_text = root.display().to_string();
        let mut state = Self {
            path: path.clone(),
            root: root_text,
            user_id,
            entries: BTreeMap::new(),
            conflicts: BTreeMap::new(),
            changed: false,
        };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                tracing::info!("Noch keine Zustandsdatei {} (erster Abgleich)", crate::logging::tilde(&path));
                return Ok(state);
            }
            Err(error) => return Err(error).with_context(|| format!("{} nicht lesbar", path.display())),
        };
        let disk: OnDisk = serde_json::from_str(&text)
            .with_context(|| format!("Zustandsdatei {} ist beschädigt", path.display()))?;
        if disk.version != FORMAT_VERSION {
            bail!("Zustandsdatei {} hat unbekanntes Format {}", path.display(), disk.version);
        }
        state.entries = disk.entries.into_iter().map(|e| (e.key(), e)).collect();
        state.conflicts = disk.conflicts.into_iter().map(|c| (c.key(), c)).collect();
        Ok(state)
    }

    /// Gibt es schon eine Zustandsdatei (also einen früheren Abgleich)?
    pub fn exists(root: &Path, user_id: i64) -> bool {
        state_dir().join(format!("{}.json", root_id(root, user_id))).exists()
    }

    pub fn add_conflict(&mut self, note: ConflictNote) {
        self.conflicts.insert(note.key(), note);
        self.changed = true;
    }

    /// „Erledigt“: nur der Vermerk geht, die Datei bleibt.
    pub fn remove_conflict(&mut self, key: &Key) -> bool {
        let removed = self.conflicts.remove(key).is_some();
        self.changed |= removed;
        removed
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
            conflicts: self.conflicts.values().cloned().collect(),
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

/// Jetzt als ISO 8601 in UTC, z. B. `2026-12-21T07:31:05Z`.
pub fn iso_now() -> String {
    iso_from_secs(now_secs())
}

/// Millisekunden seit 1970 als ISO 8601 in UTC.
pub fn iso_from_ms(ms: i64) -> String {
    iso_from_secs(ms.div_euclid(1000))
}

fn iso_from_secs(secs: i64) -> String {
    let (y, m, d, s) = civil(secs);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Jetzt in Millisekunden seit 1970.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn civil_now() -> (i64, u32, u32, i64) {
    civil(now_secs())
}

fn civil(now: i64) -> (i64, u32, u32, i64) {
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
    fn iso_is_correct() {
        assert_eq!(iso_from_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_ms(1_766_302_265_000), "2025-12-21T07:31:05Z");
    }

    #[test]
    fn conflict_notes_roundtrip_and_old_files_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        // Alte Datei ohne `conflicts`.
        fs::write(&path, r#"{"version":1,"root":"/r","userId":1,"entries":[]}"#).unwrap();
        let mut state = SyncState::load_from(path.clone(), Path::new("/r"), 1).unwrap();
        assert!(state.conflicts.is_empty());
        let note = ConflictNote {
            collection: "Tag".into(),
            title: "a (Konflikt 2026-12-21).txt".into(),
            original: "a.txt".into(),
            date: "2026-12-21".into(),
        };
        state.add_conflict(note.clone());
        state.save_if_changed().unwrap();
        let mut again = SyncState::load_from(path.clone(), Path::new("/r"), 1).unwrap();
        assert_eq!(again.conflicts.get(&note.key()), Some(&note));
        assert!(again.remove_conflict(&note.key()));
        again.save_if_changed().unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("conflicts"));
    }

    #[test]
    fn root_id_depends_on_account() {
        let root = Path::new("/tmp");
        assert_ne!(root_id(root, 1), root_id(root, 2));
        assert_eq!(root_id(root, 1), root_id(root, 1));
    }
}
