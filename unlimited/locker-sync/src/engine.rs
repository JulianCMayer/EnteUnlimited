//! Abgleich nach ZIEL.md, "Änderungen und Konflikte": Pro Datei (Tag + Titel) wird der lokale
//! Stand mit dem Server und dem zuletzt gemeinsamen Stand (Zustandsdatei) verglichen.
//!
//! - Lokal geändert, Server unverändert: Serverdatei wird ersetzt (`PUT /files/update`).
//! - Server geändert, lokal unverändert: neue Fassung wird geladen, die alte lokale Fassung
//!   wandert in den Versionsordner außerhalb des Sync-Ordners.
//! - Beide geändert: Konflikt. Die Serverfassung wird als `Name (Konflikt JJJJ-MM-TT).ext`
//!   neben die lokale gelegt (und dadurch selbst hochgeladen), die lokale ersetzt die
//!   Serverfassung. Es geht nichts verloren.
//! - Gelöscht (Zustand sagt "war synchron", eine Seite fehlt): nur anzeigen, nichts tun.
//!
//! Server-Dateien ohne mitgeschriebenen Hash (aus der Locker-App) werden zum Vergleich einmal
//! geladen, statt zu raten.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use anyhow::{Context, Result, bail};
use ente_core::Session;

use crate::progress::{self, Phase};
use crate::{
    download, folders,
    local::{self, Key, LocalFile},
    logging::{self, tilde},
    remote::{self, Remote, RemoteFile},
    settings::TagSelection,
    state::{self, ConflictNote, Entry, SyncState},
    upload,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Lokal und Server gleich.
    Same,
    /// Neu lokal: wird hochgeladen.
    OnlyLocal,
    /// Neu auf dem Server: wird heruntergeladen.
    OnlyServer,
    /// Lokal geändert: Serverfassung wird ersetzt.
    LocalChanged,
    /// Auf dem Server geändert: lokale Fassung wird aktualisiert.
    ServerChanged,
    /// Auf beiden Seiten geändert.
    Conflict,
    /// Liegt auf beiden Seiten, Gleichheit noch nicht geprüft (Server ohne Hash, kein Zustand).
    Unverified,
    /// War synchron, lokal gelöscht: wird nicht wieder geladen.
    DeletedLocally,
    /// War synchron, auf dem Server gelöscht: wird nicht wieder hochgeladen.
    DeletedOnServer,
    /// Mehrere Server-Dateien mit demselben Tag und Titel.
    Duplicate,
    /// Beim Prüfen oder Abgleichen ist ein Fehler aufgetreten (Text in `Row::detail`).
    Error,
    /// Haupt-Tag ist in der Tag-Auswahl des Kontos abgewählt: wird weder geprüft noch abgeglichen.
    Excluded,
    /// Synchrone Konflikt-Kopie mit Vermerk; bleibt sichtbar, bis „Erledigt“ gewählt wird.
    ConflictCopy,
}

impl State {
    /// Kurzer Text für Anzeige und Protokoll.
    pub fn label(self) -> &'static str {
        match self {
            State::Same => "synchron",
            State::OnlyLocal => "neu lokal",
            State::OnlyServer => "neu auf dem Server",
            State::LocalChanged => "lokal geändert",
            State::ServerChanged => "auf dem Server geändert",
            State::Conflict => "Konflikt",
            State::Unverified => "wird geprüft",
            State::DeletedLocally => "lokal gelöscht",
            State::DeletedOnServer => "auf dem Server gelöscht",
            State::Duplicate => "doppelt auf dem Server",
            State::Error => "Fehler",
            State::Excluded => "nicht ausgewählt",
            State::ConflictCopy => "Konflikt-Kopie",
        }
    }

    /// Alle Zustände in Anzeigereihenfolge: Probleme zuerst, dann offene Arbeit, dann synchron.
    pub const ORDER: [State; 13] = [
        State::Conflict,
        State::ConflictCopy,
        State::Error,
        State::DeletedLocally,
        State::DeletedOnServer,
        State::Duplicate,
        State::Unverified,
        State::LocalChanged,
        State::OnlyLocal,
        State::ServerChanged,
        State::OnlyServer,
        State::Same,
        State::Excluded,
    ];

    /// Rang für die Sortierung (kleiner = weiter oben).
    pub fn rank(self) -> usize {
        Self::ORDER.iter().position(|s| *s == self).unwrap_or(usize::MAX)
    }

    /// Ist das ein Problem, das der Nutzer ansehen sollte?
    pub fn is_problem(self) -> bool {
        self.rank() < State::LocalChanged.rank()
    }

    pub fn from_label(label: &str) -> Option<State> {
        Self::ORDER.into_iter().find(|s| s.label() == label)
    }

    pub fn symbol(self) -> &'static str {
        match self {
            State::Same => "✓",
            State::OnlyLocal | State::LocalChanged => "↑",
            State::OnlyServer | State::ServerChanged => "↓",
            State::Conflict => "⚡",
            State::Unverified => "?",
            State::DeletedLocally | State::DeletedOnServer => "✗",
            State::Duplicate => "!",
            State::Error => "✗",
            State::Excluded => "–",
            State::ConflictCopy => "⚡",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    pub collection: String,
    pub title: String,
    pub state: State,
    /// Lokale Größe in Bytes (falls lokal vorhanden).
    pub size: Option<u64>,
    /// Lokale Änderungszeit in Millisekunden (falls lokal vorhanden).
    pub mtime_ms: Option<i64>,
    pub server_id: Option<i64>,
    /// Fehlertext oder Hinweis.
    pub detail: String,
}

/// Sortiert Zeilen: Probleme zuerst, dann offene Arbeit, dann synchron; innerhalb Tag und Name.
pub fn sort_rows(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        (a.state.rank(), &a.collection, &a.title).cmp(&(b.state.rank(), &b.collection, &b.title))
    });
}

pub struct Status {
    pub rows: Vec<Row>,
    /// Info-Einträge (Notizen, Zugangsdaten …), die nie synchronisiert werden.
    pub skipped_items: usize,
    /// Lokale Einträge, die nicht gelesen werden konnten.
    pub problems: Vec<String>,
}

/// Was ein Lauf tun darf.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    pub upload: bool,
    pub download: bool,
    /// Nur diesen Tag (z. B. für Tests); andere Tags kommen gar nicht vor.
    pub tag_filter: Option<&'a str>,
    /// Tag-Auswahl des Kontos; abgewählte Tags erscheinen als `nicht ausgewählt`, ohne Aktion.
    pub selection: Option<&'a TagSelection>,
    pub dry_run: bool,
    /// Herunterladen nur bis zu dieser Menge ohne Nachfrage (LOG-PLAN.md, Entscheidung 8);
    /// darüber wird in diesem Lauf nur hochgeladen und `Summary::held_back` gesetzt.
    pub download_limit: Option<Limit>,
}

/// Schwelle für eine Nachfrage vor dem Herunterladen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    pub files: usize,
    pub bytes: u64,
}

/// Vorschlag aus LOG-PLAN.md (Entscheidung 8): 500 Dateien oder 1 GB.
pub const DOWNLOAD_LIMIT: Limit = Limit { files: 500, bytes: 1_000_000_000 };

/// Was ein Abgleich tun würde (Vorschau vor dem Herunterladen bzw. dem ersten Hochladen).
/// Größen vom Server sind verschlüsselt, also etwas größer als die Datei (obere Grenze).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preview {
    /// Neu auf dem Server: (Dateien, Bytes).
    pub download_new: (usize, u64),
    /// Auf dem Server geändert.
    pub download_changed: (usize, u64),
    /// Server ohne Prüfsumme, wird zum Vergleich einmal geladen.
    pub compare: (usize, u64),
    /// Konflikte (Serverfassung wird als Kopie geladen).
    pub conflicts: (usize, u64),
    pub upload_new: (usize, u64),
    pub upload_changed: (usize, u64),
    /// Die fünf größten Dateien, die geladen würden (Tag/Titel, Bytes).
    pub largest: Vec<(String, u64)>,
    /// Dateien in abgewählten Tags.
    pub excluded: usize,
    /// Freier Platz auf dem Dateisystem des Ordners.
    pub free_bytes: Option<u64>,
    /// Noch nie abgeglichen (keine Zustandsdatei).
    pub first_sync: bool,
}

impl Preview {
    pub fn download_files(&self) -> usize {
        self.download_new.0 + self.download_changed.0 + self.compare.0 + self.conflicts.0
    }
    pub fn download_bytes(&self) -> u64 {
        self.download_new.1 + self.download_changed.1 + self.compare.1 + self.conflicts.1
    }
    pub fn upload_files(&self) -> usize {
        self.upload_new.0 + self.upload_changed.0
    }
    pub fn upload_bytes(&self) -> u64 {
        self.upload_new.1 + self.upload_changed.1
    }
    /// Würde mehr geladen, als ohne Nachfrage erlaubt ist?
    pub fn exceeds(&self, limit: Limit) -> bool {
        self.download_files() > limit.files || self.download_bytes() > limit.bytes
    }
    /// Reicht der Platz nicht (mehr als 90 % des freien Platzes)?
    pub fn too_big(&self) -> bool {
        self.free_bytes.is_some_and(|free| self.download_bytes() as f64 > free as f64 * 0.9)
    }
    /// Kurztext, z. B. „37 Dateien, etwa 1.2 GB“.
    pub fn download_text(&self) -> String {
        format!("{} Dateien, etwa {}", self.download_files(), logging::human_bytes(self.download_bytes()))
    }
    pub fn upload_text(&self) -> String {
        format!("{} Dateien, etwa {}", self.upload_files(), logging::human_bytes(self.upload_bytes()))
    }
}

/// Vorschau aus (Zustand, Tag/Titel, lokale Größe, Server-Größe) je Datei; rein, für Tests.
pub fn preview_from<'a>(items: impl IntoIterator<Item = (State, String, Option<u64>, Option<u64>)>) -> Preview {
    let mut p = Preview::default();
    let mut down: Vec<(String, u64)> = Vec::new();
    for (state, name, local, server) in items {
        let add = |slot: &mut (usize, u64), bytes: Option<u64>| {
            slot.0 += 1;
            slot.1 += bytes.unwrap_or(0);
        };
        match state {
            State::OnlyServer => add(&mut p.download_new, server),
            State::ServerChanged => add(&mut p.download_changed, server),
            State::Unverified => add(&mut p.compare, server),
            State::Conflict => add(&mut p.conflicts, server),
            State::OnlyLocal => add(&mut p.upload_new, local),
            State::LocalChanged => add(&mut p.upload_changed, local),
            State::Excluded => p.excluded += 1,
            _ => {}
        }
        if matches!(state, State::OnlyServer | State::ServerChanged | State::Unverified | State::Conflict) {
            down.push((name, server.unwrap_or(0)));
        }
    }
    down.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    down.truncate(5);
    p.largest = down;
    p
}

#[derive(Debug, Default)]
pub struct Summary {
    pub uploaded: usize,
    pub replaced: usize,
    pub downloaded: usize,
    pub updated_locally: usize,
    pub conflicts: usize,
    pub failed: usize,
    /// Dateien in abgewählten Tags (nicht angefasst).
    pub excluded: usize,
    /// Fehler pro Datei; landen in der Statusdatei als Zustand `Fehler`.
    pub failures: std::collections::BTreeMap<Key, String>,
    /// Der Lauf wurde angehalten.
    pub cancelled: bool,
    /// Herunterladen wurde wegen `download_limit` zurückgehalten; braucht eine Bestätigung.
    pub held_back: Option<Preview>,
    /// In diesem Lauf angelegte Konflikt-Kopien (Tag/Titel).
    pub conflict_copies: Vec<String>,
}

fn wanted(tag_filter: Option<&str>, key: &Key) -> bool {
    tag_filter.is_none_or(|tag| key.collection == tag || key.collection.starts_with(&format!("{tag}/")))
}

/// Gekürzter Hash fürs Log.
fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

fn show(key: &Key) -> String {
    format!("{}/{}", key.collection, key.title)
}

/// Ein Eintrag des Plans: Zustand plus alles, was zum Ausführen nötig ist.
struct Item {
    key: Key,
    state: State,
    local: Option<LocalFile>,
    /// Lokaler Hash, falls er berechnet wurde.
    local_sha: Option<String>,
    remote_index: Option<usize>,
    /// Fehler beim Einordnen (z. B. Datei nicht lesbar).
    error: Option<String>,
}

fn server_changed(remote: &RemoteFile, base: &Entry) -> bool {
    remote.id != base.server_id
        || match &remote.sha256 {
            Some(sha) => !sha.eq_ignore_ascii_case(&base.sha256),
            None => remote.updation_time != base.server_updation_time,
        }
}

fn classify(local: Option<&LocalFile>, remotes: &[RemoteFile], base: Option<&Entry>) -> Result<(State, Option<String>)> {
    if remotes.len() > 1 {
        return Ok((State::Duplicate, None));
    }
    let remote = remotes.first();
    Ok(match (local, remote, base) {
        (Some(_), None, None) => (State::OnlyLocal, None),
        (Some(_), None, Some(_)) => (State::DeletedOnServer, None),
        (None, Some(_), None) => (State::OnlyServer, None),
        (None, Some(_), Some(_)) => (State::DeletedLocally, None),
        (None, None, _) => (State::Same, None),
        (Some(l), Some(r), Some(b)) => {
            let unchanged_on_disk = l.size == b.size && l.mtime_ms == b.mtime_ms;
            let (local_changed, sha) = if unchanged_on_disk {
                (false, b.sha256.clone())
            } else {
                let sha = local::sha256_file(&l.path)?;
                (sha != b.sha256, sha)
            };
            let state = match (local_changed, server_changed(r, b)) {
                (false, false) => State::Same,
                (true, false) => State::LocalChanged,
                (false, true) => State::ServerChanged,
                (true, true) if r.sha256.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&sha)) => State::Same,
                (true, true) => State::Conflict,
            };
            (state, Some(sha))
        }
        (Some(l), Some(r), None) => {
            // Kein gemeinsamer Stand bekannt: nur gleich, wenn die Hashes übereinstimmen.
            let sha = local::sha256_file(&l.path)?;
            let state = match &r.sha256 {
                Some(s) if s.eq_ignore_ascii_case(&sha) => State::Same,
                Some(_) => State::Conflict,
                None => State::Unverified,
            };
            (state, Some(sha))
        }
    })
}

struct Plan {
    items: Vec<Item>,
    remote: Remote,
    state: SyncState,
    skipped_items: usize,
    problems: Vec<String>,
}

async fn plan(
    session: &Session,
    root: &Path,
    tag_filter: Option<&str>,
    selection: Option<&TagSelection>,
) -> Result<Plan> {
    progress::phase(Phase::Scan, 0, 0);
    let started = Instant::now();
    let scan = local::scan(root)?;
    tracing::info!(
        "Ordner gelesen: {} ({} Dateien, {} nicht lesbar) in {}",
        tilde(root),
        scan.files.len(),
        scan.problems.len(),
        logging::human_duration(started.elapsed())
    );
    progress::phase(Phase::ServerList, 0, 0);
    let started = Instant::now();
    let remote = remote::list(session).await?;
    tracing::info!(
        "Serverliste: {} Dateien, {} Tags, {} Info-Einträge übersprungen, {} geteilte Sammlungen übersprungen, in {}",
        remote.files.values().map(Vec::len).sum::<usize>(),
        remote.collections.len(),
        remote.skipped_items,
        remote.foreign_collections,
        logging::human_duration(started.elapsed())
    );
    let state = SyncState::load(root, session.user_id)?;
    let keys: BTreeSet<Key> = scan
        .files
        .keys()
        .chain(remote.files.keys())
        .chain(state.entries.keys())
        .filter(|k| wanted(tag_filter, k))
        .cloned()
        .collect();
    let mut items = Vec::new();
    let problems = scan.problems;
    let total = keys.len();
    progress::phase(Phase::Compare, 0, total);
    let started = Instant::now();
    let mut last_report = Instant::now();
    for (n, key) in keys.into_iter().enumerate() {
        if last_report.elapsed().as_millis() >= 250 {
            last_report = Instant::now();
            progress::phase(Phase::Compare, n, total);
        }
        let local = scan.files.get(&key);
        let remotes = remote.files.get(&key).map_or(&[][..], Vec::as_slice);
        if selection.is_some_and(|s| !s.includes(&key.collection)) {
            // Abgewählt: nicht hashen, nicht vergleichen; der Zustand bleibt unangetastet.
            items.push(Item {
                key,
                state: State::Excluded,
                local: local.cloned(),
                local_sha: None,
                remote_index: (remotes.len() == 1).then_some(0),
                error: None,
            });
            continue;
        }
        let base = state.get(&key);
        let result = classify(local, remotes, base);
        tracing::debug!(
            tag = %key.collection,
            datei = %key.title,
            lokal = ?local.map(|l| (l.size, l.mtime_ms)),
            server = ?remotes.iter().map(|r| (r.id, r.updation_time, r.sha256.as_deref().map(short))).collect::<Vec<_>>(),
            basis = ?base.map(|b| (b.server_id, short(&b.sha256), b.size, b.mtime_ms, b.server_updation_time)),
            "eingeordnet: {}",
            match &result {
                Ok((s, _)) => s.label(),
                Err(_) => "Fehler",
            }
        );
        match result {
            Ok((state, local_sha)) => items.push(Item {
                key,
                state,
                local: local.cloned(),
                local_sha,
                remote_index: (remotes.len() == 1).then_some(0),
                error: None,
            }),
            Err(error) => {
                let id = logging::report(&format!("Prüfen fehlgeschlagen: {}", show(&key)), &error);
                items.push(Item {
                    key,
                    state: State::Error,
                    local: local.cloned(),
                    local_sha: None,
                    remote_index: (remotes.len() == 1).then_some(0),
                    error: Some(format!("{error:#} (Fehler {id})")),
                })
            }
        }
    }
    let mut counts: Vec<(State, usize)> =
        State::ORDER.iter().map(|s| (*s, items.iter().filter(|i| i.state == *s).count())).filter(|(_, n)| *n > 0).collect();
    counts.sort_by_key(|(s, _)| s.rank());
    tracing::info!(
        "Vergleich fertig in {}: {}",
        logging::human_duration(started.elapsed()),
        counts.iter().map(|(s, n)| format!("{} {n}", s.label())).collect::<Vec<_>>().join(", ")
    );
    Ok(Plan { items, skipped_items: remote.skipped_items, remote, state, problems })
}

pub async fn status(
    session: &Session,
    root: &Path,
    tag_filter: Option<&str>,
    selection: Option<&TagSelection>,
) -> Result<Status> {
    let plan = plan(session, root, tag_filter, selection).await?;
    let remote = &plan.remote;
    let notes = &plan.state.conflicts;
    let mut rows: Vec<Row> = plan
        .items
        .into_iter()
        // Auf beiden Seiten verschwundene Einträge sind nur noch Reste im Zustand.
        .filter(|i| i.local.is_some() || remote.files.get(&i.key).is_some_and(|v| !v.is_empty()))
        .map(|i| {
            let server_id = i.remote_index.and_then(|n| remote.files.get(&i.key).and_then(|v| v.get(n))).map(|r| r.id);
            let mut i = i;
            if let Some(note) = notes.get(&i.key) {
                if i.state == State::Same {
                    i.state = State::ConflictCopy;
                }
                if i.error.is_none() {
                    i.error = Some(format!(
                        "Andere Fassung von „{}“ (Konflikt vom {}). Beide sind erhalten; „Erledigt“ entfernt nur diesen Hinweis.",
                        note.original, note.date
                    ));
                }
            } else if i.error.is_none()
                && let Some(copy) = notes.values().find(|n| n.collection == i.key.collection && n.original == i.key.title)
            {
                i.error = Some(format!("Konflikt-Kopie daneben: „{}“", copy.title));
            }
            Row {
                size: i.local.as_ref().map(|l| l.size),
                mtime_ms: i.local.as_ref().map(|l| l.mtime_ms),
                server_id,
                detail: i.error.unwrap_or_default(),
                collection: i.key.collection,
                title: i.key.title,
                state: i.state,
            }
        })
        .collect();
    sort_rows(&mut rows);
    Ok(Status { rows, skipped_items: plan.skipped_items, problems: plan.problems })
}

/// Ermittelt den Stand, trägt Fehler aus einem Abgleich ein und speichert ihn als Statusdatei
/// (nur für den ganzen Root, nicht bei einem Tag-Filter). Gibt den Pfad der Datei mit zurück.
pub async fn status_saved(
    session: &Session,
    root: &Path,
    selection: Option<&TagSelection>,
    failures: &std::collections::BTreeMap<Key, String>,
    download: bool,
) -> Result<(Status, std::path::PathBuf, String)> {
    let mut status = status(session, root, None, selection).await?;
    for row in &mut status.rows {
        let key = Key { collection: row.collection.clone(), title: row.title.clone() };
        if let Some(error) = failures.get(&key) {
            row.state = State::Error;
            row.detail = error.clone();
        }
    }
    explain(&mut status.rows, download);
    sort_rows(&mut status.rows);
    let checked = state::iso_now();
    let file = crate::status_file::write(root, session.user_id, &status.rows, &checked)?;
    tracing::info!("Statusdatei geschrieben: {} ({} Zeilen)", tilde(&file), status.rows.len());
    Ok((status, file, checked))
}

/// Ein Satz je Zeile ohne Text: was passiert und was die Person tun kann (LOG-PLAN.md, J5).
pub fn explain(rows: &mut [Row], download: bool) {
    for row in rows.iter_mut().filter(|r| r.detail.is_empty()) {
        let text = match row.state {
            State::Conflict if !download => {
                "Auf beiden Seiten geändert. Wird gelöst, sobald Herunterladen eingeschaltet ist (die Serverfassung muss dafür geladen werden)."
            }
            State::Conflict => {
                "Auf beiden Seiten geändert. Beim Abgleich wird die Serverfassung als Konflikt-Kopie daneben gelegt und Ihre Fassung hochgeladen."
            }
            State::OnlyServer | State::ServerChanged if !download => "Herunterladen ist für diesen Ordner aus.",
            State::Unverified => "Datei ohne Prüfsumme auf dem Server; wird beim Abgleich einmal zum Vergleich geladen.",
            State::Duplicate => {
                "Mehrere Dateien mit diesem Namen im selben Tag auf dem Server. Bitte in Locker eine umbenennen; bis dahin passiert nichts."
            }
            State::DeletedLocally => "War abgeglichen und wurde hier gelöscht; wird nicht wieder geladen.",
            State::DeletedOnServer => "War abgeglichen und wurde auf dem Server gelöscht; wird nicht wieder hochgeladen.",
            _ => continue,
        };
        row.detail = text.to_owned();
    }
}

/// Was ein Abgleich laden und hochladen würde, ohne etwas zu ändern.
pub async fn preview(
    session: &Session,
    root: &Path,
    tag_filter: Option<&str>,
    selection: Option<&TagSelection>,
) -> Result<Preview> {
    let first_sync = !SyncState::exists(root, session.user_id);
    let plan = plan(session, root, tag_filter, selection).await?;
    let mut p = preview_from(plan.items.iter().map(|i| {
        let server = i.remote_index.and_then(|n| plan.remote.files.get(&i.key).and_then(|v| v.get(n))).and_then(|r| r.size);
        (i.state, show(&i.key), i.local.as_ref().map(|l| l.size), server)
    }));
    p.free_bytes = logging::free_bytes(root);
    p.first_sync = first_sync;
    tracing::info!(
        "Vorschau: herunterladen {} (neu {}, geändert {}, zum Vergleich {}, Konflikte {}), hochladen {}, frei {}, erster Abgleich {}",
        p.download_text(),
        p.download_new.0,
        p.download_changed.0,
        p.compare.0,
        p.conflicts.0,
        p.upload_text(),
        p.free_bytes.map_or("unbekannt".into(), logging::human_bytes),
        p.first_sync
    );
    Ok(p)
}

fn entry_for(key: &Key, sha256: &str, path: &Path, remote_id: i64, server_updation_time: i64) -> Result<Entry> {
    let meta = fs::metadata(path)?;
    let seen = LocalFile { path: path.to_owned(), size: meta.len(), mtime_ms: state::mtime_ms(&meta) };
    Ok(entry_seen(key, sha256, &seen, remote_id, server_updation_time))
}

/// Eintrag für eine lokale Datei mit dem Stand von `seen`, also von *vor* dem Lesen: Wird sie
/// während des Hochladens geändert, fällt das beim nächsten Abgleich auf.
fn entry_seen(key: &Key, sha256: &str, seen: &LocalFile, remote_id: i64, server_updation_time: i64) -> Entry {
    Entry {
        collection: key.collection.clone(),
        title: key.title.clone(),
        sha256: sha256.to_owned(),
        size: seen.size,
        mtime_ms: seen.mtime_ms,
        server_id: remote_id,
        server_updation_time,
    }
}

/// Größe und Änderungszeit jetzt, bevor die Datei gelesen wird.
fn look(path: &Path) -> Result<LocalFile> {
    let meta = fs::metadata(path).with_context(|| format!("{} nicht lesbar", path.display()))?;
    Ok(LocalFile { path: path.to_owned(), size: meta.len(), mtime_ms: state::mtime_ms(&meta) })
}

/// Freier Name `Name (Zusatz).ext` bzw. `Name (Zusatz 2).ext` im selben Ordner.
fn sibling_name(path: &Path, label: &str) -> Result<PathBuf> {
    let stem = path.file_stem().context("Datei ohne Namen")?.to_string_lossy().into_owned();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 1..1000 {
        let suffix = if n == 1 { label.to_owned() } else { format!("{label} {n}") };
        let candidate = path.with_file_name(format!("{stem} ({suffix}){ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("kein freier Name für {}", path.display())
}

/// Verschiebt die alte lokale Fassung in den Versionsordner (außerhalb des Sync-Ordners).
fn move_to_versions(root: &Path, user_id: i64, key: &Key, path: &Path) -> Result<PathBuf> {
    let mut dir = state::versions_dir(root, user_id);
    if key.collection != local::DEFAULT_COLLECTION {
        for part in key.collection.split('/') {
            dir.push(part);
        }
    }
    fs::create_dir_all(&dir)?;
    let target = sibling_name(&dir.join(path.file_name().context("Datei ohne Namen")?), &state::stamp())?;
    if let Err(error) = fs::rename(path, &target) {
        // Anderes Dateisystem: kopieren, prüfen, dann erst entfernen.
        tracing::info!("Sicherung per Kopie, Umbenennen ging nicht ({error}): {}", tilde(&target));
        fs::copy(path, &target)?;
        if local::sha256_file(path)? != local::sha256_file(&target)? {
            if let Err(error) = fs::remove_file(&target) {
                tracing::warn!("Fehlerhafte Sicherung {} nicht entfernbar: {error}", tilde(&target));
            }
            bail!("Sicherung von {} fehlgeschlagen", path.display());
        }
        fs::remove_file(path)?;
    }
    tracing::info!("Alte Fassung gesichert: {}", tilde(&target));
    Ok(target)
}

/// Gleicht `root` mit dem Server ab. Nichts wird gelöscht; ersetzte lokale Fassungen landen im
/// Versionsordner, ersetzte Serverfassungen sind weg (Entscheidung "einfach ersetzen").
pub async fn run(session: &Session, root: &Path, options: Options<'_>, log: &mut dyn FnMut(String)) -> Result<Summary> {
    // Jede Zeile für die Person steht auch im Log.
    let mut say = |line: String| {
        tracing::info!(target: logging::USER_TARGET, "{line}");
        log(line);
    };
    tracing::info!(
        "Abgleich {}: hochladen={} herunterladen={} tag={:?} auswahl={:?} trockenlauf={} grenze={:?}",
        tilde(root),
        options.upload,
        options.download,
        options.tag_filter,
        options.selection,
        options.dry_run,
        options.download_limit
    );
    // Höchstens ein Abgleich pro Root zur Zeit (Fenster, Kommandozeile, Dienst).
    let _lock = if options.dry_run { None } else { Some(crate::lock::lock_root(root, session.user_id)?) };
    progress::reset_cancel();
    let started = Instant::now();
    let mut summary = Summary::default();
    // Ein Konflikt erzeugt eine neue Datei (die Konflikt-Kopie), die im zweiten Durchgang
    // hochgeladen wird. Mehr als zwei Durchgänge sind nie nötig.
    for pass in 0..2 {
        let conflicts_before = summary.conflicts;
        let span = tracing::info_span!("durchgang", n = pass + 1);
        tracing::Instrument::instrument(run_pass(session, root, options, &mut say, &mut summary), span).await?;
        if summary.cancelled || (pass == 0 && (summary.conflicts == conflicts_before || options.dry_run)) {
            break;
        }
    }
    progress::phase(Phase::Done, 0, 0);
    tracing::info!(
        "Abgleich {} in {}: {} hochgeladen, {} ersetzt, {} heruntergeladen, {} lokal aktualisiert, {} Konflikte, {} Fehler{}{}",
        if summary.cancelled { "angehalten" } else { "fertig" },
        logging::human_duration(started.elapsed()),
        summary.uploaded,
        summary.replaced,
        summary.downloaded,
        summary.updated_locally,
        summary.conflicts,
        summary.failed,
        if summary.held_back.is_some() { ", Herunterladen wartet auf Bestätigung" } else { "" },
        if summary.excluded > 0 { format!(", {} nicht ausgewählt", summary.excluded) } else { String::new() }
    );
    Ok(summary)
}

/// Wird für eine Datei in diesem Zustand etwas getan?
fn wants_action(state: State, options: Options<'_>) -> bool {
    match state {
        State::OnlyLocal | State::LocalChanged => options.upload,
        State::OnlyServer | State::ServerChanged => options.download,
        State::Conflict => options.upload && options.download,
        State::Unverified => options.upload || options.download,
        State::Same => true,
        State::DeletedLocally
        | State::DeletedOnServer
        | State::Duplicate
        | State::Error
        | State::Excluded
        | State::ConflictCopy => false,
    }
}

/// Geplante Größe einer Aktion: Upload = lokale Größe, sonst Server-Größe.
fn planned_size(item: &Item, remote: &Remote) -> u64 {
    match item.state {
        State::OnlyLocal | State::LocalChanged => item.local.as_ref().map_or(0, |l| l.size),
        _ => item
            .remote_index
            .and_then(|n| remote.files.get(&item.key).and_then(|v| v.get(n)))
            .and_then(|r| r.size)
            .unwrap_or(0),
    }
}

async fn run_pass(
    session: &Session,
    root: &Path,
    options: Options<'_>,
    log: &mut dyn FnMut(String),
    summary: &mut Summary,
) -> Result<()> {
    let Plan { items, mut remote, mut state, problems, .. } =
        plan(session, root, options.tag_filter, options.selection).await?;
    // Große Downloads brauchen eine Bestätigung (Entscheidung 8): dann nur hochladen.
    let mut options = options;
    if options.download
        && let Some(limit) = options.download_limit
    {
        let p = preview_from(items.iter().map(|i| {
            let server = i.remote_index.and_then(|n| remote.files.get(&i.key).and_then(|v| v.get(n))).and_then(|r| r.size);
            (i.state, show(&i.key), i.local.as_ref().map(|l| l.size), server)
        }));
        if p.exceeds(limit) {
            log(format!(
                "Herunterladen zurückgehalten: {} – bitte bestätigen. Dieser Abgleich lädt nur hoch.",
                p.download_text()
            ));
            options.download = false;
            summary.held_back = Some(p);
        }
    }
    let excluded = items.iter().filter(|i| i.state == State::Excluded).count();
    if excluded > 0 {
        log(format!("{excluded} Dateien in abgewählten Tags werden nicht abgeglichen"));
    }
    summary.excluded = excluded;
    for problem in &problems {
        log(format!("nicht lesbar: {problem}"));
    }
    let actions: Vec<&Item> = items.iter().filter(|i| i.state != State::Same && wants_action(i.state, options)).collect();
    let count = actions.len();
    let bytes: u64 = actions.iter().map(|i| planned_size(i, &remote)).sum();
    drop(actions);
    if !options.dry_run {
        progress::phase(Phase::Transfer, 0, count);
        progress::totals_start(count, bytes);
    }
    let mut index = 0;
    for item in items {
        if progress::cancelled() {
            summary.cancelled = true;
            log("Angehalten. Der Stand bis hier ist gespeichert; der nächste Abgleich macht weiter.".into());
            break;
        }
        let key = &item.key;
        let size = planned_size(&item, &remote);
        let remote_file = item.remote_index.and_then(|i| remote.files.get(key).and_then(|v| v.get(i)));
        let wants_action = wants_action(item.state, options);
        match item.state {
            State::Same => {}
            State::Excluded | State::ConflictCopy => continue,
            State::Error => {
                let error = item.error.clone().unwrap_or_default();
                log(format!("FEHLER bei {}: {error}", show(key)));
                summary.failed += 1;
                summary.failures.insert(key.clone(), error);
                continue;
            }
            State::DeletedLocally | State::DeletedOnServer | State::Duplicate => {
                log(format!("{} {} ({}): nichts getan", item.state.symbol(), show(key), item.state.label()));
                continue;
            }
            _ if !wants_action => {
                log(format!("{} {} ({}): ausgelassen", item.state.symbol(), show(key), item.state.label()));
                continue;
            }
            _ => log(format!("{} {} ({})", item.state.symbol(), show(key), item.state.label())),
        }
        if options.dry_run {
            continue;
        }
        let transfers = item.state != State::Same;
        if transfers {
            index += 1;
            let direction = match item.state {
                State::OnlyLocal | State::LocalChanged => progress::Direction::Up,
                _ => progress::Direction::Down,
            };
            progress::file_start(index, count, &key.collection, &key.title, direction, size);
        }

        let result: Result<()> = async {
            match item.state {
                State::Same => {
                    // Gemeinsamen Stand festhalten bzw. auffrischen (z. B. nach neuem mtime).
                    if let (Some(local), Some(r), Some(sha)) = (&item.local, remote_file, &item.local_sha) {
                        let entry = entry_seen(key, sha, local, r.id, r.updation_time);
                        if state.get(key) != Some(&entry) {
                            state.set(entry);
                        }
                    } else if item.local.is_none() && remote_file.is_none() {
                        state.remove(key);
                    }
                }
                State::OnlyLocal => {
                    let local = item.local.as_ref().context("lokale Datei fehlt")?;
                    // Der Ordner selbst und alle darüber.
                    let paths = folders::with_parents(&key.collection);
                    for path in &paths {
                        if !remote.collections.contains_key(path) {
                            let kind = if path == local::DEFAULT_COLLECTION { "uncategorized" } else { "folder" };
                            let created = upload::create_collection(session, &folders::name_of_path(path), kind).await?;
                            log(format!("Tag {path:?} angelegt"));
                            remote.collections.insert(path.clone(), created);
                        }
                    }
                    let (leaf, parents) = paths.split_last().context("Ordner fehlt")?;
                    let (collection_id, collection_key) = &remote.collections[leaf];
                    let before = look(&local.path)?;
                    let done = upload::upload_file(session, &local.path, &key.title, *collection_id, collection_key).await?;
                    state.set(entry_seen(key, &done.sha256, &before, done.id, 0));
                    for path in parents {
                        let (collection_id, collection_key) = &remote.collections[path];
                        upload::add_to_collection(session, &done, *collection_id, collection_key)
                            .await
                            .with_context(|| format!("hochgeladen, aber nicht in {path:?} eingetragen"))?;
                    }
                    summary.uploaded += 1;
                    log(format!("  hochgeladen (Datei {})", done.id));
                }
                State::LocalChanged => {
                    let local = item.local.as_ref().context("lokale Datei fehlt")?;
                    let r = remote_file.context("Serverdatei fehlt")?;
                    let before = look(&local.path)?;
                    let sha = upload::replace_file(session, &local.path, r).await?;
                    state.set(entry_seen(key, &sha, &before, r.id, r.updation_time));
                    summary.replaced += 1;
                    log("  auf dem Server ersetzt".into());
                }
                State::OnlyServer => {
                    let r = remote_file.context("Serverdatei fehlt")?;
                    let dest = local::local_path(root, key)?;
                    let sha = download::download(session, r, &dest, r.sha256.as_deref()).await?;
                    state.set(entry_for(key, &sha, &dest, r.id, r.updation_time)?);
                    summary.downloaded += 1;
                    log("  heruntergeladen".into());
                }
                State::ServerChanged | State::Unverified | State::Conflict => {
                    let local = item.local.as_ref().context("lokale Datei fehlt")?;
                    let r = remote_file.context("Serverdatei fehlt")?;
                    // Stand vor dem Hashen bzw. Hochladen.
                    let before = look(&local.path)?;
                    let local_sha = match &item.local_sha {
                        Some(sha) => sha.clone(),
                        None => local::sha256_file(&local.path)?,
                    };
                    let base_sha = state.get(key).map(|b| b.sha256.clone());
                    let fetched = download::fetch(session, r, &local.path).await?;
                    if let Some(expected) = &r.sha256
                        && !expected.eq_ignore_ascii_case(&fetched.sha256)
                    {
                        fetched.discard();
                        bail!("Prüfsumme der Serverfassung passt nicht; nichts geändert");
                    }
                    let server_sha = fetched.sha256.clone();

                    if server_sha == local_sha {
                        // Inhalt ist gleich (z. B. nur Metadaten auf dem Server geändert).
                        fetched.discard();
                        state.set(entry_seen(key, &local_sha, local, r.id, r.updation_time));
                        log("  Inhalt gleich, Stand festgehalten".into());
                    } else if base_sha.as_deref() == Some(&server_sha) {
                        // Server-Inhalt unverändert, nur lokal geändert: ersetzen.
                        fetched.discard();
                        if options.upload {
                            let sha = upload::replace_file(session, &local.path, r).await?;
                            state.set(entry_seen(key, &sha, &before, r.id, r.updation_time));
                            summary.replaced += 1;
                            log("  Server-Inhalt war unverändert; auf dem Server ersetzt".into());
                        }
                    } else if item.state == State::ServerChanged && base_sha.as_deref() == Some(&local_sha) {
                        // Nur der Server hat sich geändert: alte lokale Fassung sichern, neue ablegen.
                        let saved = move_to_versions(root, session.user_id, key, &local.path)?;
                        if let Err(error) = fs::rename(&fetched.partial, &local.path) {
                            fetched.discard();
                            return match fs::rename(&saved, &local.path) {
                                Ok(()) => {
                                    tracing::warn!("Neue Fassung nicht ablegbar ({error}); alte Fassung zurückgelegt");
                                    Err(anyhow::Error::new(error).context("Neue Fassung konnte nicht abgelegt werden"))
                                }
                                Err(back) => {
                                    // Schlimmster Fall: die Datei fehlt im Ordner, liegt aber im Versionsordner.
                                    tracing::error!(
                                        "Datei fehlt jetzt im Ordner: {} – sie liegt unter {} (Zurücklegen: {back})",
                                        tilde(&local.path),
                                        tilde(&saved)
                                    );
                                    Err(anyhow::Error::new(error).context(format!(
                                        "Ihre Datei liegt jetzt unter {} (zurücklegen ging nicht: {back})",
                                        tilde(&saved)
                                    )))
                                }
                            };
                        }
                        state.set(entry_for(key, &server_sha, &local.path, r.id, r.updation_time)?);
                        summary.updated_locally += 1;
                        log(format!("  lokal aktualisiert; alte Fassung gesichert unter {}", saved.display()));
                    } else if options.upload && options.download {
                        // Konflikt: Serverfassung als Kopie daneben, lokale Fassung ersetzt die Serverfassung.
                        let copy = sibling_name(&local.path, &format!("Konflikt {}", state::today()))?;
                        fetched.place(&copy)?;
                        let copy_title = copy.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        state.add_conflict(ConflictNote {
                            collection: key.collection.clone(),
                            title: copy_title.clone(),
                            original: key.title.clone(),
                            date: state::today(),
                        });
                        summary.conflict_copies.push(format!("{}/{copy_title}", key.collection));
                        let sha = upload::replace_file(session, &local.path, r).await?;
                        state.set(entry_seen(key, &sha, &before, r.id, r.updation_time));
                        summary.conflicts += 1;
                        log(format!(
                            "  KONFLIKT: Serverfassung liegt jetzt als {}, Ihre Fassung ist hochgeladen",
                            copy.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    } else {
                        fetched.discard();
                        log("  Konflikt: braucht Hoch- und Herunterladen, ausgelassen".into());
                    }
                }
                State::DeletedLocally
                | State::DeletedOnServer
                | State::Duplicate
                | State::Error
                | State::Excluded
                | State::ConflictCopy => {}
            }
            Ok(())
        }
        .await;

        let mut failed = None;
        match result {
            Ok(()) => {
                summary.failures.remove(key);
            }
            Err(error) if progress::cancelled() => {
                // Angehalten mitten in der Datei: kein Fehler, nichts halb abgelegt.
                tracing::info!("Angehalten während {}: {error:#}", show(key));
                summary.cancelled = true;
                failed = Some(progress::CANCELLED.to_owned());
            }
            Err(error) => {
                let id = logging::report(&format!("Datei fehlgeschlagen: {}", show(key)), &error);
                let text = format!("{error:#} (Fehler {id})");
                summary.failed += 1;
                log(format!("FEHLER bei {}: {text}", show(key)));
                summary.failures.insert(key.clone(), text.clone());
                failed = Some(text);
            }
        }
        if transfers {
            progress::file_done(&key.collection, &key.title, failed);
        }
        // Nach jeder Änderung speichern: ein Abbruch verliert höchstens den laufenden Eintrag.
        state.save_if_changed()?;
        if summary.cancelled {
            log("Angehalten. Der Stand bis hier ist gespeichert; der nächste Abgleich macht weiter.".into());
            break;
        }
    }
    if !options.dry_run {
        progress::totals_end();
    }
    Ok(())
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn preview_counts_and_limit() {
        let p = preview_from(vec![
            (State::OnlyServer, "A/a".into(), None, Some(100)),
            (State::OnlyServer, "A/b".into(), None, Some(900)),
            (State::ServerChanged, "A/c".into(), Some(5), Some(50)),
            (State::Unverified, "A/d".into(), Some(7), Some(70)),
            (State::Conflict, "A/e".into(), Some(1), Some(10)),
            (State::OnlyLocal, "A/f".into(), Some(3000), None),
            (State::LocalChanged, "A/g".into(), Some(30), Some(31)),
            (State::Excluded, "B/h".into(), Some(1), Some(1)),
            (State::Same, "A/i".into(), Some(1), Some(1)),
        ]);
        assert_eq!(p.download_new, (2, 1000));
        assert_eq!(p.download_files(), 5);
        assert_eq!(p.download_bytes(), 1130);
        assert_eq!(p.upload_files(), 2);
        assert_eq!(p.upload_bytes(), 3030);
        assert_eq!(p.excluded, 1);
        assert_eq!(p.largest[0], ("A/b".into(), 900));
        assert!(p.exceeds(Limit { files: 4, bytes: u64::MAX }));
        assert!(p.exceeds(Limit { files: 100, bytes: 1000 }));
        assert!(!p.exceeds(Limit { files: 5, bytes: 1130 }));
        let mut full = p.clone();
        full.free_bytes = Some(1000);
        assert!(full.too_big());
        full.free_bytes = Some(10_000);
        assert!(!full.too_big());
    }

    #[test]
    fn explain_fills_only_empty_details() {
        let row = |state, detail: &str| Row {
            collection: "T".into(),
            title: "x".into(),
            state,
            size: None,
            mtime_ms: None,
            server_id: None,
            detail: detail.into(),
        };
        let mut rows = vec![row(State::Conflict, ""), row(State::Conflict, "eigener Text"), row(State::Same, "")];
        explain(&mut rows, false);
        assert!(rows[0].detail.contains("Herunterladen eingeschaltet"));
        assert_eq!(rows[1].detail, "eigener Text");
        assert!(rows[2].detail.is_empty());
    }
}
