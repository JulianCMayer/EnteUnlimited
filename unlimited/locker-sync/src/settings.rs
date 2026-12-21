//! Einstellungen der App (ohne Geheimnisse): Konten, je Konto ein Root und die Tag-Auswahl
//! (ZIEL.md, Grundsätze 1–2, „Technik/Daten“). Format v2; die frühere Einstellung mit einem
//! Server und einem Ordner (v1) wird beim ersten Start übernommen (`load_or_migrate`).

use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{account, local, state};

pub const DEFAULT_SERVER: &str = "https://api.enten.download";
pub const VERSION: u32 = 2;
const APP_DIR: &str = "ente-locker-sync";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// Ordner aus der alten Einstellung, der beim ersten neuen Konto als Root vorgeschlagen wird.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_root: Option<String>,
    /// „Ausführlich protokollieren“ bis zu diesem Zeitpunkt (ms seit 1970); geht nach 24 h aus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbose_until: Option<i64>,
    /// Wie oft der Hintergrunddienst ganz abgleicht.
    #[serde(default)]
    pub schedule: Schedule,
}

impl Default for Settings {
    fn default() -> Self {
        Self { version: VERSION, accounts: Vec::new(), suggested_root: None, verbose_until: None, schedule: Schedule::default() }
    }
}

/// Takt des Hintergrund-Abgleichs (im Fenster wählbar, vom Dienst vor jedem Warten gelesen).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Schedule {
    EveryMinute,
    #[default]
    TenMinutes,
    Hourly,
    /// Einmal am Tag um 0 Uhr Ortszeit; lokale Änderungen lösen dann keinen Abgleich aus.
    Midnight,
}

impl Schedule {
    pub const ALL: [Schedule; 4] = [Schedule::EveryMinute, Schedule::TenMinutes, Schedule::Hourly, Schedule::Midnight];

    pub fn label(self) -> &'static str {
        match self {
            Schedule::EveryMinute => "jede Minute",
            Schedule::TenMinutes => "alle 10 Minuten",
            Schedule::Hourly => "jede Stunde",
            Schedule::Midnight => "einmal um Mitternacht",
        }
    }

    /// Lösen lokale Änderungen (nach der Ruhezeit) sofort einen Abgleich aus?
    pub fn follows_changes(self) -> bool {
        self != Schedule::Midnight
    }

    /// Nächster ganzer Abgleich (ms seit 1970). `last`: Beginn des letzten ganzen Abgleichs.
    pub fn next_ms(self, last: Option<i64>, now: i64) -> i64 {
        let every = |minutes: i64| last.map_or(now, |l| l + minutes * 60_000);
        match self {
            Schedule::EveryMinute => every(1),
            Schedule::TenMinutes => every(10),
            Schedule::Hourly => every(60),
            Schedule::Midnight => next_local_midnight_ms(now),
        }
    }
}

/// Nächste Mitternacht in Ortszeit nach `now` (ms seit 1970), Sommerzeit beachtet.
pub fn next_local_midnight_ms(now: i64) -> i64 {
    let secs = now.div_euclid(1000) as libc::time_t;
    // SAFETY: `localtime_r` und `mktime` schreiben nur in die übergebene, gültige Struktur.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return (now.div_euclid(86_400_000) + 1) * 86_400_000;
        }
        tm.tm_mday += 1;
        tm.tm_hour = 0;
        tm.tm_min = 0;
        tm.tm_sec = 0;
        tm.tm_isdst = -1;
        let t = libc::mktime(&mut tm);
        if t == -1 { (now.div_euclid(86_400_000) + 1) * 86_400_000 } else { i64::from(t) * 1000 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Zufällige Kennung; Name des Schlüsselbund-Eintrags. Nie die E-Mail.
    pub id: String,
    pub email: String,
    pub server: String,
    /// Anzeigename (vorbelegt mit dem Teil der E-Mail vor `@`).
    pub name: String,
    /// Benutzer-ID auf dem Server; Teil der Root-ID (`state::root_id`).
    pub user_id: i64,
    #[serde(default)]
    pub tags: TagSelection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<Root>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Root {
    pub path: String,
    /// Herunterladen ist zunächst aus (ZIEL.md, „Was die App kann“ 4).
    #[serde(default)]
    pub download: bool,
    #[serde(default)]
    pub paused: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TagMode {
    /// Alle Haupt-Tags außer denen in der Liste; neue Tags sind dabei.
    #[default]
    AllExcept,
    /// Nur die Haupt-Tags in der Liste.
    OnlyThese,
}

/// Tag-Auswahl eines Kontos auf oberster Ebene (ZIEL.md, „Was die App kann“ 3).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TagSelection {
    #[serde(default)]
    pub mode: TagMode,
    #[serde(default)]
    pub list: BTreeSet<String>,
}

/// Haupt-Tag: erster Pfadteil (`Familie/Archiv/2024` → `Familie`).
pub fn main_tag(tag: &str) -> &str {
    tag.split('/').next().unwrap_or(tag)
}

impl TagSelection {
    /// Wird dieser Tag (ganzer Pfad) synchronisiert?
    pub fn includes(&self, tag: &str) -> bool {
        let listed = self.list.contains(main_tag(tag));
        match self.mode {
            TagMode::AllExcept => !listed,
            TagMode::OnlyThese => listed,
        }
    }

    /// Ist alles ausgewählt (keine Einschränkung)?
    pub fn is_all(&self) -> bool {
        self.mode == TagMode::AllExcept && self.list.is_empty()
    }

    /// Haupt-Tag an- oder abwählen, unabhängig vom Modus.
    pub fn set(&mut self, main: &str, included: bool) {
        let listed = match self.mode {
            TagMode::AllExcept => !included,
            TagMode::OnlyThese => included,
        };
        if listed {
            self.list.insert(main.to_owned());
        } else {
            self.list.remove(main);
        }
    }

    /// Modus wechseln, ohne die aktuelle Auswahl der bekannten Haupt-Tags zu ändern.
    pub fn switch_mode(&mut self, mode: TagMode, known: &BTreeSet<String>) {
        if mode == self.mode {
            return;
        }
        let included: BTreeSet<String> = known.iter().filter(|t| self.includes(t)).cloned().collect();
        self.mode = mode;
        self.list = match mode {
            TagMode::AllExcept => known.difference(&included).cloned().collect(),
            TagMode::OnlyThese => included,
        };
    }
}

/// Frühere Einstellung (v1): ein Server, ein Ordner.
#[derive(Deserialize, Debug, PartialEq)]
pub struct V1 {
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub folder: String,
}

/// Was auf der Platte liegt.
#[derive(Debug, PartialEq)]
pub enum OnDisk {
    Missing,
    V1(V1),
    V2(Settings),
}

pub fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("ENTE_LOCKER_SYNC_CONFIG") {
        ensure!(!dir.is_empty(), "ENTE_LOCKER_SYNC_CONFIG darf nicht leer sein");
        return Ok(dir.into());
    }
    Ok(dirs::config_dir().context("Konfigurationsordner nicht gefunden")?.join(APP_DIR))
}

pub fn path() -> Result<PathBuf> {
    Ok(config_dir()?.join("settings.json"))
}

/// Liest die Datei. Eine kaputte Datei ist ein Fehler, nie ein stiller Neuanfang.
pub fn read(path: &Path) -> Result<OnDisk> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(OnDisk::Missing),
        Err(error) => return Err(error).with_context(|| format!("{} nicht lesbar", path.display())),
    };
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).with_context(|| format!("Einstellungen {} sind beschädigt", path.display()))?;
    match value.get("version").and_then(|v| v.as_u64()) {
        None => Ok(OnDisk::V1(
            serde_json::from_value(value).with_context(|| format!("Einstellungen {} sind beschädigt", path.display()))?,
        )),
        Some(v) if v == u64::from(VERSION) => Ok(OnDisk::V2(
            serde_json::from_value(value).with_context(|| format!("Einstellungen {} sind beschädigt", path.display()))?,
        )),
        Some(v) => bail!("Einstellungen {} haben unbekanntes Format {v}", path.display()),
    }
}

/// Atomar schreiben (temporäre Datei, dann umbenennen).
pub fn write(path: &Path, settings: &Settings) -> Result<()> {
    let dir = path.parent().context("Konfigurationsordner fehlt")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&serde_json::to_vec_pretty(settings)?)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Neue zufällige Konto-ID (16 Hex-Zeichen).
pub fn new_id() -> String {
    hex::encode(ente_core::crypto::random_bytes(8))
}

/// Anzeigename aus der E-Mail: Teil vor `@`.
pub fn default_name(email: &str) -> String {
    email.split('@').next().unwrap_or(email).to_owned()
}

/// Übernimmt eine v1-Einstellung. `legacy` ist der alte Schlüsselbund-Eintrag mit der neuen ID.
/// Der übernommene Root lädt nicht herunter (Entscheidung 2026-12-21).
pub fn from_v1(v1: &V1, legacy: Option<(&str, &account::Stored)>) -> Settings {
    let folder = v1.folder.trim();
    match legacy {
        Some((id, stored)) => Settings {
            version: VERSION,
            accounts: vec![Account {
                id: id.to_owned(),
                email: stored.email.clone(),
                server: stored.origin.clone(),
                name: default_name(&stored.email),
                user_id: stored.user_id,
                tags: TagSelection::default(),
                root: (!folder.is_empty()).then(|| Root { path: folder.to_owned(), download: false, paused: false }),
            }],
            suggested_root: None,
            verbose_until: None,
            schedule: Schedule::default(),
        },
        None => Settings {
            version: VERSION,
            accounts: Vec::new(),
            suggested_root: (!folder.is_empty()).then(|| folder.to_owned()),
            verbose_until: None,
            schedule: Schedule::default(),
        },
    }
}

/// Lädt die Einstellungen und übernimmt beim ersten Start die alte Einstellung samt
/// Schlüsselbund-Eintrag. Blockierend (Schlüsselbund): in `spawn_blocking` aufrufen.
/// Gibt zusätzlich Hinweise für das Protokoll zurück.
pub fn load_or_migrate() -> Result<(Settings, Vec<String>)> {
    let path = path()?;
    let mut notes = Vec::new();
    let v1 = match read(&path)? {
        OnDisk::V2(settings) => return Ok((settings, notes)),
        // Ohne Datei gibt es nichts umzuziehen. Der alte Schlüsselbund-Eintrag wird nur zusammen
        // mit einer v1-Datei übernommen (die alte Version schrieb sie bei jeder Anmeldung).
        OnDisk::Missing => return Ok((Settings::default(), notes)),
        OnDisk::V1(v1) => {
            let backup = path.with_file_name("settings.v1.json");
            if !backup.exists() {
                fs::copy(&path, &backup).with_context(|| format!("Sicherung {} fehlgeschlagen", backup.display()))?;
                notes.push(format!("Alte Einstellungen gesichert unter {}", backup.display()));
            }
            v1
        }
    };
    let legacy = account::load_legacy()?;
    let settings = match &legacy {
        Some(stored) => {
            let id = new_id();
            account::save(&id, stored)?;
            let back = account::load(&id)?.context("Konto ließ sich im Schlüsselbund nicht zurücklesen")?;
            ensure!(
                serde_json::to_vec(&back)? == serde_json::to_vec(stored)?,
                "Konto im Schlüsselbund weicht nach dem Kopieren ab; alter Eintrag bleibt"
            );
            let settings = from_v1(&v1, Some((&id, stored)));
            write(&path, &settings)?;
            account::forget_legacy()?;
            notes.push(format!("Konto {} übernommen (Herunterladen ist aus)", stored.email));
            settings
        }
        None => {
            let settings = from_v1(&v1, None);
            write(&path, &settings)?;
            notes.push("Einstellungen auf Format 2 umgestellt (kein gespeichertes Konto)".into());
            settings
        }
    };
    Ok((settings, notes))
}

impl Settings {
    /// Nur lesen, ohne Umzug (Kommandozeile mit Ente-CLI-Login).
    pub fn load_v2() -> Result<Option<Self>> {
        Ok(match read(&path()?)? {
            OnDisk::V2(settings) => Some(settings),
            _ => None,
        })
    }

    pub fn save(&self) -> Result<()> {
        write(&path()?, self)
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn account_mut(&mut self, id: &str) -> Result<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id).context("Konto nicht gefunden")
    }

    /// Vorhandenes Konto für eine Anmeldung: gleiche Benutzer-ID oder gleiche E-Mail auf
    /// demselben Server. Jedes Konto gibt es nur einmal.
    pub fn find_login(&self, user_id: i64, email: &str, server: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| {
            (a.user_id == user_id && same_server(&a.server, server))
                || (a.email.eq_ignore_ascii_case(email) && same_server(&a.server, server))
        })
    }

    /// Konto per Anzeigename, E-Mail oder ID (Kommandozeile). Ohne Angabe: das einzige Konto.
    pub fn select(&self, wanted: Option<&str>) -> Result<&Account> {
        match wanted {
            Some(w) => self
                .accounts
                .iter()
                .find(|a| a.id == w || a.name == w || a.email.eq_ignore_ascii_case(w))
                .with_context(|| format!("Kein Konto {w:?} eingerichtet")),
            None => match self.accounts.as_slice() {
                [only] => Ok(only),
                [] => bail!("Noch kein Konto eingerichtet (im Fenster anmelden)"),
                _ => bail!("Mehrere Konten eingerichtet; --account NAME angeben"),
            },
        }
    }

    /// Prüft einen neuen Root für ein Konto (Grundsatz 1) und gibt den kanonischen Pfad zurück:
    /// vorhandener Ordner, nicht gleich einem anderen Root, nicht darin und keiner darin,
    /// nicht in den Ordnern der App.
    pub fn check_root(&self, account_id: &str, path: &Path) -> Result<PathBuf> {
        ensure!(path.is_dir(), "{} ist kein vorhandener Ordner", path.display());
        let candidate = fs::canonicalize(path).with_context(|| format!("{} nicht erreichbar", path.display()))?;
        for app_dir in [state::state_dir(), state::data_dir(), config_dir()?] {
            let app_dir = fs::canonicalize(&app_dir).unwrap_or(app_dir);
            ensure!(
                !candidate.starts_with(&app_dir) && !app_dir.starts_with(&candidate),
                "{} enthält Daten der App selbst und kann nicht abgeglichen werden",
                candidate.display()
            );
        }
        for other in &self.accounts {
            if other.id == account_id {
                continue;
            }
            let Some(root) = &other.root else { continue };
            let existing = fs::canonicalize(&root.path).unwrap_or_else(|_| PathBuf::from(&root.path));
            ensure!(
                candidate != existing,
                "{} ist schon der Ordner von Konto {}",
                candidate.display(),
                other.name
            );
            ensure!(
                !candidate.starts_with(&existing),
                "{} liegt im Ordner von Konto {} ({})",
                candidate.display(),
                other.name,
                existing.display()
            );
            ensure!(
                !existing.starts_with(&candidate),
                "Im Ordner {} liegt schon der Ordner von Konto {} ({})",
                candidate.display(),
                other.name,
                existing.display()
            );
        }
        Ok(candidate)
    }
}

fn same_server(a: &str, b: &str) -> bool {
    a.trim_end_matches('/').eq_ignore_ascii_case(b.trim_end_matches('/'))
}

/// Haupt-Tags aus einer Liste von Tags (für die Auswahl im Fenster); `Uncategorized` zuletzt.
pub fn main_tags<'a>(tags: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    tags.into_iter().map(|t| main_tag(t).to_owned()).collect()
}

/// Ist `tag` der Tag für Dateien direkt im Root?
pub fn is_default_tag(tag: &str) -> bool {
    tag == local::DEFAULT_COLLECTION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_next_run() {
        let now = 1_766_300_000_000; // 2025-12-21
        assert_eq!(Schedule::TenMinutes.next_ms(None, now), now, "ohne letzten Lauf sofort");
        assert_eq!(Schedule::EveryMinute.next_ms(Some(now), now), now + 60_000);
        assert_eq!(Schedule::TenMinutes.next_ms(Some(now), now), now + 600_000);
        assert_eq!(Schedule::Hourly.next_ms(Some(now - 1000), now), now - 1000 + 3_600_000);
        let midnight = Schedule::Midnight.next_ms(Some(now), now);
        assert!(midnight > now && midnight <= now + 25 * 3_600_000);
        assert_eq!(midnight % 1000, 0);
        // Genau um Mitternacht geht es zur nächsten.
        assert!(next_local_midnight_ms(midnight) > midnight + 22 * 3_600_000);
        assert!(!Schedule::Midnight.follows_changes() && Schedule::Hourly.follows_changes());
    }

    #[test]
    fn schedule_defaults_when_missing() {
        let s: Settings = serde_json::from_str(r#"{"version":2}"#).unwrap();
        assert_eq!(s.schedule, Schedule::TenMinutes);
        let json = serde_json::to_string(&Settings { schedule: Schedule::Midnight, ..Default::default() }).unwrap();
        assert!(json.contains(r#""schedule":"midnight""#));
    }

    fn stored() -> account::Stored {
        account::Stored {
            origin: "https://api.example.org".into(),
            email: "anna@example.org".into(),
            user_id: 42,
            token: vec![1],
            master_key: vec![2],
            recovery_key: vec![3],
            secret_key: vec![4],
            pq_key_attributes: None,
        }
    }

    fn account(id: &str, root: Option<&Path>) -> Account {
        Account {
            id: id.into(),
            email: format!("{id}@example.org"),
            server: DEFAULT_SERVER.into(),
            name: id.into(),
            user_id: id.len() as i64,
            tags: TagSelection::default(),
            root: root.map(|p| Root { path: p.display().to_string(), download: false, paused: false }),
        }
    }

    #[test]
    fn read_detects_versions_and_damage() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        assert_eq!(read(&file).unwrap(), OnDisk::Missing);
        fs::write(&file, r#"{"server":"https://x","folder":"/home/a/Locker"}"#).unwrap();
        assert_eq!(read(&file).unwrap(), OnDisk::V1(V1 { server: "https://x".into(), folder: "/home/a/Locker".into() }));
        fs::write(&file, "{kaputt").unwrap();
        assert!(read(&file).is_err());
        fs::write(&file, r#"{"version":9}"#).unwrap();
        assert!(read(&file).is_err());
        let settings = Settings { accounts: vec![account("a", None)], ..Default::default() };
        write(&file, &settings).unwrap();
        assert_eq!(read(&file).unwrap(), OnDisk::V2(settings));
    }

    #[test]
    fn migration_with_and_without_keyring_entry() {
        let v1 = V1 { server: DEFAULT_SERVER.into(), folder: "/home/a/Locker".into() };
        let s = from_v1(&v1, Some(("abc", &stored())));
        assert_eq!(s.accounts.len(), 1);
        let a = &s.accounts[0];
        assert_eq!((a.id.as_str(), a.email.as_str(), a.user_id, a.name.as_str()), ("abc", "anna@example.org", 42, "anna"));
        assert_eq!(a.server, "https://api.example.org");
        assert_eq!(a.root, Some(Root { path: "/home/a/Locker".into(), download: false, paused: false }));
        assert!(a.tags.is_all());
        assert_eq!(s.suggested_root, None);

        let s = from_v1(&v1, None);
        assert!(s.accounts.is_empty());
        assert_eq!(s.suggested_root.as_deref(), Some("/home/a/Locker"));

        let empty = V1 { server: String::new(), folder: String::new() };
        assert_eq!(from_v1(&empty, Some(("abc", &stored()))).accounts[0].root, None);
    }

    #[test]
    fn root_id_unchanged_by_migration() {
        // Die Root-ID hängt nur an Pfad und Benutzer-ID; beides bleibt beim Umzug gleich.
        let v1 = V1 { server: DEFAULT_SERVER.into(), folder: "/tmp".into() };
        let s = from_v1(&v1, Some(("abc", &stored())));
        let a = &s.accounts[0];
        let path = Path::new(&a.root.as_ref().unwrap().path);
        assert_eq!(state::root_id(path, a.user_id), state::root_id(Path::new("/tmp"), 42));
    }

    #[test]
    fn root_rules() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let inner = a.join("innen");
        let b = dir.path().join("b");
        for d in [&inner, &b] {
            fs::create_dir_all(d).unwrap();
        }
        let settings = Settings { accounts: vec![account("x", Some(&a)), account("yy", None)], ..Default::default() };
        // Gleicher Ordner, darin, darüber: abgelehnt.
        assert!(settings.check_root("yy", &a).is_err());
        assert!(settings.check_root("yy", &inner).is_err());
        assert!(settings.check_root("yy", dir.path()).is_err());
        // Über einen anderen Weg (`..`) zum selben Ordner: abgelehnt.
        assert!(settings.check_root("yy", &inner.join("..")).is_err());
        // Eigener Root darf neu gesetzt werden, anderer Ordner ist frei.
        assert!(settings.check_root("x", &a).is_ok());
        assert_eq!(settings.check_root("yy", &b).unwrap(), fs::canonicalize(&b).unwrap());
        // Kein Ordner: abgelehnt.
        assert!(settings.check_root("yy", &dir.path().join("fehlt")).is_err());
    }

    #[test]
    fn account_only_once() {
        let mut settings = Settings::default();
        settings.accounts.push(Account { user_id: 7, ..account("a", None) });
        assert!(settings.find_login(7, "neu@example.org", &format!("{DEFAULT_SERVER}/")).is_some());
        assert!(settings.find_login(8, "A@example.org", DEFAULT_SERVER).is_some());
        assert!(settings.find_login(8, "b@example.org", DEFAULT_SERVER).is_none());
        assert!(settings.find_login(7, "a@example.org", "https://anders.example").is_none());
    }

    #[test]
    fn select_account() {
        let mut settings = Settings::default();
        assert!(settings.select(None).is_err());
        settings.accounts.push(account("anna", None));
        assert_eq!(settings.select(None).unwrap().id, "anna");
        settings.accounts.push(account("ben", None));
        assert!(settings.select(None).is_err());
        assert_eq!(settings.select(Some("BEN@example.org")).unwrap().id, "ben");
        assert!(settings.select(Some("carla")).is_err());
    }

    #[test]
    fn tag_selection() {
        let mut sel = TagSelection::default();
        assert!(sel.includes("Familie/Archiv/2024"));
        assert!(sel.includes("Uncategorized"));
        sel.set("Familie", false);
        assert!(!sel.includes("Familie"));
        assert!(!sel.includes("Familie/Archiv/2024"));
        assert!(sel.includes("Familienfotos"), "nur ganzer erster Pfadteil zählt");
        assert!(sel.includes("Neu"), "neue Tags sind im Modus „alle außer“ dabei");

        let known: BTreeSet<String> = ["Familie", "Steuer", "Uncategorized"].map(String::from).into();
        sel.switch_mode(TagMode::OnlyThese, &known);
        assert_eq!(sel.list, ["Steuer", "Uncategorized"].map(String::from).into());
        assert!(!sel.includes("Familie/x"));
        assert!(sel.includes("Steuer/2025"));
        assert!(!sel.includes("Neu"), "im Modus „nur diese“ sind neue Tags nicht dabei");
        sel.set("Familie", true);
        sel.switch_mode(TagMode::AllExcept, &known);
        assert!(sel.is_all());
    }

    #[test]
    fn settings_json_shape() {
        let mut a = account("abc", Some(Path::new("/home/a/Locker")));
        a.tags.set("Privat", false);
        let s = Settings { accounts: vec![a], ..Default::default() };
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["version"], 2);
        assert_eq!(json["accounts"][0]["userId"], 3);
        assert_eq!(json["accounts"][0]["tags"]["mode"], "allExcept");
        assert_eq!(json["accounts"][0]["tags"]["list"][0], "Privat");
        assert_eq!(json["accounts"][0]["root"]["download"], false);
    }
}
