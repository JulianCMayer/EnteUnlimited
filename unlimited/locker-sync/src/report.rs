//! Fehlerbericht (LOG-PLAN.md, Teil 1, E): eine ZIP-Datei mit Log, Systeminfo, Einstellungen
//! ohne Geheimnisse, Statusdateien und Zusammenfassungen der Zustandsdateien. Vor dem Packen
//! läuft die Redaktion noch einmal über jede Textdatei; auf Wunsch werden Datei- und
//! Ordnernamen durch Pseudonyme ersetzt (gleicher Name → gleiches Pseudonym im ganzen Bericht).
//!
//! Läuft ohne Anmeldung, ohne Netz und ohne Fenster.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use crate::{logging, settings, state, status_file};

/// Logdateien der letzten so vielen Tage.
pub const LOG_DAYS: u64 = 14;
/// Höchstens so viele Bytes Log im Bericht (neueste zuerst).
pub const LOG_MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Kürzere Namen werden nicht ersetzt (zu viele Fehltreffer, z. B. „a“ oder „Bild“).
pub const MIN_NAME_CHARS: usize = 4;

/// Wem die Datei geschickt werden soll: bewusst ohne Namen und Adressen (Entscheidung 6).
pub const RECIPIENT: &str = "die Person, die Locker-Sync für Sie eingerichtet hat";

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Datei- und Ordnernamen unkenntlich machen.
    pub hide_names: bool,
    /// Ganze Zustandsdateien beilegen (nur CLI, für schwere Fälle).
    pub with_state: bool,
    /// „Was ist passiert?“ aus dem Dialog.
    pub note: String,
    /// Ziel-Ordner; Standard Schreibtisch, sonst Home.
    pub target_dir: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Report {
    pub path: PathBuf,
    /// Kurzfassung von `pruefung.txt`.
    pub check: Vec<String>,
}

/// Ordner, in den der Bericht gelegt wird.
pub fn default_dir() -> PathBuf {
    dirs::desktop_dir()
        .filter(|d| d.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Datei- und Ordnernamen durch stabile Pseudonyme ersetzen (HMAC-artig: SHA-256 mit Zufallssalz).
pub struct Pseudonyms {
    salt: [u8; 16],
    /// Name → Pseudonym, längste zuerst ersetzt.
    map: Vec<(String, String)>,
    /// Zu kurze Namen, die nicht ersetzt werden.
    pub skipped_short: usize,
}

impl Pseudonyms {
    pub fn new(salt: [u8; 16]) -> Self {
        Self { salt, map: Vec::new(), skipped_short: 0 }
    }

    fn hash(&self, name: &str) -> String {
        let mut h = Sha256::new();
        h.update(self.salt);
        h.update(name.as_bytes());
        hex::encode(&h.finalize()[..3])
    }

    /// Pseudonym für einen Dateinamen: Endung und Länge bleiben sichtbar.
    pub fn file(&self, title: &str) -> String {
        let len = title.chars().count();
        match title.rsplit_once('.').filter(|(stem, ext)| !stem.is_empty() && !ext.is_empty() && ext.len() <= 8) {
            Some((_, ext)) => format!("datei-{}-{len}z.{ext}", self.hash(title)),
            None => format!("datei-{}-{len}z", self.hash(title)),
        }
    }

    pub fn folder(&self, name: &str) -> String {
        format!("ordner-{}", self.hash(name))
    }

    /// Bekannte Namen aufnehmen: Tag-Pfad (jede Stufe) und Dateiname.
    pub fn add(&mut self, collection: &str, title: &str) {
        for part in collection.split('/') {
            self.push(part, false);
        }
        self.push(title, true);
    }

    fn push(&mut self, name: &str, is_file: bool) {
        if name.chars().count() < MIN_NAME_CHARS {
            if !name.is_empty() {
                self.skipped_short += 1;
            }
            return;
        }
        if self.map.iter().any(|(n, _)| n == name) {
            return;
        }
        let pseudo = if is_file { self.file(name) } else { self.folder(name) };
        self.map.push((name.to_owned(), pseudo));
    }

    /// Ersetzt alle bekannten Namen (längste zuerst); gibt die Zahl der Ersetzungen zurück.
    pub fn apply(&mut self, text: &str) -> (String, usize) {
        self.map.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()).then(a.0.cmp(&b.0)));
        let mut out = text.to_owned();
        let mut count = 0;
        for (name, pseudo) in &self.map {
            let n = out.matches(name.as_str()).count();
            if n > 0 {
                count += n;
                out = out.replace(name.as_str(), pseudo);
            }
        }
        (out, count)
    }

    /// Namen, die nach dem Ersetzen noch im Text stehen (sollte leer sein).
    pub fn leftovers(&self, text: &str) -> Vec<String> {
        self.map.iter().filter(|(n, _)| text.contains(n.as_str())).map(|(n, _)| n.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Eine Datei im Bericht (Text).
struct Entry {
    name: String,
    text: String,
}

/// Zählt, was die Prüfung gefunden hat.
#[derive(Default)]
struct Check {
    redactions: BTreeMap<String, usize>,
    pseudonymised: usize,
    leftovers: BTreeSet<String>,
    notes: Vec<String>,
}

/// Baut den Bericht. Blockierend.
pub fn create(options: &Options) -> Result<Report> {
    let dir = options.target_dir.clone().unwrap_or_else(default_dir);
    let path = dir.join(format!("Locker-Sync-Fehlerbericht-{}.zip", logging::local_stamp()));
    tracing::info!(
        target: logging::USER_TARGET,
        "Fehlerbericht wird erstellt: {} (Namen verbergen: {}, mit Zustand: {})",
        logging::tilde(&path),
        options.hide_names,
        options.with_state
    );
    let report = build(options, &state::state_dir(), &settings::path().ok(), &path)?;
    tracing::info!("Fehlerbericht fertig: {} ({})", logging::tilde(&report.path), report.check.join("; "));
    Ok(report)
}

/// Kern ohne feste Pfade (für Tests).
pub fn build(options: &Options, state_dir: &Path, settings_path: &Option<PathBuf>, out: &Path) -> Result<Report> {
    let mut files: Vec<Entry> = Vec::new();
    let mut check = Check::default();
    let log_dir = state_dir.join("logs");

    // Logdateien: letzte 14 Tage, neueste zuerst bis 20 MB.
    let cutoff = SystemTime::now() - Duration::from_secs(LOG_DAYS * 86_400);
    let mut logs: Vec<PathBuf> = logging::log_files(&log_dir)
        .into_iter()
        .filter(|p| fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t >= cutoff))
        .collect();
    logs.reverse();
    let mut total = 0u64;
    let mut left_out = 0;
    for log in logs {
        let size = fs::metadata(&log).map_or(0, |m| m.len());
        if total + size > LOG_MAX_BYTES && total > 0 {
            left_out += 1;
            continue;
        }
        total += size;
        let bytes = fs::read(&log).with_context(|| format!("{} nicht lesbar", log.display()))?;
        let name = log.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        files.push(Entry { name: format!("logs/{name}"), text: String::from_utf8_lossy(&bytes).into_owned() });
    }
    if left_out > 0 {
        check.notes.push(format!("{left_out} ältere Logdateien weggelassen (über {} MB)", LOG_MAX_BYTES / 1024 / 1024));
    }

    // Systeminfo.
    let mut info = String::new();
    for (key, value) in logging::system_info() {
        info.push_str(&format!("{key}: {value}\n"));
    }
    info.push_str(&format!("\nDateien in {}:\n", logging::tilde(state_dir)));
    let mut state_files: Vec<PathBuf> = fs::read_dir(state_dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    state_files.sort();
    for f in &state_files {
        let meta = fs::metadata(f).ok();
        info.push_str(&format!(
            "  {}  {}  {}\n",
            f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            meta.as_ref().map_or(0, |m| m.len()),
            meta.as_ref().map_or(String::new(), |m| state::iso_from_ms(state::mtime_ms(m)))
        ));
    }
    let versions = state::data_dir().join("versionen");
    info.push_str(&format!("Versionsordner: {} ({})\n", logging::tilde(&versions), logging::human_bytes(dir_size(&versions))));
    info.push_str(&format!("Laufende Locker-Sync-Prozesse: {}\n", running_processes()));
    files.push(Entry { name: "systeminfo.txt".into(), text: info });

    // Einstellungen: E-Mail maskiert, Pfade mit ~.
    let mut pseudo = Pseudonyms::new(ente_core::crypto::random_bytes(16).try_into().unwrap_or([7; 16]));
    // E-Mail-Adressen der Konten und ihr Teil vor dem @ (oft auch Anzeigename oder Dateiname).
    let mut emails: Vec<(String, String)> = Vec::new();
    if let Some(path) = settings_path {
        match fs::read(path) {
            Ok(bytes) => {
                let text = match serde_json::from_slice::<serde_json::Value>(&bytes) {
                    Ok(mut value) => {
                        for a in value.get("accounts").and_then(|a| a.as_array()).into_iter().flatten() {
                            if let Some(email) = a.get("email").and_then(|e| e.as_str()) {
                                let masked = logging::mask_email(email);
                                if let (Some((local, _)), Some((masked_local, _))) = (email.split_once('@'), masked.split_once('@')) {
                                    emails.push((email.to_owned(), masked.clone()));
                                    if local.chars().count() >= MIN_NAME_CHARS {
                                        emails.push((local.to_owned(), masked_local.to_owned()));
                                    }
                                }
                            }
                        }
                        mask_emails(&mut value);
                        serde_json::to_string_pretty(&value).unwrap_or_default()
                    }
                    Err(error) => format!("Einstellungen nicht lesbar: {error}"),
                };
                files.push(Entry { name: "einstellungen.json".into(), text });
            }
            Err(error) => check.notes.push(format!("keine Einstellungen: {error}")),
        }
    }

    // Statusdateien und Zusammenfassungen der Zustandsdateien; dabei Namen sammeln.
    for f in &state_files {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.ends_with("-status.csv") {
            let text = fs::read_to_string(f).unwrap_or_default();
            for record in status_file::parse(&text).into_iter().skip(1) {
                if let [_, tag, title, ..] = record.as_slice() {
                    pseudo.add(tag, title);
                }
            }
            files.push(Entry { name: format!("status/{name}"), text });
        } else if name.ends_with(".json") {
            let text = fs::read_to_string(f).unwrap_or_default();
            let summary = match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(value) => {
                    let entries = value.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
                    let conflicts = value.get("conflicts").and_then(|e| e.as_array()).cloned().unwrap_or_default();
                    for e in entries.iter().chain(&conflicts) {
                        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_owned();
                        pseudo.add(&s("collection"), &s("title"));
                        if let Some(original) = e.get("original").and_then(|v| v.as_str()) {
                            pseudo.push(original, true);
                        }
                    }
                    let tags: BTreeSet<String> = entries
                        .iter()
                        .filter_map(|e| e.get("collection").and_then(|v| v.as_str()).map(|c| c.split('/').next().unwrap_or(c).to_owned()))
                        .collect();
                    format!(
                        "Datei: {name}\nGröße: {} Bytes\nFormat: {}\nRoot: {}\nBenutzer: {}\nEinträge: {}\nKonflikt-Kopien: {}\nHaupt-Tags: {}\n",
                        text.len(),
                        value.get("version").map(|v| v.to_string()).unwrap_or_default(),
                        value.get("root").and_then(|v| v.as_str()).map(logging::tilde).unwrap_or_default(),
                        value.get("userId").or_else(|| value.get("user_id")).map(|v| v.to_string()).unwrap_or_default(),
                        entries.len(),
                        conflicts.len(),
                        tags.into_iter().collect::<Vec<_>>().join(", ")
                    )
                }
                Err(error) => format!("Datei: {name}\nnicht lesbar: {error}\n"),
            };
            let stem = name.trim_end_matches(".json");
            files.push(Entry { name: format!("zustand/{stem}.txt"), text: summary });
            if options.with_state {
                files.push(Entry { name: format!("zustand/{name}"), text });
            }
        }
    }

    // LIESMICH.
    let note = if options.note.trim().is_empty() { "(keine)".to_owned() } else { options.note.trim().to_owned() };
    files.insert(
        0,
        Entry {
            name: "LIESMICH.txt".into(),
            text: format!(
                "Locker-Sync-Fehlerbericht\n\nErstellt: {} (UTC)\nVersion: {} ({}, geändert: {})\n\
                 Namen unkenntlich: {}\nZustandsdateien ganz: {}\n\n\
                 Inhalt: Protokoll der letzten {LOG_DAYS} Tage (logs/), Rechner und Version (systeminfo.txt),\n\
                 Einstellungen ohne Geheimnisse (einstellungen.json), Sync-Stand (status/),\n\
                 Zusammenfassung der Zustandsdateien (zustand/), Prüfung der Schwärzungen (pruefung.txt).\n\
                 Keine Passwörter, keine Codes, keine Dateiinhalte.\n\n\
                 Was ist passiert?\n{note}\n",
                state::iso_now(),
                logging::VERSION,
                logging::COMMIT,
                logging::DIRTY,
                if options.hide_names { "ja" } else { "nein" },
                if options.with_state { "ja" } else { "nein" },
            ),
        },
    );

    // Redaktion über alles, dann Pseudonyme. Längere Adressen zuerst (`mama.muster` vor `mama`).
    emails.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    for entry in &mut files {
        for (plain, masked) in &emails {
            let n = entry.text.matches(plain.as_str()).count();
            if n > 0 {
                entry.text = entry.text.replace(plain.as_str(), masked);
                *check.redactions.entry(entry.name.clone()).or_default() += n;
            }
        }
        let mut out = String::with_capacity(entry.text.len());
        let mut hits = 0;
        for line in entry.text.split_inclusive('\n') {
            let (body, nl) = match line.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (line, ""),
            };
            let (clean, n) = logging::redact(body);
            hits += n;
            out.push_str(&clean);
            out.push_str(nl);
        }
        if hits > 0 {
            *check.redactions.entry(entry.name.clone()).or_default() += hits;
        }
        entry.text = out;
        if options.hide_names {
            let (text, n) = pseudo.apply(&entry.text);
            check.pseudonymised += n;
            entry.text = text;
            check.leftovers.extend(pseudo.leftovers(&entry.text));
        }
    }

    // Prüfung.
    let mut lines = Vec::new();
    let redacted: usize = check.redactions.values().sum();
    lines.push(format!("Schwärzungen beim Packen: {redacted}"));
    for (name, n) in &check.redactions {
        lines.push(format!("  {name}: {n}"));
    }
    if options.hide_names {
        lines.push(format!(
            "Namen unkenntlich: {} Namen bekannt, {} Stellen ersetzt, {} zu kurze Namen (unter {MIN_NAME_CHARS} Zeichen) nicht ersetzt",
            pseudo.len(),
            check.pseudonymised,
            pseudo.skipped_short
        ));
        lines.push(if check.leftovers.is_empty() {
            "Prüfung: kein bekannter Name mehr im Klartext.".to_owned()
        } else {
            format!("WARNUNG: {} Namen stehen noch im Klartext.", check.leftovers.len())
        });
    }
    lines.extend(check.notes.iter().cloned());
    files.push(Entry { name: "pruefung.txt".into(), text: lines.join("\n") + "\n" });

    write_zip(out, &files)?;
    let short = vec![
        format!("{redacted} Schwärzungen"),
        if options.hide_names {
            format!("{} Namen unkenntlich", check.pseudonymised)
        } else {
            "Namen im Klartext".into()
        },
    ];
    Ok(Report { path: out.to_path_buf(), check: short })
}

fn write_zip(out: &Path, files: &[Entry]) -> Result<()> {
    let dir = out.parent().context("Ziel-Ordner fehlt")?;
    fs::create_dir_all(dir)?;
    let tmp = tempfile::NamedTempFile::new_in(dir)?;
    let mut zip = zip::ZipWriter::new(tmp.reopen()?);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).unix_permissions(0o600);
    for entry in files {
        zip.start_file(entry.name.as_str(), options)?;
        zip.write_all(entry.text.as_bytes())?;
    }
    zip.finish()?.sync_all()?;
    tmp.persist(out).map_err(|e| e.error).with_context(|| format!("{} nicht schreibbar", out.display()))?;
    Ok(())
}

fn mask_emails(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                match v {
                    serde_json::Value::String(s) if key == "email" => *s = logging::mask_email(s),
                    serde_json::Value::String(s) if key == "path" || key == "suggested_root" => *s = logging::tilde(&*s),
                    _ => mask_emails(v),
                }
            }
        }
        serde_json::Value::Array(list) => list.iter_mut().for_each(mask_emails),
        _ => {}
    }
}

fn dir_size(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| {
                    let p = e.path();
                    if p.is_dir() { dir_size(&p) } else { e.metadata().map_or(0, |m| m.len()) }
                })
                .sum()
        })
        .unwrap_or(0)
}

/// Anzahl laufender Locker-Sync-Prozesse (über `/proc/*/comm`, ohne diesen).
fn running_processes() -> String {
    let me = std::process::id().to_string();
    let Ok(dir) = fs::read_dir("/proc") else { return "unbekannt".into() };
    let names: Vec<String> = dir
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()) && e.file_name() != me.as_str())
        .filter_map(|e| fs::read_to_string(e.path().join("comm")).ok())
        .map(|c| c.trim().to_owned())
        .filter(|c| c.starts_with("ente-locker-syn"))
        .collect();
    if names.is_empty() { "keine weiteren".into() } else { format!("{} ({})", names.len(), names.join(", ")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    fn unzip(path: &Path) -> BTreeMap<String, String> {
        let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        let mut out = BTreeMap::new();
        for i in 0..archive.len() {
            let mut f = archive.by_index(i).unwrap();
            let mut text = String::new();
            f.read_to_string(&mut text).unwrap();
            out.insert(f.name().unwrap().into_owned(), text);
        }
        out
    }

    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let state_dir = tmp.path().join("state");
        fs::create_dir_all(state_dir.join("logs")).unwrap();
        fs::write(
            state_dir.join("logs/locker-sync-2026-12-21.log"),
            "2026-12-21T07:31:05.123Z INFO  hochgeladen tag=\"Steuer/Belege\" datei=\"Kündigung Arbeitgeber.pdf\"\n\
             2026-12-21T07:31:06.000Z WARN  PUT https://s3.example.org/b/obj?X-Amz-Signature=KANARIE123 → 403\n\
             2026-12-21T07:31:07.000Z INFO  passwort=KANARIE-PASSWORT-1 token=KANARIE-TOKEN-1\n",
        )
        .unwrap();
        fs::write(
            state_dir.join("abcd1234-status.csv"),
            "zustand;tag;titel;groesse;geaendert;server_id;detail;geprueft\n\
             synchron;Steuer/Belege;Kündigung Arbeitgeber.pdf;10;;5;;2026-12-21T07:31:05Z\n",
        )
        .unwrap();
        fs::write(
            state_dir.join("abcd1234.json"),
            r#"{"version":1,"root":"/home/x/Locker","user_id":5,"entries":[{"collection":"Steuer/Belege","title":"Kündigung Arbeitgeber.pdf","sha256":"00","size":10,"mtime_ms":0,"server_id":5,"server_updation_time":0}]}"#,
        )
        .unwrap();
        let settings = tmp.path().join("settings.json");
        fs::write(
            &settings,
            r#"{"version":2,"accounts":[{"id":"a1","email":"mama@example.org","server":"https://ente.example.org","name":"Mama","user_id":5},{"id":"a2","email":"mama.muster@example.org","server":"https://ente.example.org","name":"mama.muster","user_id":6}]}"#,
        )
        .unwrap();
        (tmp, state_dir, settings)
    }

    #[test]
    fn report_contains_everything_but_no_secrets() {
        let (tmp, state_dir, settings) = fixture();
        let out = tmp.path().join("bericht.zip");
        let options = Options { note: "Ging nicht, token=KANARIE-TOKEN-2".into(), ..Default::default() };
        let report = build(&options, &state_dir, &Some(settings), &out).unwrap();
        let files = unzip(&report.path);
        for name in [
            "LIESMICH.txt",
            "logs/locker-sync-2026-12-21.log",
            "systeminfo.txt",
            "einstellungen.json",
            "status/abcd1234-status.csv",
            "zustand/abcd1234.txt",
            "pruefung.txt",
        ] {
            assert!(files.contains_key(name), "{name} fehlt: {:?}", files.keys());
        }
        assert!(!files.contains_key("zustand/abcd1234.json"));
        let all: String = files.values().cloned().collect();
        assert!(!all.contains("KANARIE"), "Geheimnis im Bericht");
        assert!(!all.contains("mama@example.org"));
        assert!(!all.contains("mama.muster"), "Teil vor dem @ steht noch im Bericht");
        assert!(files["LIESMICH.txt"].contains("Ging nicht"));
        assert!(files["zustand/abcd1234.txt"].contains("Einträge: 1"));
        // Ohne Häkchen bleiben die Namen lesbar.
        assert!(files["logs/locker-sync-2026-12-21.log"].contains("Kündigung Arbeitgeber.pdf"));
        assert!(files["pruefung.txt"].contains("Schwärzungen"));
    }

    #[test]
    fn hidden_names_are_consistent_and_differ_between_reports() {
        let (tmp, state_dir, settings) = fixture();
        let options = Options { hide_names: true, with_state: true, ..Default::default() };
        let a = unzip(&build(&options, &state_dir, &Some(settings.clone()), &tmp.path().join("a.zip")).unwrap().path);
        let b = unzip(&build(&options, &state_dir, &Some(settings), &tmp.path().join("b.zip")).unwrap().path);
        let all: String = a.values().cloned().collect();
        for name in ["Kündigung Arbeitgeber", "Steuer", "Belege"] {
            assert!(!all.contains(name), "{name} steht noch im Bericht");
        }
        let pseudo = |files: &BTreeMap<String, String>, key: &str| {
            let text = &files[key];
            let start = text.find("datei-").unwrap();
            text[start..].split(['"', ';', '\n']).next().unwrap().to_owned()
        };
        let in_log = pseudo(&a, "logs/locker-sync-2026-12-21.log");
        assert_eq!(in_log, pseudo(&a, "status/abcd1234-status.csv"));
        assert!(in_log.ends_with("-25z.pdf"), "{in_log}");
        assert_ne!(in_log, pseudo(&b, "logs/locker-sync-2026-12-21.log"));
        assert!(a["pruefung.txt"].contains("kein bekannter Name mehr"));
    }
}
