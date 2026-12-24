//! Hintergrunddienst (SYNC-PLAN.md, Meilenstein 9): gleicht alle eingerichteten Roots von
//! selbst ab, nach lokalen Änderungen (inotify, nach kurzer Ruhe) und in festen Abständen.
//! Er startet über XDG-Autostart, schreibt seinen Stand nach `dienst.json` (das Fenster liest
//! ihn) und zeigt ein Symbol in der Leiste (`tray.rs`).
//!
//! Was er nie allein tut: den ersten Abgleich eines Ordners, großes Herunterladen, Herunterladen
//! bei ausgeschaltetem Schalter. Die Einstellungen schreibt er nicht (außer dem Umzug v1 → v2).

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use ente_core::Session;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{
    account,
    engine::{self, State},
    lock, logging, progress,
    settings::{self, Schedule, Settings},
    state, tray,
};

pub const AUTOSTART_FILE: &str = "ente-locker-sync-dienst.desktop";
const REPORT_FILE: &str = "dienst.json";
const PAUSE_FILE: &str = "dienst-pausiert";

// ---------- Zustand ----------

/// Zustand eines Kontos bzw. des ganzen Dienstes (für Symbol und Fenster).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Health {
    Synchron,
    Laeuft,
    Problem,
    Wartet,
    Abgemeldet,
    Offline,
    Pausiert,
    KeinOrdner,
    /// Noch nicht geprüft (gerade gestartet).
    #[default]
    Unbekannt,
}

impl Health {
    pub fn label(self) -> &'static str {
        match self {
            Health::Synchron => "synchron",
            Health::Laeuft => "läuft",
            Health::Problem => "Problem",
            Health::Wartet => "wartet auf Bestätigung",
            Health::Abgemeldet => "abgemeldet",
            Health::Offline => "offline",
            Health::Pausiert => "pausiert",
            Health::KeinOrdner => "kein Ordner gewählt",
            Health::Unbekannt => "noch nicht geprüft",
        }
    }

    /// Gewicht für den Gesamtzustand: der „schlimmste“ gewinnt.
    fn weight(self) -> u8 {
        match self {
            Health::Problem => 7,
            Health::Wartet => 6,
            Health::Abgemeldet => 5,
            Health::Offline => 4,
            Health::Laeuft => 3,
            Health::Unbekannt => 2,
            Health::Synchron => 1,
            Health::Pausiert | Health::KeinOrdner => 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountReport {
    pub id: String,
    pub name: String,
    pub state: Health,
    /// Kurzer Text für Tooltip und Fenster.
    #[serde(default)]
    pub detail: String,
    /// Ende des letzten Laufs und des letzten Laufs ohne Probleme (ISO, UTC).
    #[serde(default)]
    pub last_run: Option<String>,
    #[serde(default)]
    pub last_ok: Option<String>,
    /// Zählt jeden Lauf; das Fenster lädt die Statusliste neu, wenn er sich ändert.
    #[serde(default)]
    pub runs: u64,
}

/// Inhalt von `dienst.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub pid: u32,
    pub version: String,
    pub started: String,
    pub updated: String,
    pub paused: bool,
    /// Gerade läuft ein Abgleich.
    pub running: bool,
    /// Dienst wurde beendet (Zeit), sonst `None`.
    #[serde(default)]
    pub stopped: Option<String>,
    #[serde(default)]
    pub next_run: Option<String>,
    #[serde(default)]
    pub watching: bool,
    #[serde(default)]
    pub accounts: Vec<AccountReport>,
}

impl Report {
    /// Gesamtzustand: pausiert, sonst der schlimmste Zustand der Konten.
    pub fn overall(&self) -> Health {
        if self.paused {
            return Health::Pausiert;
        }
        if self.running {
            return Health::Laeuft;
        }
        self.accounts.iter().map(|a| a.state).max_by_key(|h| h.weight()).unwrap_or(Health::KeinOrdner)
    }

    fn account_mut(&mut self, id: &str, name: &str) -> &mut AccountReport {
        if let Some(i) = self.accounts.iter().position(|a| a.id == id) {
            let a = &mut self.accounts[i];
            a.name = name.to_owned();
            return a;
        }
        self.accounts.push(AccountReport { id: id.into(), name: name.into(), ..Default::default() });
        self.accounts.last_mut().expect("eben angelegt")
    }
}

pub fn report_path() -> PathBuf {
    state::state_dir().join(REPORT_FILE)
}

pub fn write_report(report: &Report) -> Result<()> {
    let path = report_path();
    let dir = path.parent().context("Zustandsordner fehlt")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&serde_json::to_vec_pretty(report)?)?;
    tmp.persist(&path).map_err(|e| e.error)?;
    Ok(())
}

pub fn read_report() -> Option<Report> {
    serde_json::from_slice(&fs::read(report_path()).ok()?).ok()
}

// ---------- Pause, Autostart, Starten und Beenden ----------

fn pause_path() -> Result<PathBuf> {
    Ok(settings::config_dir()?.join(PAUSE_FILE))
}

pub fn is_paused() -> bool {
    pause_path().is_ok_and(|p| p.exists())
}

pub fn set_paused(on: bool) -> Result<()> {
    let path = pause_path()?;
    if on {
        fs::create_dir_all(path.parent().context("Konfigurationsordner fehlt")?)?;
        fs::write(&path, "Hintergrund-Abgleich pausiert. Datei entfernen oder im Fenster fortsetzen.\n")?;
    } else if path.exists() {
        fs::remove_file(&path)?;
    }
    tracing::info!(target: logging::USER_TARGET, "Hintergrund-Abgleich {}", if on { "pausiert" } else { "fortgesetzt" });
    Ok(())
}

pub fn autostart_path() -> Result<PathBuf> {
    Ok(dirs::config_dir().context("Konfigurationsordner nicht gefunden")?.join("autostart").join(AUTOSTART_FILE))
}

pub fn autostart_enabled() -> bool {
    autostart_path().is_ok_and(|p| p.exists())
}

/// Inhalt der Autostart-Datei. `exe`: Pfad zur Kommandozeile (`ente-locker-sync`).
pub fn autostart_contents(exe: &Path) -> String {
    let exe = exe.to_string_lossy();
    let exec = if exe.contains([' ', '"', '\'', '\\']) { format!("\"{}\"", exe.replace('"', "\\\"")) } else { exe.into_owned() };
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Locker-Sync (Hintergrund)\n\
         Comment=Gleicht die Ordner mit Ente Locker im Hintergrund ab\n\
         Exec={exec} dienst\n\
         Icon=ente-locker-sync\n\
         Terminal=false\n\
         NoDisplay=true\n\
         X-GNOME-Autostart-enabled=true\n\
         X-GNOME-Autostart-Delay=10\n"
    )
}

pub fn enable_autostart(exe: &Path) -> Result<PathBuf> {
    let path = autostart_path()?;
    fs::create_dir_all(path.parent().context("Autostart-Ordner fehlt")?)?;
    fs::write(&path, autostart_contents(exe)).with_context(|| format!("{} nicht schreibbar", path.display()))?;
    tracing::info!(target: logging::USER_TARGET, "Hintergrund-Abgleich eingeschaltet ({})", logging::tilde(&path));
    Ok(path)
}

/// Entfernt nur unsere eigene Autostart-Datei.
pub fn disable_autostart() -> Result<()> {
    let path = autostart_path()?;
    if path.exists() {
        fs::remove_file(&path).with_context(|| format!("{} nicht entfernbar", path.display()))?;
    }
    tracing::info!(target: logging::USER_TARGET, "Hintergrund-Abgleich ausgeschaltet");
    Ok(())
}

/// PID des laufenden Dienstes, falls einer läuft (die Dienst-Sperre ist belegt).
pub fn running_pid() -> Option<u32> {
    match lock::try_lock(&lock::daemon_lock_path()) {
        Ok(None) => read_report().map(|r| r.pid).filter(|p| *p > 0),
        _ => None,
    }
}

/// Pfad eines Programms neben dem laufenden (gleiche Installation), sonst über `PATH`.
pub fn sibling_exe(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(name)))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Startet ein Programm losgelöst (eigene Prozessgruppe, überlebt das aufrufende Fenster).
pub fn spawn_detached(exe: &Path, args: &[&str]) -> Result<()> {
    use std::os::unix::process::CommandExt;
    let mut child = std::process::Command::new(exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| format!("{} nicht startbar", exe.display()))?;
    tracing::info!("gestartet: {} {} (PID {})", logging::tilde(exe), args.join(" "), child.id());
    // Kein Zombie, wenn das Kind vor uns endet.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn start() -> Result<()> {
    spawn_detached(&sibling_exe("ente-locker-sync"), &["dienst"])
}

/// Beendet den laufenden Dienst mit SIGTERM (ein Abgleich hält sauber an). `false`: lief nicht.
pub fn stop() -> Result<bool> {
    let Some(pid) = running_pid() else { return Ok(false) };
    let pid = i32::try_from(pid).context("ungültige PID")?;
    // SAFETY: einfacher Systemaufruf, kein Speicherzugriff.
    if unsafe { libc::kill(pid, libc::SIGTERM) } != 0 {
        bail!("Dienst (PID {pid}) ließ sich nicht beenden: {}", std::io::Error::last_os_error());
    }
    tracing::info!(target: logging::USER_TARGET, "Hintergrunddienst (PID {pid}) wird beendet");
    Ok(true)
}

// ---------- Fehlerarten ----------

pub fn is_auth_error(error: &anyhow::Error) -> bool {
    use ente_core::http::Error as H;
    let http = |e: &H| matches!(e, H::Http { status: 401 | 403, .. } | H::Api { status: 401 | 403, .. });
    error.chain().any(|c| {
        c.downcast_ref::<H>().is_some_and(http)
            || matches!(c.downcast_ref::<ente_accounts::Error>(), Some(ente_accounts::Error::Http(inner)) if http(inner))
    })
}

pub fn is_network_error(error: &anyhow::Error) -> bool {
    error.chain().any(|c| {
        matches!(c.downcast_ref::<ente_core::http::Error>(), Some(ente_core::http::Error::Network(_)))
            || c.downcast_ref::<reqwest::Error>().is_some_and(|e| e.is_connect() || e.is_timeout())
    })
}

// ---------- Dienst-Schleife ----------

/// Weckruf für die Schleife (aus Dateiüberwachung, Symbol oder Signal).
#[derive(Debug, Clone)]
pub enum Wake {
    /// Lokale Änderung unter dem Root dieses Kontos.
    Local(String),
    SyncNow,
    PauseToggled,
    Quit,
}

pub struct Options {
    pub tray: bool,
    /// Fester Abstand der ganzen Abgleiche (Kommandozeile `--intervall`); sonst gilt der Takt
    /// aus den Einstellungen (`Settings::schedule`).
    pub interval: Option<Duration>,
    /// Ruhezeit nach der letzten lokalen Änderung, bevor abgeglichen wird.
    pub quiet: Duration,
    /// Nur einen Durchgang, dann beenden (für Tests).
    pub once: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { tray: true, interval: None, quiet: Duration::from_secs(20), once: false }
    }
}

struct Daemon {
    report: Report,
    sessions: HashMap<String, Session>,
    tray: Option<tray::Handle>,
}

impl Daemon {
    async fn publish(&mut self) {
        self.report.updated = state::iso_now();
        self.report.paused = is_paused();
        if let Err(error) = write_report(&self.report) {
            tracing::warn!("dienst.json nicht schreibbar: {error:#}");
        }
        if let Some(tray) = &self.tray {
            tray.show(self.report.clone()).await;
        }
    }

    /// Gleicht ein Konto ab und setzt seinen Zustand.
    async fn sync_account(&mut self, account: &settings::Account) {
        let (health, detail, ok) = self.sync_inner(account).await;
        let now = state::iso_now();
        let entry = self.report.account_mut(&account.id, &account.name);
        if health != entry.state || detail != entry.detail {
            tracing::info!(target: logging::USER_TARGET, "Hintergrund {}: {}{}", account.name, health.label(),
                if detail.is_empty() { String::new() } else { format!(" ({detail})") });
        }
        entry.state = health;
        entry.detail = detail;
        if !matches!(health, Health::Pausiert | Health::KeinOrdner | Health::Abgemeldet) {
            entry.last_run = Some(now.clone());
            entry.runs += 1;
        }
        if ok {
            entry.last_ok = Some(now);
        }
    }

    async fn sync_inner(&mut self, account: &settings::Account) -> (Health, String, bool) {
        let Some(root) = &account.root else { return (Health::KeinOrdner, String::new(), false) };
        if root.paused {
            return (Health::Pausiert, "im Fenster pausiert".into(), false);
        }
        let path = PathBuf::from(&root.path);
        if !path.is_dir() {
            return (Health::Problem, format!("Ordner {} nicht erreichbar", logging::tilde(&path)), false);
        }
        if !self.sessions.contains_key(&account.id) {
            let id = account.id.clone();
            let stored = match tokio::task::spawn_blocking(move || account::load(&id)).await {
                Ok(Ok(Some(stored))) => stored,
                Ok(Ok(None)) => return (Health::Abgemeldet, "im Fenster anmelden".into(), false),
                Ok(Err(error)) => return (Health::Abgemeldet, format!("Schlüsselbund: {error:#}"), false),
                Err(error) => return (Health::Problem, format!("{error}"), false),
            };
            match account::open_session(&stored).await {
                Ok(session) => {
                    self.sessions.insert(account.id.clone(), session);
                }
                Err(error) if is_network_error(&error) => return (Health::Offline, "keine Verbindung".into(), false),
                Err(error) => return (Health::Problem, format!("{error:#}"), false),
            }
        }
        let session = &self.sessions[&account.id];
        if !state::SyncState::exists(&path, session.user_id) {
            return (Health::Wartet, "erster Abgleich: bitte im Fenster bestätigen".into(), false);
        }
        self.report.running = true;
        self.report.account_mut(&account.id, &account.name).state = Health::Laeuft;
        self.publish().await;
        let session = &self.sessions[&account.id];
        let options = engine::Options {
            upload: true,
            download: root.download,
            tag_filter: None,
            selection: Some(&account.tags),
            dry_run: false,
            download_limit: Some(engine::DOWNLOAD_LIMIT),
        };
        let mut log = |_line: String| {};
        let result = engine::run(session, &path, options, &mut log).await;
        self.report.running = false;
        let summary = match result {
            Ok(s) => s,
            Err(error) if lock::is_busy(&error) => return (Health::Laeuft, "Abgleich läuft gerade im Fenster".into(), false),
            Err(error) if progress::is_cancel(&error) => return (Health::Problem, "angehalten".into(), false),
            Err(error) if is_auth_error(&error) => {
                self.sessions.remove(&account.id);
                return (Health::Abgemeldet, "Anmeldung abgelaufen: im Fenster neu anmelden".into(), false);
            }
            Err(error) if is_network_error(&error) => return (Health::Offline, "keine Verbindung zum Server".into(), false),
            Err(error) => {
                let id = logging::report("Hintergrund-Abgleich fehlgeschlagen", &error);
                return (Health::Problem, format!("{error:#} (Fehler {id})"), false);
            }
        };
        let rows = match engine::status_saved(session, &path, Some(&account.tags), &summary.failures, root.download).await {
            Ok((status, _, _)) => status.rows,
            Err(error) => {
                tracing::warn!("Stand nach Hintergrund-Abgleich nicht gespeichert: {error:#}");
                Vec::new()
            }
        };
        let conflicts = rows.iter().filter(|r| r.state == State::Conflict).count();
        let errors = rows.iter().filter(|r| r.state == State::Error).count().max(summary.failed);
        if summary.cancelled {
            return (Health::Problem, "angehalten".into(), false);
        }
        if errors > 0 || conflicts > 0 {
            let mut parts = Vec::new();
            if errors > 0 {
                parts.push(format!("{errors} Fehler"));
            }
            if conflicts > 0 {
                parts.push(format!("{conflicts} Konflikte"));
            }
            return (Health::Problem, parts.join(", "), false);
        }
        if let Some(held) = summary.held_back {
            return (
                Health::Wartet,
                format!(
                    "{} Dateien ({}) zum Herunterladen: bitte im Fenster bestätigen",
                    held.download_files(),
                    logging::human_bytes(held.download_bytes())
                ),
                false,
            );
        }
        let done = summary.uploaded + summary.replaced + summary.downloaded + summary.updated_locally;
        (Health::Synchron, if done > 0 { format!("{done} Dateien abgeglichen") } else { String::new() }, true)
    }
}

/// Dateiüberwachung der Roots; meldet `Wake::Local(konto)`.
fn watch(roots: &BTreeMap<PathBuf, String>, wake: &UnboundedSender<Wake>) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let map = roots.clone();
    let tx = wake.clone();
    let mut watcher = match notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if matches!(event.kind, notify::EventKind::Access(_)) {
            return;
        }
        for path in &event.paths {
            // Eigene Zwischendateien (`.name.partial`) und versteckte Dateien zählen nicht.
            if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
                continue;
            }
            if let Some((_, id)) = map.iter().find(|(root, _)| path.starts_with(root)) {
                let _ = tx.send(Wake::Local(id.clone()));
            }
        }
    }) {
        Ok(w) => w,
        Err(error) => {
            tracing::warn!("Dateiüberwachung nicht verfügbar, nur Intervall: {error}");
            return None;
        }
    };
    for root in roots.keys() {
        if let Err(error) = watcher.watch(root, RecursiveMode::Recursive) {
            tracing::warn!(
                "Dateiüberwachung für {} nicht möglich (Grenze fs.inotify.max_user_watches?), nur Intervall: {error}",
                logging::tilde(root)
            );
        }
    }
    Some(watcher)
}

fn signals(wake: UnboundedSender<Wake>) {
    tokio::spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else {
            return;
        };
        tokio::select! {
            _ = term.recv() => logging::set_end_reason("SIGTERM"),
            _ = int.recv() => logging::set_end_reason("SIGINT"),
        }
        progress::request_cancel();
        let _ = wake.send(Wake::Quit);
    });
}

fn load_settings() -> Result<Settings> {
    settings::load_or_migrate().map(|(s, notes)| {
        for note in notes {
            tracing::info!(target: logging::USER_TARGET, "{note}");
        }
        s
    })
}

/// Läuft, bis der Dienst beendet wird (SIGTERM, Menü „Hintergrund beenden“) oder bei `once`
/// nach einem Durchgang.
pub async fn run(options: Options) -> Result<()> {
    // Höchstens ein Dienst pro Person. Kurz warten, falls gerade jemand nur nachsieht.
    let mut guard = None;
    for _ in 0..5 {
        guard = lock::try_lock(&lock::daemon_lock_path())?;
        if guard.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    let Some(_guard) = guard else { bail!("Der Hintergrunddienst läuft schon.") };

    let (wake_tx, mut wake_rx): (UnboundedSender<Wake>, UnboundedReceiver<Wake>) = unbounded_channel();
    signals(wake_tx.clone());
    let tray = if options.tray { tray::spawn(wake_tx.clone()).await } else { None };
    let mut daemon = Daemon {
        report: Report {
            pid: std::process::id(),
            version: logging::version_line(),
            started: state::iso_now(),
            ..Default::default()
        },
        sessions: HashMap::new(),
        tray,
    };
    tracing::info!(target: logging::USER_TARGET, "Hintergrunddienst gestartet (Ruhezeit {})",
        logging::human_duration(options.quiet));

    let mut watched: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut watcher: Option<notify::RecommendedWatcher> = None;
    let mut pending: HashMap<String, Instant> = HashMap::new();
    // Zeiten der ganzen Abgleiche als Uhrzeit (ms seit 1970), nicht als `Instant`: Der läuft im
    // Ruhezustand des Rechners nicht weiter, und „um Mitternacht“ wäre danach verschoben.
    let mut last_full: Option<i64> = None;
    let mut next_full = state::now_ms();
    let mut schedule: Option<Schedule> = None;
    let mut was_paused = is_paused();
    let mut quit = false;

    while !quit {
        let settings = match tokio::task::spawn_blocking(load_settings).await? {
            Ok(s) => s,
            Err(error) => {
                tracing::error!("Einstellungen nicht lesbar, nächster Versuch beim nächsten Intervall: {error:#}");
                Settings::default()
            }
        };
        // Konten, die es nicht mehr gibt, verschwinden aus dem Stand.
        daemon.report.accounts.retain(|a| settings.account(&a.id).is_some());
        daemon.sessions.retain(|id, _| settings.account(id).is_some());

        // Überwachte Roots an die Einstellungen anpassen.
        let roots: BTreeMap<PathBuf, String> = settings
            .accounts
            .iter()
            .filter_map(|a| a.root.as_ref().filter(|r| !r.paused).map(|r| (PathBuf::from(&r.path), a.id.clone())))
            .filter(|(p, _)| p.is_dir())
            .collect();
        if roots != watched {
            drop(watcher.take()); // alte Überwachung erst beenden
            watcher = watch(&roots, &wake_tx);
            watched = roots;
        }
        daemon.report.watching = watcher.is_some();

        // Takt aus den Einstellungen; geändert wird der nächste Lauf neu berechnet.
        let current = settings.schedule;
        if schedule != Some(current) {
            if schedule.is_some() {
                tracing::info!(target: logging::USER_TARGET, "Hintergrund-Abgleich jetzt {}", current.label());
            }
            schedule = Some(current);
            if options.interval.is_none() && last_full.is_some() {
                next_full = current.next_ms(last_full, state::now_ms());
            }
        }
        if !current.follows_changes() {
            pending.clear();
        }
        // Im Fenster fortgesetzt: sofort abgleichen, wie über das Symbol.
        let paused = is_paused();
        if was_paused && !paused {
            next_full = state::now_ms();
        }
        was_paused = paused;

        let now = Instant::now();
        let full = state::now_ms() >= next_full;
        let due: Vec<&settings::Account> = settings
            .accounts
            .iter()
            .filter(|a| full || pending.get(&a.id).is_some_and(|t| now.duration_since(*t) >= options.quiet))
            .collect();
        if paused {
            for a in &settings.accounts {
                let e = daemon.report.account_mut(&a.id, &a.name);
                e.state = Health::Pausiert;
                e.detail = "Hintergrund pausiert".into();
            }
            pending.clear();
        } else {
            for account in due {
                pending.remove(&account.id);
                daemon.sync_account(account).await;
                if progress::cancelled() {
                    break;
                }
            }
        }
        if full {
            let started = state::now_ms();
            last_full = Some(started);
            next_full = match options.interval {
                Some(fixed) => started + i64::try_from(fixed.as_millis()).unwrap_or(i64::MAX / 2),
                None => current.next_ms(last_full, started),
            };
        }
        let until_full = Duration::from_millis(u64::try_from(next_full - state::now_ms()).unwrap_or(0));
        let full_at = Instant::now() + until_full;
        let wait_until = pending.values().map(|t| *t + options.quiet).fold(full_at, |a, b| a.min(b));
        daemon.report.next_run = Some(state::iso_from_ms(
            state::now_ms() + i64::try_from(wait_until.saturating_duration_since(Instant::now()).as_millis()).unwrap_or(0),
        ));
        daemon.publish().await;
        if options.once {
            break;
        }

        // Ereignisse aus der eigenen Arbeit verwerfen, Befehle behalten.
        let mut sync_now = false;
        while let Ok(w) = wake_rx.try_recv() {
            match w {
                Wake::Local(_) => {}
                Wake::SyncNow => sync_now = true,
                Wake::PauseToggled => {}
                Wake::Quit => quit = true,
            }
        }
        if quit {
            break;
        }
        if sync_now {
            next_full = state::now_ms();
            continue;
        }
        // Höchstens eine Minute am Stück schlafen: Dann wirken Takt und Pause aus dem Fenster
        // bald, und nach dem Ruhezustand des Rechners wird die Uhrzeit neu geprüft.
        let wait_until = wait_until.min(Instant::now() + Duration::from_secs(60));
        tokio::select! {
            _ = tokio::time::sleep_until(wait_until.into()) => {}
            w = wake_rx.recv() => match w {
                Some(Wake::Local(id)) => {
                    if current.follows_changes() {
                        pending.insert(id, Instant::now());
                    }
                }
                Some(Wake::SyncNow) => next_full = state::now_ms(),
                Some(Wake::PauseToggled) => {}
                Some(Wake::Quit) | None => quit = true,
            },
        }
    }

    daemon.report.running = false;
    daemon.report.stopped = Some(state::iso_now());
    daemon.report.next_run = None;
    daemon.publish().await;
    tracing::info!(target: logging::USER_TARGET, "Hintergrunddienst beendet");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overall_takes_the_worst() {
        let mut r = Report::default();
        assert_eq!(r.overall(), Health::KeinOrdner);
        r.accounts.push(AccountReport { id: "a".into(), state: Health::Synchron, ..Default::default() });
        assert_eq!(r.overall(), Health::Synchron);
        r.accounts.push(AccountReport { id: "b".into(), state: Health::Offline, ..Default::default() });
        assert_eq!(r.overall(), Health::Offline);
        r.accounts.push(AccountReport { id: "c".into(), state: Health::Problem, ..Default::default() });
        assert_eq!(r.overall(), Health::Problem);
        r.running = true;
        assert_eq!(r.overall(), Health::Laeuft);
        r.paused = true;
        assert_eq!(r.overall(), Health::Pausiert);
    }

    #[test]
    fn autostart_file_starts_the_daemon() {
        let text = autostart_contents(Path::new("/usr/bin/ente-locker-sync"));
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("\nExec=/usr/bin/ente-locker-sync dienst\n"));
        assert!(text.contains("\nType=Application\n"));
        let spaced = autostart_contents(Path::new("/home/a b/ente-locker-sync"));
        assert!(spaced.contains("\nExec=\"/home/a b/ente-locker-sync\" dienst\n"));
    }

    #[test]
    fn report_roundtrip() {
        let r = Report {
            pid: 7,
            accounts: vec![AccountReport { id: "x".into(), name: "anna".into(), state: Health::Wartet, ..Default::default() }],
            ..Default::default()
        };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"state\":\"wartet\""));
        assert_eq!(serde_json::from_str::<Report>(&json).unwrap(), r);
    }

    #[test]
    fn auth_and_network_errors() {
        let auth: anyhow::Error = ente_core::http::Error::Http { status: 401, path: "/x".into() }.into();
        assert!(is_auth_error(&auth.context("Liste")));
        let other: anyhow::Error = ente_core::http::Error::Http { status: 500, path: "/x".into() }.into();
        assert!(!is_auth_error(&other));
        assert!(!is_network_error(&anyhow::anyhow!("nein")));
    }
}
