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
};

use anyhow::{Context, Result, bail};
use ente_core::Session;

use crate::{
    download,
    local::{self, Key, LocalFile},
    remote::{self, Remote, RemoteFile},
    state::{self, Entry, SyncState},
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
        }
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
        }
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    pub collection: String,
    pub title: String,
    pub state: State,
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
    /// Nur diesen Tag (z. B. für Tests); später ersetzt durch die Tag-Auswahl.
    pub tag_filter: Option<&'a str>,
    pub dry_run: bool,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub uploaded: usize,
    pub replaced: usize,
    pub downloaded: usize,
    pub updated_locally: usize,
    pub conflicts: usize,
    pub failed: usize,
}

fn wanted(tag_filter: Option<&str>, key: &Key) -> bool {
    tag_filter.is_none_or(|tag| key.collection == tag || key.collection.starts_with(&format!("{tag}/")))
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

async fn plan(session: &Session, root: &Path, tag_filter: Option<&str>) -> Result<Plan> {
    let scan = local::scan(root)?;
    let remote = remote::list(session).await?;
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
    let mut problems = scan.problems;
    for key in keys {
        let local = scan.files.get(&key);
        let remotes = remote.files.get(&key).map_or(&[][..], Vec::as_slice);
        match classify(local, remotes, state.get(&key)) {
            Ok((state, local_sha)) => items.push(Item {
                key,
                state,
                local: local.cloned(),
                local_sha,
                remote_index: (remotes.len() == 1).then_some(0),
            }),
            Err(error) => problems.push(format!("{}: {error:#}", show(&key))),
        }
    }
    Ok(Plan { items, skipped_items: remote.skipped_items, remote, state, problems })
}

pub async fn status(session: &Session, root: &Path, tag_filter: Option<&str>) -> Result<Status> {
    let plan = plan(session, root, tag_filter).await?;
    let rows = plan
        .items
        .into_iter()
        // Auf beiden Seiten verschwundene Einträge sind nur noch Reste im Zustand.
        .filter(|i| i.local.is_some() || i.remote_index.is_some() || i.state == State::Duplicate)
        .map(|i| Row { collection: i.key.collection, title: i.key.title, state: i.state })
        .collect();
    Ok(Status { rows, skipped_items: plan.skipped_items, problems: plan.problems })
}

fn entry_for(key: &Key, sha256: &str, path: &Path, remote_id: i64, server_updation_time: i64) -> Result<Entry> {
    let meta = fs::metadata(path)?;
    Ok(Entry {
        collection: key.collection.clone(),
        title: key.title.clone(),
        sha256: sha256.to_owned(),
        size: meta.len(),
        mtime_ms: state::mtime_ms(&meta),
        server_id: remote_id,
        server_updation_time,
    })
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
    if fs::rename(path, &target).is_err() {
        // Anderes Dateisystem: kopieren, prüfen, dann erst entfernen.
        fs::copy(path, &target)?;
        if local::sha256_file(path)? != local::sha256_file(&target)? {
            let _ = fs::remove_file(&target);
            bail!("Sicherung von {} fehlgeschlagen", path.display());
        }
        fs::remove_file(path)?;
    }
    Ok(target)
}

/// Gleicht `root` mit dem Server ab. Nichts wird gelöscht; ersetzte lokale Fassungen landen im
/// Versionsordner, ersetzte Serverfassungen sind weg (Entscheidung "einfach ersetzen").
pub async fn run(session: &Session, root: &Path, options: Options<'_>, log: &mut dyn FnMut(String)) -> Result<Summary> {
    let mut summary = Summary::default();
    // Ein Konflikt erzeugt eine neue Datei (die Konflikt-Kopie), die im zweiten Durchgang
    // hochgeladen wird. Mehr als zwei Durchgänge sind nie nötig.
    for pass in 0..2 {
        let conflicts_before = summary.conflicts;
        run_pass(session, root, options, log, &mut summary).await?;
        if pass == 0 && (summary.conflicts == conflicts_before || options.dry_run) {
            break;
        }
    }
    Ok(summary)
}

async fn run_pass(
    session: &Session,
    root: &Path,
    options: Options<'_>,
    log: &mut dyn FnMut(String),
    summary: &mut Summary,
) -> Result<()> {
    let Plan { items, mut remote, mut state, problems, .. } = plan(session, root, options.tag_filter).await?;
    for problem in &problems {
        log(format!("nicht lesbar: {problem}"));
    }
    for item in items {
        let key = &item.key;
        let remote_file = item.remote_index.and_then(|i| remote.files.get(key).and_then(|v| v.get(i)));
        let wants_action = match item.state {
            State::OnlyLocal | State::LocalChanged => options.upload,
            State::OnlyServer | State::ServerChanged => options.download,
            State::Conflict => options.upload && options.download,
            State::Unverified => options.upload || options.download,
            State::Same => true,
            State::DeletedLocally | State::DeletedOnServer | State::Duplicate => false,
        };
        match item.state {
            State::Same => {}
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

        let result: Result<()> = async {
            match item.state {
                State::Same => {
                    // Gemeinsamen Stand festhalten bzw. auffrischen (z. B. nach neuem mtime).
                    if let (Some(local), Some(r), Some(sha)) = (&item.local, remote_file, &item.local_sha) {
                        let entry = entry_for(key, sha, &local.path, r.id, r.updation_time)?;
                        if state.get(key) != Some(&entry) {
                            state.set(entry);
                        }
                    } else if item.local.is_none() && remote_file.is_none() {
                        state.remove(key);
                    }
                }
                State::OnlyLocal => {
                    let local = item.local.as_ref().context("lokale Datei fehlt")?;
                    if !remote.collections.contains_key(&key.collection) {
                        let kind = if key.collection == local::DEFAULT_COLLECTION { "uncategorized" } else { "folder" };
                        let created = upload::create_collection(session, &key.collection, kind).await?;
                        log(format!("Tag {:?} angelegt", key.collection));
                        remote.collections.insert(key.collection.clone(), created);
                    }
                    let (collection_id, collection_key) = &remote.collections[&key.collection];
                    let done = upload::upload_file(session, &local.path, &key.title, *collection_id, collection_key).await?;
                    state.set(entry_for(key, &done.sha256, &local.path, done.id, 0)?);
                    summary.uploaded += 1;
                    log(format!("  hochgeladen (Datei {})", done.id));
                }
                State::LocalChanged => {
                    let local = item.local.as_ref().context("lokale Datei fehlt")?;
                    let r = remote_file.context("Serverdatei fehlt")?;
                    let sha = upload::replace_file(session, &local.path, r).await?;
                    state.set(entry_for(key, &sha, &local.path, r.id, r.updation_time)?);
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
                        state.set(entry_for(key, &local_sha, &local.path, r.id, r.updation_time)?);
                        log("  Inhalt gleich, Stand festgehalten".into());
                    } else if base_sha.as_deref() == Some(&server_sha) {
                        // Server-Inhalt unverändert, nur lokal geändert: ersetzen.
                        fetched.discard();
                        if options.upload {
                            let sha = upload::replace_file(session, &local.path, r).await?;
                            state.set(entry_for(key, &sha, &local.path, r.id, r.updation_time)?);
                            summary.replaced += 1;
                            log("  Server-Inhalt war unverändert; auf dem Server ersetzt".into());
                        }
                    } else if item.state == State::ServerChanged && base_sha.as_deref() == Some(&local_sha) {
                        // Nur der Server hat sich geändert: alte lokale Fassung sichern, neue ablegen.
                        let saved = move_to_versions(root, session.user_id, key, &local.path)?;
                        if let Err(error) = fs::rename(&fetched.partial, &local.path) {
                            let _ = fs::rename(&saved, &local.path);
                            fetched.discard();
                            return Err(error.into());
                        }
                        state.set(entry_for(key, &server_sha, &local.path, r.id, r.updation_time)?);
                        summary.updated_locally += 1;
                        log(format!("  lokal aktualisiert; alte Fassung gesichert unter {}", saved.display()));
                    } else if options.upload && options.download {
                        // Konflikt: Serverfassung als Kopie daneben, lokale Fassung ersetzt die Serverfassung.
                        let copy = sibling_name(&local.path, &format!("Konflikt {}", state::today()))?;
                        fetched.place(&copy)?;
                        let sha = upload::replace_file(session, &local.path, r).await?;
                        state.set(entry_for(key, &sha, &local.path, r.id, r.updation_time)?);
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
                State::DeletedLocally | State::DeletedOnServer | State::Duplicate => {}
            }
            Ok(())
        }
        .await;

        if let Err(error) = result {
            summary.failed += 1;
            log(format!("FEHLER bei {}: {error:#}", show(key)));
        }
        // Nach jeder Änderung speichern: ein Abbruch verliert höchstens den laufenden Eintrag.
        state.save_if_changed()?;
    }
    Ok(())
}
