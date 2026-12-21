//! Arbeiter im Hintergrund-Thread: führt alles aus, was Netz, Platte oder Schlüsselbund braucht,
//! damit die Oberfläche nie hängt. Die Oberfläche schickt `Cmd`, der Arbeiter antwortet mit
//! `Event`. Er hält eine Sitzung pro Konto und ist der einzige, der `settings.json` schreibt.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

use anyhow::{Context, Result, bail, ensure};
use ente_accounts::{
    AccountsClient, Error as AccountsError,
    login::{LoginFlow, LoginStep},
};
use ente_core::{
    Session,
    http::{Api, ApiConfig, Http},
};

use tracing::Instrument;

use crate::{
    account::{self, Stored},
    logging::{self, Geheim},
    engine::{self, Row},
    settings::{self, Account, Root, Settings, TagSelection},
    state, status_file,
};

/// Konto-ID aus `settings.json`.
pub type AccountId = String;

pub enum Cmd {
    /// Beim Start: Einstellungen laden (ggf. umziehen), alle Konten öffnen, gespeicherten Stand zeigen.
    Init,
    /// Anmeldung starten. `account`: Neuanmeldung eines vorhandenen Kontos, sonst neues Konto.
    StartLogin { server: String, email: String, account: Option<AccountId> },
    SubmitCode(Geheim<String>),
    ResendCode,
    SubmitPassword(Geheim<String>),
    CancelLogin,
    /// Konto entfernen: lokale Dateien und Server bleiben unberührt.
    RemoveAccount(AccountId),
    /// Root setzen (Regeln „ein Konto, ein Root“ werden geprüft).
    SetRoot { account: AccountId, path: String },
    /// Ordnerauswahl öffnen, danach wie `SetRoot`.
    PickRoot(AccountId),
    SetDownload { account: AccountId, on: bool },
    SetPaused { account: AccountId, on: bool },
    SetTags { account: AccountId, tags: TagSelection },
    Rename { account: AccountId, name: String },
    /// Gespeicherten Stand zeigen; gibt es keinen, neu prüfen.
    LoadSaved(AccountId),
    Refresh(AccountId),
    /// Abgleich eines Roots (hochladen; herunterladen nur, wenn eingeschaltet).
    Sync(AccountId),
    /// Abgleich aller angemeldeten, nicht pausierten Roots nacheinander.
    SyncAll,
    /// Vor dem Einschalten von „Herunterladen“: Vorschau berechnen (LOG-PLAN.md, G).
    PreviewDownload(AccountId),
    /// Abgleich nach bestätigter Vorschau (ohne Grenze und ohne Erstabgleich-Nachfrage).
    ConfirmSync(AccountId),
    /// Vermerk an einer Konflikt-Kopie entfernen; die Datei bleibt (Entscheidung 11).
    ConflictDone { account: AccountId, collection: String, title: String },
    /// Ausführlich protokollieren für 24 Stunden an/aus.
    SetVerbose(bool),
    /// Takt des Hintergrund-Abgleichs.
    SetSchedule(crate::settings::Schedule),
}

/// Warum eine Vorschau gezeigt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewReason {
    /// „Herunterladen“ soll eingeschaltet werden.
    EnableDownload,
    /// Erster Abgleich dieses Ordners (Entscheidung 9).
    FirstSync,
    /// Ein Lauf würde mehr als die Grenze laden (Entscheidung 8).
    LargeDownload,
}

impl std::fmt::Debug for Cmd {
    /// Für das Bedienungslog: nie Passwort oder Code, E-Mail maskiert.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cmd::Init => write!(f, "Init"),
            Cmd::StartLogin { server, email, account } => {
                write!(f, "StartLogin server={server} email={} konto={account:?}", logging::mask_email(email))
            }
            Cmd::SubmitCode(code) => write!(f, "SubmitCode code={code} länge={}", code.expose().trim().len()),
            Cmd::ResendCode => write!(f, "ResendCode"),
            Cmd::SubmitPassword(p) => write!(f, "SubmitPassword passwort={p} länge={}", p.expose().len()),
            Cmd::CancelLogin => write!(f, "CancelLogin"),
            Cmd::RemoveAccount(a) => write!(f, "RemoveAccount konto={a}"),
            Cmd::SetRoot { account, path } => write!(f, "SetRoot konto={account} ordner={:?}", logging::tilde(path)),
            Cmd::PickRoot(a) => write!(f, "PickRoot konto={a}"),
            Cmd::SetDownload { account, on } => write!(f, "SetDownload konto={account} an={on}"),
            Cmd::SetPaused { account, on } => write!(f, "SetPaused konto={account} an={on}"),
            Cmd::SetTags { account, tags } => write!(f, "SetTags konto={account} auswahl={tags:?}"),
            Cmd::Rename { account, .. } => write!(f, "Rename konto={account}"),
            Cmd::LoadSaved(a) => write!(f, "LoadSaved konto={a}"),
            Cmd::Refresh(a) => write!(f, "Refresh konto={a}"),
            Cmd::Sync(a) => write!(f, "Sync konto={a}"),
            Cmd::SyncAll => write!(f, "SyncAll"),
            Cmd::PreviewDownload(a) => write!(f, "PreviewDownload konto={a}"),
            Cmd::ConfirmSync(a) => write!(f, "ConfirmSync konto={a}"),
            Cmd::ConflictDone { account, collection, title } => {
                write!(f, "ConflictDone konto={account} tag={collection:?} datei={title:?}")
            }
            Cmd::SetVerbose(on) => write!(f, "SetVerbose an={on}"),
            Cmd::SetSchedule(s) => write!(f, "SetSchedule {s:?}"),
        }
    }
}

pub enum Event {
    /// Aktuelle Einstellungen nach jeder Änderung.
    Settings(Settings),
    /// Ist für dieses Konto eine Sitzung offen?
    SignedIn { account: AccountId, yes: bool },
    NeedCode,
    NeedPassword,
    NeedTotp,
    /// Anmeldung fertig (neues oder vorhandenes Konto).
    LoginDone(AccountId),
    /// Stand eines Roots: Zeilen (sortiert), Zeitpunkt der Prüfung (ISO, UTC), aus Datei?
    Status { account: AccountId, rows: Vec<Row>, checked: String, from_file: bool },
    Log(String),
    /// Fortschritt des laufenden Abgleichs für dieses Konto.
    Progress { account: AccountId, progress: crate::progress::Progress },
    Error(String),
    Busy(bool),
    /// Vorschau zum Bestätigen.
    Preview { account: AccountId, preview: engine::Preview, reason: PreviewReason },
    /// Ein Abgleich ist durch: Konflikt-Kopien dieses Laufs, angehalten?, zurückgehaltenes Herunterladen.
    SyncDone { account: AccountId, conflict_copies: Vec<String>, cancelled: bool, held_back: Option<engine::Preview> },
}

struct Login {
    client: AccountsClient,
    flow: LoginFlow,
    server: String,
    email: String,
}

struct Worker {
    events: Sender<Event>,
    repaint: std::sync::Arc<dyn Fn() + Send + Sync>,
    settings: Settings,
    /// Einstellungen ließen sich nicht lesen: dann wird nichts gespeichert (die Datei bleibt).
    settings_broken: bool,
    sessions: HashMap<AccountId, (Session, Stored)>,
    login: Option<Login>,
}

pub fn spawn(repaint: impl Fn() + Send + Sync + 'static) -> (Sender<Cmd>, Receiver<Event>) {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (event_tx, event_rx) = channel::<Event>();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Laufzeit konnte nicht starten");
        let mut worker = Worker {
            events: event_tx,
            repaint: std::sync::Arc::new(repaint),
            settings: Settings::default(),
            settings_broken: false,
            sessions: HashMap::new(),
            login: None,
        };
        let mut number = 0u64;
        while let Ok(cmd) = cmd_rx.recv() {
            number += 1;
            let what = format!("{cmd:?}");
            let name = what.split(' ').next().unwrap_or_default().to_owned();
            let span = tracing::info_span!("befehl", n = number, name = %name);
            span.in_scope(|| tracing::info!("Befehl {what}"));
            let start = std::time::Instant::now();
            worker.send(Event::Busy(true));
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                runtime.block_on(worker.handle(cmd).instrument(span.clone()))
            }));
            let took = logging::human_duration(start.elapsed());
            let _enter = span.enter();
            match outcome {
                Ok(Ok(())) => tracing::info!("Befehl {name} fertig in {took}"),
                Ok(Err(error)) => {
                    let id = logging::report(&format!("Befehl {name} fehlgeschlagen nach {took}"), &error);
                    worker.send(Event::Error(format!("{error:#} (Fehler {id})")));
                }
                Err(_) => {
                    // Der Panic-Hook hat Ort und Backtrace schon ins Log geschrieben.
                    let id = logging::take_last_panic().unwrap_or_default();
                    worker.send(Event::Error(format!(
                        "Interner Fehler im Programm (Fehler {id}). Bitte „Fehlerbericht speichern“ und den Bericht schicken."
                    )));
                }
            }
            drop(_enter);
            worker.send(Event::Busy(false));
        }
        tracing::info!("Arbeiter beendet (Fenster geschlossen)");
    });
    (cmd_tx, event_rx)
}

fn friendly(error: &AccountsError) -> Option<&'static str> {
    match error {
        AccountsError::IncorrectPassword => Some("Das Passwort ist falsch."),
        AccountsError::IncorrectEmailVerificationCode => Some("Der Code ist falsch."),
        AccountsError::EmailVerificationCodeExpired => {
            Some("Der Code ist abgelaufen. Ein neuer Code wurde gesendet.")
        }
        AccountsError::IncorrectTotp => Some("Der Authenticator-Code ist falsch."),
        _ => None,
    }
}

/// Was ein Befehl für einen Root braucht.
struct Target {
    root: PathBuf,
    selection: TagSelection,
    download: bool,
    paused: bool,
}

impl Worker {
    fn send(&self, event: Event) {
        if self.events.send(event).is_err() {
            tracing::debug!("Fenster ist schon zu; Ereignis verworfen");
        }
        (self.repaint)();
    }

    /// Satz für das Protokoll im Fenster; steht immer auch in der Logdatei.
    fn log(&self, text: impl Into<String>) {
        let text = text.into();
        tracing::info!(target: logging::USER_TARGET, "{text}");
        self.send(Event::Log(text));
    }

    fn save_settings(&self) -> Result<()> {
        ensure!(
            !self.settings_broken,
            "Die Einstellungen konnten beim Start nicht gelesen werden; Änderungen werden nicht gespeichert."
        );
        self.settings.save().context("Einstellungen konnten nicht gespeichert werden")?;
        self.send(Event::Settings(self.settings.clone()));
        Ok(())
    }

    fn account(&self, id: &str) -> Result<&Account> {
        self.settings.account(id).context("Konto nicht gefunden")
    }

    fn session(&self, id: &str) -> Result<&Session> {
        self.sessions.get(id).map(|(s, _)| s).with_context(|| {
            let name = self.settings.account(id).map_or(id, |a| a.name.as_str());
            format!("Konto {name} ist nicht angemeldet.")
        })
    }

    fn target(&self, id: &str) -> Result<Target> {
        let account = self.account(id)?;
        let root = account.root.as_ref().context("Für dieses Konto ist noch kein Ordner gewählt.")?;
        let path = PathBuf::from(&root.path);
        ensure!(path.is_dir(), "Der Ordner {} ist nicht erreichbar.", path.display());
        Ok(Target { root: path, selection: account.tags.clone(), download: root.download, paused: root.paused })
    }

    fn send_status(&self, id: &str, status: engine::Status, checked: String, file: &Path) {
        self.log(format!("Stand gespeichert: {}", file.display()));
        for problem in &status.problems {
            self.log(format!("nicht lesbar: {problem}"));
        }
        if status.skipped_items > 0 {
            self.log(format!(
                "{} Notizen, Zugangsdaten u. Ä. werden nicht synchronisiert (nur in Locker sichtbar).",
                status.skipped_items
            ));
        }
        self.send(Event::Status { account: id.to_owned(), rows: status.rows, checked, from_file: false });
    }

    async fn refresh(&self, id: &str) -> Result<()> {
        let session = self.session(id)?;
        let t = self.target(id)?;
        let (status, file, checked) =
            engine::status_saved(session, &t.root, Some(&t.selection), &Default::default(), t.download).await?;
        self.send_status(id, status, checked, &file);
        Ok(())
    }

    async fn load_saved(&self, id: &str) -> Result<()> {
        let user_id = self.account(id)?.user_id;
        let root = self.target(id)?.root;
        let saved = tokio::task::spawn_blocking(move || status_file::read(&root, user_id)).await??;
        match saved {
            Some(saved) => {
                self.send(Event::Status { account: id.to_owned(), rows: saved.rows, checked: saved.checked, from_file: true });
                Ok(())
            }
            None => self.refresh(id).await,
        }
    }

    /// Abgleich eines Roots. `confirmed`: nach bestätigter Vorschau (keine Grenze, keine
    /// Nachfrage beim ersten Abgleich). Ohne Bestätigung wird beim ersten Abgleich erst eine
    /// Vorschau gezeigt (Entscheidung 9); gibt `false` zurück, wenn deshalb nichts lief.
    async fn sync(&self, id: &str, confirmed: bool) -> Result<bool> {
        let session = self.session(id)?;
        let t = self.target(id)?;
        let name = self.account(id)?.name.clone();
        ensure!(!t.paused, "Der Abgleich für {name} ist pausiert.");
        if !confirmed && !state::SyncState::exists(&t.root, session.user_id) {
            let preview = engine::preview(session, &t.root, None, Some(&t.selection)).await?;
            if preview.upload_files() > 0 || (t.download && preview.download_files() > 0) {
                self.log(format!("Erster Abgleich für {name}: bitte die Vorschau bestätigen."));
                self.send(Event::Preview { account: id.to_owned(), preview, reason: PreviewReason::FirstSync });
                return Ok(false);
            }
        }
        self.log(format!(
            "Abgleich {name}: {}{}",
            t.root.display(),
            if t.download { "" } else { " (nur hochladen; Herunterladen ist aus)" }
        ));
        let events = self.events.clone();
        let repaint = self.repaint.clone();
        // Die Engine schreibt jede Zeile selbst ins Log; hier nur ans Fenster.
        let mut log = |text: String| {
            if events.send(Event::Log(text)).is_ok() {
                repaint();
            }
        };
        let sink_events = std::sync::Mutex::new(self.events.clone());
        let sink_repaint = self.repaint.clone();
        let account = id.to_owned();
        crate::progress::set_sink(Some(std::sync::Arc::new(move |progress| {
            let sent = sink_events.lock().map(|tx| tx.send(Event::Progress { account: account.clone(), progress }));
            if sent.is_ok() {
                sink_repaint();
            }
        })));
        let options = engine::Options {
            upload: true,
            download: t.download,
            tag_filter: None,
            selection: Some(&t.selection),
            dry_run: false,
            download_limit: (!confirmed).then_some(engine::DOWNLOAD_LIMIT),
        };
        let result = engine::run(session, &t.root, options, &mut log).await;
        crate::progress::set_sink(None);
        let s = result?;
        self.log(format!(
            "{} ({name}): {} hochgeladen, {} ersetzt, {} heruntergeladen, {} lokal aktualisiert, {} Konflikte, {} Fehler.",
            if s.cancelled { "Angehalten" } else { "Fertig" },
            s.uploaded,
            s.replaced,
            s.downloaded,
            s.updated_locally,
            s.conflicts,
            s.failed
        ));
        let (status, file, checked) =
            engine::status_saved(session, &t.root, Some(&t.selection), &s.failures, t.download).await?;
        self.send_status(id, status, checked, &file);
        if let Some(p) = &s.held_back {
            self.send(Event::Preview { account: id.to_owned(), preview: p.clone(), reason: PreviewReason::LargeDownload });
        }
        self.send(Event::SyncDone {
            account: id.to_owned(),
            conflict_copies: s.conflict_copies.clone(),
            cancelled: s.cancelled,
            held_back: s.held_back.clone(),
        });
        Ok(true)
    }

    fn set_download(&mut self, id: &str, on: bool) -> Result<()> {
        let a = self.settings.account_mut(id)?;
        a.root.as_mut().context("Für dieses Konto ist noch kein Ordner gewählt.")?.download = on;
        let name = a.name.clone();
        self.save_settings()?;
        self.log(format!("Herunterladen für {name}: {}", if on { "an" } else { "aus" }));
        Ok(())
    }

    async fn set_root(&mut self, id: &str, path: &str) -> Result<()> {
        let path = PathBuf::from(path.trim());
        let canonical = self.settings.check_root(id, &path)?;
        let text = canonical.to_string_lossy().into_owned();
        let account = self.settings.account_mut(id)?;
        if account.root.as_ref().is_some_and(|r| r.path == text) {
            return Ok(());
        }
        // Neuer Ordner: Herunterladen wieder aus (ZIEL.md 4). Der Zustand des alten Ordners
        // gehört zu dessen eigener Root-ID und bleibt liegen.
        account.root = Some(Root { path: text.clone(), download: false, paused: false });
        let name = account.name.clone();
        self.save_settings()?;
        self.log(format!("Ordner für {name}: {text}"));
        if self.sessions.contains_key(id) {
            self.load_saved(id).await?;
        }
        Ok(())
    }

    async fn handle(&mut self, cmd: Cmd) -> Result<()> {
        match cmd {
            Cmd::Init => self.init().await?,
            Cmd::StartLogin { server, email, account: _ } => {
                let server = server.trim().trim_end_matches('/').to_owned();
                let email = email.trim().to_lowercase();
                ensure!(!email.is_empty(), "Bitte E-Mail-Adresse eingeben.");
                ensure!(
                    server.starts_with("https://") || server.starts_with("http://"),
                    "Die Server-Adresse muss mit https:// beginnen."
                );
                let mut config = ApiConfig::new(server.clone());
                config.user_agent = Some(account::USER_AGENT.into());
                let start = std::time::Instant::now();
                let ping = Api::new(Http::new()?, config).ping().await;
                match &ping {
                    Ok(_) => tracing::info!("Anmeldung: Server {server} erreichbar ({} ms)", start.elapsed().as_millis()),
                    Err(error) => tracing::warn!("Anmeldung: Server {server} nicht erreichbar nach {} ms: {error}", start.elapsed().as_millis()),
                }
                ping.context("Der Server ist nicht erreichbar. Adresse und Internetverbindung prüfen.")?;
                let client = account::client(&server)?;
                let (flow, step) = LoginFlow::start(&client, email.clone()).await?;
                tracing::info!("Anmeldung gestartet für {}", logging::mask_email(&email));
                self.login = Some(Login { client, flow, server, email });
                self.advance(step).await?;
            }
            Cmd::SubmitCode(code) => {
                let login = self.login.as_mut().context("Die Anmeldung wurde nicht gestartet.")?;
                match login.flow.submit_code(&login.client, code.expose().trim()).await {
                    Ok(step) => self.advance(step).await?,
                    Err(error) => match friendly(&error) {
                        Some(text) => {
                            tracing::warn!("Anmeldung: {text} ({})", logging::variant_name(&error));
                            if matches!(error, AccountsError::EmailVerificationCodeExpired) {
                                login.flow.resend_code(&login.client).await?;
                            }
                            self.send(Event::Error(text.into()));
                        }
                        None => return Err(error.into()),
                    },
                }
            }
            Cmd::ResendCode => {
                let login = self.login.as_ref().context("Die Anmeldung wurde nicht gestartet.")?;
                login.flow.resend_code(&login.client).await?;
                self.log("Ein neuer Code wurde per E-Mail gesendet.");
            }
            Cmd::SubmitPassword(password) => {
                let login = self.login.as_mut().context("Die Anmeldung wurde nicht gestartet.")?;
                match login.flow.submit_password(&login.client, password.expose()).await {
                    Ok(step) => self.advance(step).await?,
                    Err(error) => match friendly(&error) {
                        Some(text) => {
                            tracing::warn!("Anmeldung: {text} ({})", logging::variant_name(&error));
                            self.send(Event::Error(text.into()));
                        }
                        None => return Err(error.into()),
                    },
                }
            }
            Cmd::CancelLogin => self.login = None,
            Cmd::RemoveAccount(id) => self.remove_account(&id).await?,
            Cmd::SetRoot { account, path } => self.set_root(&account, &path).await?,
            Cmd::PickRoot(account) => {
                let mut dialog = rfd::AsyncFileDialog::new();
                if let Some(root) = self.account(&account)?.root.as_ref() {
                    dialog = dialog.set_directory(&root.path);
                }
                if let Some(handle) = dialog.pick_folder().await {
                    self.set_root(&account, &handle.path().to_string_lossy()).await?;
                }
            }
            Cmd::SetDownload { account, on } => self.set_download(&account, on)?,
            Cmd::SetPaused { account, on } => {
                let a = self.settings.account_mut(&account)?;
                a.root.as_mut().context("Für dieses Konto ist noch kein Ordner gewählt.")?.paused = on;
                let name = a.name.clone();
                self.save_settings()?;
                self.log(format!("Abgleich für {name}: {}", if on { "pausiert" } else { "fortgesetzt" }));
            }
            Cmd::SetTags { account, tags } => {
                let a = self.settings.account_mut(&account)?;
                if a.tags == tags {
                    return Ok(());
                }
                a.tags = tags;
                self.save_settings()?;
                if self.sessions.contains_key(&account) && self.target(&account).is_ok() {
                    self.refresh(&account).await?;
                }
            }
            Cmd::Rename { account, name } => {
                let name = name.trim().to_owned();
                ensure!(!name.is_empty(), "Der Name darf nicht leer sein.");
                let a = self.settings.account_mut(&account)?;
                if a.name != name {
                    a.name = name;
                    self.save_settings()?;
                }
            }
            Cmd::LoadSaved(account) => self.load_saved(&account).await?,
            Cmd::Refresh(account) => self.refresh(&account).await?,
            Cmd::Sync(account) => {
                self.sync(&account, false).await?;
            }
            Cmd::ConfirmSync(account) => {
                self.sync(&account, true).await?;
            }
            Cmd::PreviewDownload(account) => {
                let session = self.session(&account)?;
                let t = self.target(&account)?;
                let preview = engine::preview(session, &t.root, None, Some(&t.selection)).await?;
                if preview.download_files() == 0 {
                    self.log("Auf dem Server liegt nichts, was hier fehlt. Herunterladen ist jetzt an.");
                    self.set_download(&account, true)?;
                } else {
                    self.send(Event::Preview { account, preview, reason: PreviewReason::EnableDownload });
                }
            }
            Cmd::ConflictDone { account, collection, title } => {
                let user_id = self.account(&account)?.user_id;
                let root = self.target(&account)?.root;
                let key = crate::local::Key { collection, title };
                let mut sync_state = state::SyncState::load(&root, user_id)?;
                if sync_state.remove_conflict(&key) {
                    sync_state.save_if_changed()?;
                    self.log(format!("Konflikt-Hinweis entfernt: {}/{} (die Datei bleibt)", key.collection, key.title));
                }
                if self.sessions.contains_key(&account) {
                    self.refresh(&account).await?;
                }
            }
            Cmd::SetVerbose(on) => {
                logging::set_verbose(on);
                self.settings.verbose_until = on.then(|| {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis() as i64)
                        + 24 * 3600 * 1000
                });
                self.save_settings()?;
            }
            Cmd::SetSchedule(schedule) => {
                if self.settings.schedule != schedule {
                    self.settings.schedule = schedule;
                    self.save_settings()?;
                    self.log(format!("Hintergrund-Abgleich: {}", schedule.label()));
                }
            }
            Cmd::SyncAll => {
                let ids: Vec<AccountId> = self
                    .settings
                    .accounts
                    .iter()
                    .filter(|a| a.root.as_ref().is_some_and(|r| !r.paused) && self.sessions.contains_key(&a.id))
                    .map(|a| a.id.clone())
                    .collect();
                ensure!(!ids.is_empty(), "Kein angemeldetes Konto mit Ordner zum Abgleichen.");
                let mut failed = 0;
                for id in ids {
                    match self.sync(&id, false).await {
                        Ok(_) => {}
                        Err(error) => {
                            failed += 1;
                            let id = logging::report("Abgleich fehlgeschlagen", &error);
                            self.log(format!("FEHLER: {error:#} (Fehler {id})"));
                        }
                    }
                    if crate::progress::cancelled() {
                        self.log("Angehalten; die übrigen Ordner werden nicht abgeglichen.");
                        break;
                    }
                }
                ensure!(failed == 0, "{failed} Abgleich(e) mit Fehlern; siehe Protokoll.");
            }
        }
        Ok(())
    }

    async fn init(&mut self) -> Result<()> {
        match tokio::task::spawn_blocking(settings::load_or_migrate).await? {
            Ok((settings, notes)) => {
                self.settings = settings;
                for note in notes {
                    self.log(note);
                }
            }
            Err(error) => {
                self.settings_broken = true;
                self.send(Event::Settings(self.settings.clone()));
                bail!("{error:#}");
            }
        }
        self.send(Event::Settings(self.settings.clone()));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        match self.settings.verbose_until {
            Some(until) if until > now => logging::set_verbose(true),
            Some(_) => {
                self.settings.verbose_until = None;
                self.save_settings()?;
                tracing::info!("ausführliches Protokoll nach 24 h wieder aus");
            }
            None => {}
        }
        tracing::info!(
            "Einstellungen: {} Konten{}",
            self.settings.accounts.len(),
            self.settings
                .accounts
                .iter()
                .map(|a| format!(
                    "; {} ({}, {}): ordner={} herunterladen={} pausiert={} tags={:?}",
                    a.name,
                    logging::mask_email(&a.email),
                    a.server,
                    a.root.as_ref().map_or("–".into(), |r| logging::tilde(&r.path)),
                    a.root.as_ref().is_some_and(|r| r.download),
                    a.root.as_ref().is_some_and(|r| r.paused),
                    a.tags
                ))
                .collect::<String>()
        );
        for account in self.settings.accounts.clone() {
            let id = account.id.clone();
            let stored = match tokio::task::spawn_blocking(move || account::load(&id)).await? {
                Ok(stored) => stored,
                Err(error) => {
                    self.log(format!("Konto {}: {error:#}", account.name));
                    None
                }
            };
            let Some(stored) = stored else {
                self.send(Event::SignedIn { account: account.id.clone(), yes: false });
                continue;
            };
            match account::open_session(&stored).await {
                Ok(session) => {
                    self.sessions.insert(account.id.clone(), (session, stored));
                    self.send(Event::SignedIn { account: account.id.clone(), yes: true });
                }
                Err(error) => {
                    self.log(format!("Konto {} ließ sich nicht öffnen: {error:#}", account.name));
                    self.send(Event::SignedIn { account: account.id.clone(), yes: false });
                }
            }
        }
        for account in self.settings.accounts.clone() {
            if self.sessions.contains_key(&account.id)
                && account.root.as_ref().is_some_and(|r| Path::new(&r.path).is_dir())
                && let Err(error) = self.load_saved(&account.id).await
            {
                self.log(format!("Stand für {} nicht lesbar: {error:#}", account.name));
            }
        }
        Ok(())
    }

    async fn advance(&mut self, step: LoginStep) -> Result<()> {
        tracing::info!("Anmeldung: nächster Schritt {}", match &step {
            LoginStep::EmailCode => "E-Mail-Code",
            LoginStep::Password => "Passwort",
            LoginStep::SecondFactor { totp: true, .. } => "Authenticator-Code",
            LoginStep::SecondFactor { .. } => "Passkey (nicht unterstützt)",
            LoginStep::Complete(_) => "fertig",
        });
        match step {
            LoginStep::EmailCode => self.send(Event::NeedCode),
            LoginStep::Password => self.send(Event::NeedPassword),
            LoginStep::SecondFactor { totp: true, .. } => self.send(Event::NeedTotp),
            LoginStep::SecondFactor { .. } => {
                bail!("Anmeldung mit Passkey wird noch nicht unterstützt. Bitte Authenticator-Code nutzen.")
            }
            LoginStep::Complete(mut authenticated) => {
                let login = self.login.take().context("Die Anmeldung wurde nicht gestartet.")?;
                let stored = account::from_authenticated(&login.server, &login.email, &mut authenticated)?;
                self.finish_login(stored).await?;
            }
        }
        Ok(())
    }

    /// Nach der Anmeldung: vorhandenes Konto erneuern oder neues anlegen (jedes Konto nur einmal).
    async fn finish_login(&mut self, stored: Stored) -> Result<()> {
        let existing = self.settings.find_login(stored.user_id, &stored.email, &stored.origin).map(|a| a.id.clone());
        tracing::info!(
            "Anmeldung erfolgreich: user_id={} server={} email={} pq_schluessel={} vorhandenes_konto={}",
            stored.user_id,
            stored.origin,
            logging::mask_email(&stored.email),
            stored.pq_key_attributes.is_some(),
            existing.is_some()
        );
        let id = existing.clone().unwrap_or_else(settings::new_id);
        let (save_id, to_save) = (id.clone(), stored.clone());
        tokio::task::spawn_blocking(move || account::save(&save_id, &to_save)).await??;
        let session = account::open_session(&stored).await?;
        if existing.is_none() {
            let mut new = Account {
                id: id.clone(),
                email: stored.email.clone(),
                server: stored.origin.clone(),
                name: settings::default_name(&stored.email),
                user_id: stored.user_id,
                tags: TagSelection::default(),
                root: None,
            };
            // Ordner aus der alten Einstellung für das erste Konto vorschlagen, wenn er die Regeln erfüllt.
            if let Some(folder) = self.settings.suggested_root.clone()
                && let Ok(path) = self.settings.check_root(&id, Path::new(&folder))
            {
                new.root = Some(Root { path: path.to_string_lossy().into_owned(), download: false, paused: false });
                self.settings.suggested_root = None;
            }
            self.settings.accounts.push(new);
            self.log(format!("Konto {} hinzugefügt.", stored.email));
        } else {
            self.log(format!("Konto {} neu angemeldet.", stored.email));
        }
        self.sessions.insert(id.clone(), (session, stored));
        self.save_settings()?;
        self.send(Event::SignedIn { account: id.clone(), yes: true });
        self.send(Event::LoginDone(id.clone()));
        if self.target(&id).is_ok() {
            self.load_saved(&id).await?;
        }
        Ok(())
    }

    async fn remove_account(&mut self, id: &str) -> Result<()> {
        let account = self.account(id)?.clone();
        if let Some((session, stored)) = self.sessions.remove(id) {
            drop(session);
            // Sitzung auf dem Server beenden; scheitert das, bleibt nur ein ungenutzter Token.
            if let Ok(client) = account::client(&stored.origin) {
                client.set_auth_token(Some(ente_core::b64::encode_url_safe(&stored.token)));
                if let Err(error) = client.logout().await {
                    self.log(format!("Abmelden auf dem Server nicht möglich ({error}); Konto wird trotzdem entfernt."));
                }
            }
        }
        let key_id = id.to_owned();
        tokio::task::spawn_blocking(move || account::forget(&key_id)).await??;
        if let Some(root) = &account.root
            && let Some(aside) = state::set_aside(Path::new(&root.path), account.user_id)?
        {
            self.log(format!("Zustand beiseitegelegt: {}", aside.display()));
        }
        self.settings.accounts.retain(|a| a.id != id);
        self.save_settings()?;
        self.send(Event::SignedIn { account: id.to_owned(), yes: false });
        self.log(format!(
            "Konto {} entfernt. Lokale Dateien und Daten auf dem Server sind unverändert.",
            account.email
        ));
        Ok(())
    }
}
