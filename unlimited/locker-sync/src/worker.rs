//! Arbeiter im Hintergrund-Thread: führt alles aus, was Netz oder Platte braucht,
//! damit die Oberfläche nie hängt. Die Oberfläche schickt `Cmd`, der Arbeiter antwortet mit `Event`.

use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

use anyhow::{Context, Result};
use ente_accounts::{
    AccountsClient, Error as AccountsError,
    login::{LoginFlow, LoginStep},
};
use ente_core::{Session, http::{Api, ApiConfig, Http}};

use crate::{
    account::{self, Stored},
    engine::{self, Row},
};

pub enum Cmd {
    /// Beim Start: gespeichertes Konto laden.
    Init,
    StartLogin { server: String, email: String },
    SubmitCode(String),
    ResendCode,
    SubmitPassword(String),
    Logout,
    Refresh { folder: String },
    /// Abgleich in beide Richtungen.
    Sync { folder: String },
    PickFolder,
}

pub enum Event {
    LoggedOut,
    NeedCode,
    NeedPassword,
    NeedTotp,
    LoggedIn { email: String, server: String },
    Rows(Vec<Row>),
    Log(String),
    Error(String),
    Busy(bool),
    Folder(String),
}

struct Worker {
    events: Sender<Event>,
    repaint: Box<dyn Fn() + Send>,
    client: Option<AccountsClient>,
    flow: Option<LoginFlow>,
    login_server: String,
    login_email: String,
    session: Option<Session>,
}

pub fn spawn(repaint: impl Fn() + Send + 'static) -> (Sender<Cmd>, Receiver<Event>) {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (event_tx, event_rx) = channel::<Event>();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Laufzeit konnte nicht starten");
        let mut worker = Worker {
            events: event_tx,
            repaint: Box::new(repaint),
            client: None,
            flow: None,
            login_server: String::new(),
            login_email: String::new(),
            session: None,
        };
        while let Ok(cmd) = cmd_rx.recv() {
            worker.send(Event::Busy(true));
            if let Err(error) = runtime.block_on(worker.handle(cmd)) {
                worker.send(Event::Error(format!("{error:#}")));
            }
            worker.send(Event::Busy(false));
        }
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

impl Worker {
    fn send(&self, event: Event) {
        let _ = self.events.send(event);
        (self.repaint)();
    }

    fn send_status(&self, status: engine::Status) {
        for problem in &status.problems {
            self.log(format!("nicht lesbar: {problem}"));
        }
        if status.skipped_items > 0 {
            self.log(format!(
                "{} Notizen, Zugangsdaten u. Ä. werden nicht synchronisiert (nur in Locker sichtbar).",
                status.skipped_items
            ));
        }
        self.send(Event::Rows(status.rows));
    }

    fn log(&self, text: impl Into<String>) {
        self.send(Event::Log(text.into()));
    }

    async fn handle(&mut self, cmd: Cmd) -> Result<()> {
        match cmd {
            Cmd::Init => {
                match tokio::task::spawn_blocking(account::load).await?? {
                    Some(stored) => self.activate(stored).await?,
                    None => self.send(Event::LoggedOut),
                }
            }
            Cmd::StartLogin { server, email } => {
                let server = server.trim().trim_end_matches('/').to_owned();
                let email = email.trim().to_lowercase();
                anyhow::ensure!(!email.is_empty(), "Bitte E-Mail-Adresse eingeben.");
                anyhow::ensure!(server.starts_with("https://") || server.starts_with("http://"), "Die Server-Adresse muss mit https:// beginnen.");
                let mut config = ApiConfig::new(server.clone());
                config.user_agent = Some(account::USER_AGENT.into());
                Api::new(Http::new()?, config)
                    .ping()
                    .await
                    .context("Der Server ist nicht erreichbar. Adresse und Internetverbindung prüfen.")?;
                let client = account::client(&server)?;
                let (flow, step) = LoginFlow::start(&client, email.clone()).await?;
                self.client = Some(client);
                self.flow = Some(flow);
                self.login_server = server;
                self.login_email = email;
                self.advance(step).await?;
            }
            Cmd::SubmitCode(code) => {
                let (Some(client), Some(flow)) = (&self.client, &mut self.flow) else {
                    anyhow::bail!("Die Anmeldung wurde nicht gestartet.");
                };
                match flow.submit_code(client, code.trim()).await {
                    Ok(step) => self.advance(step).await?,
                    Err(error) => match friendly(&error) {
                        Some(text) => {
                            if matches!(error, AccountsError::EmailVerificationCodeExpired) {
                                flow.resend_code(client).await?;
                            }
                            self.send(Event::Error(text.into()));
                        }
                        None => return Err(error.into()),
                    },
                }
            }
            Cmd::ResendCode => {
                let (Some(client), Some(flow)) = (&self.client, &self.flow) else {
                    anyhow::bail!("Die Anmeldung wurde nicht gestartet.");
                };
                flow.resend_code(client).await?;
                self.log("Ein neuer Code wurde per E-Mail gesendet.");
            }
            Cmd::SubmitPassword(password) => {
                let (Some(client), Some(flow)) = (&self.client, &mut self.flow) else {
                    anyhow::bail!("Die Anmeldung wurde nicht gestartet.");
                };
                match flow.submit_password(client, &password).await {
                    Ok(step) => self.advance(step).await?,
                    Err(error) => match friendly(&error) {
                        Some(text) => self.send(Event::Error(text.into())),
                        None => return Err(error.into()),
                    },
                }
            }
            Cmd::Logout => {
                if let Some(session) = self.session.take() {
                    drop(session);
                }
                if let Some(client) = &self.client {
                    let _ = client.logout().await;
                }
                tokio::task::spawn_blocking(account::forget).await??;
                self.client = None;
                self.flow = None;
                self.send(Event::LoggedOut);
            }
            Cmd::Refresh { folder } => {
                let session = self.session.as_ref().context("Nicht angemeldet.")?;
                let status = engine::status(session, &PathBuf::from(folder), None).await?;
                self.send_status(status);
            }
            Cmd::Sync { folder } => {
                let session = self.session.as_ref().context("Nicht angemeldet.")?;
                let root = PathBuf::from(&folder);
                let events = self.events.clone();
                let mut log = |text: String| {
                    let _ = events.send(Event::Log(text));
                };
                let options = engine::Options { upload: true, download: true, tag_filter: None, dry_run: false };
                let s = engine::run(session, &root, options, &mut log).await?;
                self.log(format!(
                    "Fertig: {} hochgeladen, {} ersetzt, {} heruntergeladen, {} lokal aktualisiert, {} Konflikte, {} Fehler.",
                    s.uploaded, s.replaced, s.downloaded, s.updated_locally, s.conflicts, s.failed
                ));
                let status = engine::status(session, &root, None).await?;
                self.send_status(status);
            }
            Cmd::PickFolder => {
                if let Some(handle) = rfd::AsyncFileDialog::new().pick_folder().await {
                    self.send(Event::Folder(handle.path().to_string_lossy().into_owned()));
                }
            }
        }
        Ok(())
    }

    async fn advance(&mut self, step: LoginStep) -> Result<()> {
        match step {
            LoginStep::EmailCode => self.send(Event::NeedCode),
            LoginStep::Password => self.send(Event::NeedPassword),
            LoginStep::SecondFactor { totp: true, .. } => self.send(Event::NeedTotp),
            LoginStep::SecondFactor { .. } => {
                anyhow::bail!("Anmeldung mit Passkey wird noch nicht unterstützt. Bitte Authenticator-Code nutzen.")
            }
            LoginStep::Complete(mut authenticated) => {
                let stored = account::from_authenticated(&self.login_server, &self.login_email, &mut authenticated)?;
                let to_save = stored.clone();
                tokio::task::spawn_blocking(move || account::save(&to_save)).await??;
                self.flow = None;
                self.activate(stored).await?;
            }
        }
        Ok(())
    }

    async fn activate(&mut self, stored: Stored) -> Result<()> {
        let session = account::open_session(&stored).await?;
        self.client = Some(account::client(&stored.origin)?);
        if let Some(client) = &self.client {
            client.set_auth_token(Some(ente_core::b64::encode_url_safe(&stored.token)));
        }
        self.session = Some(session);
        self.send(Event::LoggedIn { email: stored.email, server: stored.origin });
        Ok(())
    }
}
