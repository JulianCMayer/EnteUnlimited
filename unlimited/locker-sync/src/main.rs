//! Kommandozeile des Locker-Sync. Konten, Roots und Tag-Auswahl kommen aus `settings.json`
//! (eingerichtet im Fenster); `--ente-cli` nutzt stattdessen das Login der Ente-CLI
//! (Test- und Entwicklerschalter, wie `--root`).
//!
//! Exit-Codes (LOG-PLAN.md, K4): 0 alles gut, 1 einzelne Dateien mit Fehler, 2 Einstellungen,
//! Konto oder Anmeldung, 3 angehalten, 4 Bestätigung nötig (`--ja`), 5 Konflikte bei
//! `--konflikt-ist-fehler`.

use std::io::{IsTerminal, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use ente_core::Session;
use ente_locker_sync::{
    account,
    daemon,
    engine::{self, Preview, State},
    logging, progress,
    settings::{self, Settings, TagMode, TagSelection},
    state, vault,
};

#[derive(Parser)]
#[command(
    about = "Ordner-Sync für Ente Locker",
    version = concat!(env!("CARGO_PKG_VERSION"), " (Commit ", env!("LOCKER_SYNC_COMMIT"), ")"),
    long_version = concat!(
        env!("CARGO_PKG_VERSION"), " (Commit ", env!("LOCKER_SYNC_COMMIT"),
        ", geändert: ", env!("LOCKER_SYNC_DIRTY"), ")"
    )
)]
struct Cli {
    /// Ausführlich protokollieren (nur für diesen Lauf)
    #[arg(long, global = true)]
    ausfuehrlich: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args, Clone)]
struct Common {
    /// Konto aus den Einstellungen (Anzeigename, E-Mail oder ID); Standard: das einzige
    #[arg(long)]
    account: Option<String>,
    /// Alle Konten mit Ordner nacheinander (pausierte werden übersprungen)
    #[arg(long, conflicts_with_all = ["account", "root", "ente_cli"])]
    alle: bool,
    /// Lokalen Ordner (Root) überschreiben, z. B. für Testordner
    #[arg(long)]
    root: Option<String>,
    /// Login der Ente-CLI nutzen statt der eigenen Konten (optional mit CLI-Kontoname)
    #[arg(long, num_args = 0..=1, default_missing_value = "")]
    ente_cli: Option<String>,
}

#[derive(clap::Args)]
struct Transfer {
    #[command(flatten)]
    common: Common,
    /// Nur diesen Tag (samt Unterordnern) berücksichtigen
    #[arg(long)]
    tag: Option<String>,
    /// Herunterladen erlauben, auch wenn es für den Root aus ist (nur sync)
    #[arg(long)]
    download: bool,
    /// Nur anzeigen, was passieren würde (nicht bei status)
    #[arg(long)]
    dry_run: bool,
    /// Ohne Nachfrage: großes Herunterladen und ersten Abgleich bestätigen
    #[arg(long)]
    ja: bool,
    /// Keine Fortschrittsanzeige, nur Fehler und Zusammenfassung
    #[arg(long)]
    leise: bool,
    /// Neue Konflikt-Kopien als Fehler werten (Exit-Code 5)
    #[arg(long)]
    konflikt_ist_fehler: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum OnOff {
    An,
    Aus,
}

#[derive(Clone, Copy, ValueEnum)]
enum Hintergrund {
    An,
    Aus,
    Status,
}

#[derive(Subcommand)]
enum Command {
    /// Listet die eingerichteten Konten mit Ordner und Tag-Auswahl (ohne Geheimnisse)
    #[command(alias = "konten")]
    Accounts,
    /// Zeigt pro Datei den Stand: synchron, neu, geändert, Konflikt, gelöscht
    Status(Transfer),
    /// Abgleich in beide Richtungen (herunterladen nur, wenn für den Root an oder --download)
    Sync(Transfer),
    /// Nur hochladen: neue und lokal geänderte Dateien
    Push(Transfer),
    /// Nur herunterladen: neue und auf dem Server geänderte Dateien
    Pull(Transfer),
    /// Herunterladen für einen Ordner ein- oder ausschalten (beim Einschalten mit Vorschau)
    Herunterladen {
        an_aus: OnOff,
        #[command(flatten)]
        common: Common,
        /// Ohne Nachfrage einschalten
        #[arg(long)]
        ja: bool,
    },
    /// Hintergrunddienst: gleicht alle Ordner von selbst ab und zeigt ein Symbol in der Leiste
    /// (wird normalerweise über Autostart gestartet, siehe Schalter im Fenster)
    Dienst {
        /// Ohne Symbol in der Leiste
        #[arg(long)]
        ohne_symbol: bool,
        /// Minuten zwischen zwei ganzen Abgleichen (ohne Angabe: Takt aus dem Fenster)
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..=1440))]
        intervall: Option<u64>,
        /// Sekunden Ruhe nach einer lokalen Änderung, bevor abgeglichen wird
        #[arg(long, default_value_t = 20)]
        ruhe: u64,
        /// Nur einen Durchgang, dann beenden
        #[arg(long)]
        einmal: bool,
    },
    /// Hintergrund-Abgleich ein- oder ausschalten (Autostart bei der Anmeldung) oder Stand zeigen
    Hintergrund {
        #[arg(value_enum)]
        was: Hintergrund,
    },
    /// Fehlerbericht als ZIP speichern (Log, Systeminfo, Einstellungen ohne Geheimnisse)
    Bericht {
        /// Datei- und Ordnernamen durch Kürzel ersetzen
        #[arg(long)]
        namen_verbergen: bool,
        /// Zusammenfassung der Zustandsdateien beilegen
        #[arg(long)]
        mit_zustand: bool,
        /// Ziel-Ordner (Standard: Schreibtisch bzw. persönlicher Ordner)
        #[arg(long)]
        ziel: Option<PathBuf>,
        /// Hinweis, was passiert ist (kommt in LIESMICH.txt)
        #[arg(long)]
        notiz: Option<String>,
    },
}

/// Fehlerarten für den Exit-Code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Ok = 0,
    FileErrors = 1,
    Setup = 2,
    Cancelled = 3,
    NeedsConfirmation = 4,
    Conflicts = 5,
}

fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

/// Konto, Root, Tag-Auswahl und ob der Root herunterladen darf.
struct Target {
    name: String,
    session: Session,
    root: PathBuf,
    selection: TagSelection,
    download: bool,
}

async fn settings() -> Result<Settings> {
    let (settings, notes) = tokio::task::spawn_blocking(settings::load_or_migrate).await??;
    for note in notes {
        println!("{note}");
    }
    Ok(settings)
}

/// Ziel über die Ente-CLI (Test-/Entwicklerschalter).
async fn target_ente_cli(common: &Common, name: &str) -> Result<Target> {
    let login = vault::open_locker((!name.is_empty()).then_some(name)).await?;
    println!("Konto {} ({}) auf {} (Ente-CLI)", login.name, login.email, login.origin);
    tracing::info!("Konto {} ({}) auf {} über die Ente-CLI", login.name, logging::mask_email(&login.email), login.origin);
    let origin = login.origin.clone();
    let display = login.name.clone();
    let session = login.into_session();
    // Tag-Auswahl übernehmen, wenn dasselbe Konto eingerichtet ist (nur lesen, kein Umzug).
    let known = Settings::load_v2()?.and_then(|s| {
        s.accounts
            .into_iter()
            .find(|a| a.user_id == session.user_id && a.server.trim_end_matches('/') == origin.trim_end_matches('/'))
    });
    let root = match (&common.root, known.as_ref().and_then(|a| a.root.as_ref())) {
        (Some(root), _) => expand(root),
        (None, Some(root)) => PathBuf::from(&root.path),
        (None, None) => bail!("--root angeben (kein eingerichteter Ordner für dieses Konto)"),
    };
    Ok(Target {
        name: display,
        session,
        root,
        download: known.as_ref().and_then(|a| a.root.as_ref()).is_some_and(|r| r.download),
        selection: known.map(|a| a.tags).unwrap_or_default(),
    })
}

async fn target_for(account: &settings::Account, root_override: Option<&str>) -> Result<Target> {
    let id = account.id.clone();
    let stored = tokio::task::spawn_blocking(move || account::load(&id))
        .await??
        .with_context(|| format!("Konto {} ist nicht angemeldet (im Fenster anmelden)", account.name))?;
    let session = account::open_session(&stored).await?;
    println!("Konto {} ({}) auf {}", account.name, account.email, account.server);
    tracing::info!("Konto {} ({}) auf {}", account.name, logging::mask_email(&account.email), account.server);
    let (root, download) = match (root_override, &account.root) {
        (Some(root), _) => (expand(root), account.root.as_ref().is_some_and(|r| r.download)),
        (None, Some(root)) => {
            ensure!(!root.paused, "Der Abgleich für {} ist pausiert", account.name);
            (PathBuf::from(&root.path), root.download)
        }
        (None, None) => bail!("Für {} ist kein Ordner gewählt; --root angeben", account.name),
    };
    Ok(Target {
        name: account.name.clone(),
        session,
        root,
        selection: account.tags.clone(),
        download,
    })
}

async fn target(common: &Common) -> Result<Target> {
    if let Some(name) = &common.ente_cli {
        return target_ente_cli(common, name).await;
    }
    let settings = settings().await?;
    let account = settings.select(common.account.as_deref())?.clone();
    target_for(&account, common.root.as_deref()).await
}

fn show_selection(tags: &TagSelection) -> String {
    let list: Vec<&str> = tags.list.iter().map(String::as_str).collect();
    match (tags.mode, list.is_empty()) {
        (TagMode::AllExcept, true) => "alle Tags".into(),
        (TagMode::AllExcept, false) => format!("alle außer {}", list.join(", ")),
        (TagMode::OnlyThese, true) => "keine Tags".into(),
        (TagMode::OnlyThese, false) => format!("nur {}", list.join(", ")),
    }
}

/// Fragt am Terminal mit Ja/Nein; ohne Terminal `None`.
fn ask(question: &str) -> Option<bool> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    print!("{question} [j/N] ");
    std::io::stdout().flush().ok()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).ok()?;
    let yes = matches!(answer.trim().to_lowercase().as_str(), "j" | "ja" | "y" | "yes");
    tracing::info!(target: logging::USER_TARGET, "Frage {question:?}: {}", if yes { "ja" } else { "nein" });
    Some(yes)
}

fn print_preview(p: &Preview) {
    println!("  Herunterladen: {}", p.download_text());
    if p.download_files() > 0 {
        println!(
            "    neu {}, geändert {}, zum Vergleich {}, Konflikte {}",
            p.download_new.0, p.download_changed.0, p.compare.0, p.conflicts.0
        );
        for (name, bytes) in &p.largest {
            println!("    größte: {name} ({})", logging::human_bytes(*bytes));
        }
    }
    println!("  Hochladen: {}", p.upload_text());
    if p.excluded > 0 {
        println!("  {} Dateien in abgewählten Tags werden nicht angefasst.", p.excluded);
    }
    if let Some(free) = p.free_bytes {
        println!("  Freier Platz: {}", logging::human_bytes(free));
    }
    if p.too_big() {
        println!("  ACHTUNG: Das ist mehr als 90 % des freien Platzes.");
    }
}

/// Fortschritt am Terminal: eine Zeile, die sich überschreibt; ohne Terminal alle 30 s eine Zeile.
fn progress_sink() -> progress::Sink {
    let tty = std::io::stderr().is_terminal();
    let last = std::sync::Mutex::new((Instant::now() - Duration::from_secs(60), String::new()));
    Arc::new(move |p| {
        let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
        let line = match &p {
            progress::Progress::Phase { phase, done, total } if *total > 0 => format!("{}: {done} von {total}", phase.label()),
            progress::Progress::Phase { phase, .. } => phase.label().to_owned(),
            progress::Progress::File { index, count, collection, title, direction, .. } => format!(
                "{index}/{count} {} {collection}/{title}",
                if *direction == progress::Direction::Up { "↑" } else { "↓" }
            ),
            progress::Progress::Overall { files_done, files_total, bytes_done, bytes_total, eta } => format!(
                "{files_done} von {files_total} Dateien, {} von {}{}",
                logging::human_bytes(*bytes_done),
                logging::human_bytes(*bytes_total),
                eta.map(|d| format!(", noch etwa {}", logging::human_duration(d))).unwrap_or_default()
            ),
            _ => return,
        };
        if tty {
            let shown: String = line.chars().take(100).collect();
            eprint!("\r\x1b[2K{shown}");
            last.1 = shown;
        } else if last.0.elapsed() >= Duration::from_secs(30) {
            eprintln!("{line}");
            last.0 = Instant::now();
        }
    })
}

/// Zeilen des Abgleichs: ohne `leise` alle, sonst nur Fehler und Konflikte.
fn printer(leise: bool) -> impl FnMut(String) {
    let tty = std::io::stderr().is_terminal();
    move |line: String| {
        if leise && !(line.starts_with("FEHLER") || line.contains("KONFLIKT") || line.starts_with("Angehalten")) {
            return;
        }
        if tty {
            eprint!("\r\x1b[2K");
        }
        println!("{line}");
    }
}

/// Strg+C: einmal = anhalten (nach dem laufenden Datenstück), zweimal = sofort beenden.
fn watch_ctrl_c(runtime: &tokio::runtime::Runtime) {
    static PRESSED: AtomicUsize = AtomicUsize::new(0);
    runtime.spawn(async {
        loop {
            if tokio::signal::ctrl_c().await.is_err() {
                return;
            }
            if PRESSED.fetch_add(1, Ordering::SeqCst) == 0 {
                eprintln!("\nWird angehalten … (nochmal Strg+C beendet sofort)");
                logging::set_end_reason("Strg+C");
                progress::request_cancel();
            } else {
                tracing::warn!("zweimal Strg+C: sofort beendet");
                eprintln!("\nSofort beendet.");
                std::process::exit(130);
            }
        }
    });
}

fn status_cmd(status: &engine::Status) {
    for row in &status.rows {
        let detail = if row.detail.is_empty() { String::new() } else { format!("  ({})", row.detail) };
        println!("{}  {:<24} {}/{}{detail}", row.state.symbol(), row.state.label(), row.collection, row.title);
    }
    let count = |s: State| status.rows.iter().filter(|r| r.state == s).count();
    println!(
        "\n{} synchron, {} neu lokal, {} lokal geändert, {} neu auf Server, {} auf Server geändert, {} Konflikte, {} Konflikt-Kopien, {} zu prüfen, {} Fehler, {} nicht ausgewählt",
        count(State::Same),
        count(State::OnlyLocal),
        count(State::LocalChanged),
        count(State::OnlyServer),
        count(State::ServerChanged),
        count(State::Conflict),
        count(State::ConflictCopy),
        count(State::Unverified),
        count(State::Error),
        count(State::Excluded),
    );
    if status.skipped_items > 0 {
        println!("{} Notizen, Zugangsdaten u. Ä. werden nicht synchronisiert.", status.skipped_items);
    }
    for problem in &status.problems {
        println!("nicht lesbar: {problem}");
    }
}

/// Ein Ordner: status, sync, push oder pull.
async fn transfer(command: &Command, t: &Transfer, target: &Target) -> Result<Outcome> {
    let root = &target.root;
    ensure!(root.is_dir(), "{} ist kein Ordner", root.display());
    println!("Ordner {}  Tags: {}", root.display(), show_selection(&target.selection));
    let session = &target.session;
    let selection = Some(&target.selection);

    let (upload, download) = match command {
        Command::Status(t) => {
            let status = if t.tag.is_none() {
                let (status, file, _) =
                    engine::status_saved(session, root, selection, &Default::default(), target.download).await?;
                println!("Stand gespeichert: {}", file.display());
                status
            } else {
                let mut status = engine::status(session, root, t.tag.as_deref(), selection).await?;
                engine::explain(&mut status.rows, target.download);
                status
            };
            status_cmd(&status);
            return Ok(Outcome::Ok);
        }
        Command::Sync(t) => {
            let download = target.download || t.download;
            if !download {
                println!("Herunterladen ist für diesen Ordner aus (nur hochladen; --download erlaubt es einmalig).");
            }
            (true, download)
        }
        Command::Push(_) => (true, false),
        Command::Pull(_) => (false, true),
        _ => unreachable!(),
    };

    // Erster Abgleich: erst die Vorschau bestätigen (Entscheidung 9).
    let mut confirmed = t.ja;
    if !confirmed && !t.dry_run && !state::SyncState::exists(root, session.user_id) {
        let preview = engine::preview(session, root, t.tag.as_deref(), selection).await?;
        let acts = (upload && preview.upload_files() > 0) || (download && preview.download_files() > 0);
        if acts {
            println!("Erster Abgleich dieses Ordners:");
            print_preview(&preview);
            match ask("So abgleichen?") {
                Some(true) => confirmed = true,
                Some(false) => {
                    println!("Nichts verändert.");
                    return Ok(Outcome::NeedsConfirmation);
                }
                None => {
                    println!("Erster Abgleich braucht eine Bestätigung: mit --ja erneut aufrufen.");
                    return Ok(Outcome::NeedsConfirmation);
                }
            }
        }
    }

    let mut outcome = Outcome::Ok;
    let mut limit = (!confirmed).then_some(engine::DOWNLOAD_LIMIT);
    loop {
        let options = engine::Options {
            upload,
            download,
            tag_filter: t.tag.as_deref(),
            selection,
            dry_run: t.dry_run,
            download_limit: limit,
        };
        if !t.leise {
            progress::set_sink(Some(progress_sink()));
        }
        let mut log = printer(t.leise);
        let result = engine::run(session, root, options, &mut log).await;
        progress::set_sink(None);
        if std::io::stderr().is_terminal() && !t.leise {
            eprint!("\r\x1b[2K");
        }
        let s = result?;
        println!(
            "\n{}: {} hochgeladen, {} ersetzt, {} heruntergeladen, {} lokal aktualisiert, {} Konflikte, {} Fehler, {} nicht ausgewählt",
            target.name, s.uploaded, s.replaced, s.downloaded, s.updated_locally, s.conflicts, s.failed, s.excluded
        );
        for copy in &s.conflict_copies {
            println!("Konflikt-Kopie angelegt: {copy}");
        }
        if t.dry_run {
            println!("Trockenlauf: nichts wurde verändert.");
        } else if t.tag.is_none() {
            let (_, file, _) = engine::status_saved(session, root, selection, &s.failures, download).await?;
            println!("Stand gespeichert: {}", file.display());
        }
        if s.failed > 0 {
            outcome = outcome.max(Outcome::FileErrors);
        }
        if t.konflikt_ist_fehler && !s.conflict_copies.is_empty() {
            outcome = outcome.max(Outcome::Conflicts);
        }
        if s.cancelled {
            println!("Angehalten.");
            return Ok(outcome.max(Outcome::Cancelled));
        }
        let Some(held) = s.held_back else { break };
        println!("Herunterladen zurückgehalten, weil es viel ist:");
        print_preview(&held);
        match ask("Trotzdem herunterladen?") {
            Some(true) => limit = None,
            Some(false) => return Ok(outcome.max(Outcome::NeedsConfirmation)),
            None => {
                println!("Mit --ja erneut aufrufen, um alles herunterzuladen.");
                return Ok(outcome.max(Outcome::NeedsConfirmation));
            }
        }
    }
    Ok(outcome)
}

fn accounts_cmd(settings: &Settings) {
    if settings.accounts.is_empty() {
        println!("Noch kein Konto eingerichtet.");
    }
    for a in &settings.accounts {
        println!("{}  <{}> auf {}  (ID {}, Benutzer {})", a.name, a.email, a.server, a.id, a.user_id);
        match &a.root {
            Some(r) => println!(
                "    Ordner: {}  Herunterladen: {}{}",
                r.path,
                if r.download { "an" } else { "aus" },
                if r.paused { "  PAUSIERT" } else { "" }
            ),
            None => println!("    Ordner: noch keiner gewählt"),
        }
        println!("    Tags: {}", show_selection(&a.tags));
    }
}

async fn download_switch(on: OnOff, common: &Common, ja: bool) -> Result<Outcome> {
    ensure!(common.ente_cli.is_none(), "herunterladen gilt nur für eingerichtete Konten (ohne --ente-cli)");
    ensure!(common.root.is_none(), "herunterladen schaltet den eingerichteten Ordner um (ohne --root)");
    let mut settings = settings().await?;
    let id = settings.select(common.account.as_deref())?.id.clone();
    if let OnOff::An = on {
        let account = settings.select(Some(&id))?.clone();
        let target = target_for(&account, None).await?;
        let preview = engine::preview(&target.session, &target.root, None, Some(&target.selection)).await?;
        println!("Wenn Herunterladen an ist, kommt beim nächsten Abgleich:");
        print_preview(&preview);
        if preview.download_files() > 0 && !ja {
            match ask("Herunterladen einschalten?") {
                Some(true) => {}
                Some(false) => return Ok(Outcome::NeedsConfirmation),
                None => {
                    println!("Mit --ja erneut aufrufen.");
                    return Ok(Outcome::NeedsConfirmation);
                }
            }
        }
    }
    let account = settings.account_mut(&id)?;
    let root = account.root.as_mut().context("Für dieses Konto ist noch kein Ordner gewählt.")?;
    root.download = matches!(on, OnOff::An);
    let name = account.name.clone();
    settings.save()?;
    let text = format!("Herunterladen für {name}: {}", if matches!(on, OnOff::An) { "an" } else { "aus" });
    tracing::info!(target: logging::USER_TARGET, "{text}");
    println!("{text}");
    Ok(Outcome::Ok)
}

fn background_cmd(was: Hintergrund) -> Result<Outcome> {
    match was {
        Hintergrund::An => {
            let path = daemon::enable_autostart(&daemon::sibling_exe("ente-locker-sync"))?;
            println!("Eingeschaltet: startet ab jetzt bei jeder Anmeldung ({}).", path.display());
            if daemon::running_pid().is_none() {
                daemon::start()?;
                println!("Hintergrunddienst gestartet.");
            }
        }
        Hintergrund::Aus => {
            daemon::disable_autostart()?;
            println!("Ausgeschaltet: startet nicht mehr bei der Anmeldung.");
            if daemon::stop()? {
                println!("Laufender Hintergrunddienst wird beendet.");
            }
        }
        Hintergrund::Status => {
            println!("Autostart: {}", if daemon::autostart_enabled() { "an" } else { "aus" });
            println!("Pausiert: {}", if daemon::is_paused() { "ja" } else { "nein" });
            match (daemon::running_pid(), daemon::read_report()) {
                (Some(pid), Some(r)) => {
                    println!("Läuft (PID {pid}), Stand {}: {}", r.updated, r.overall().label());
                    for a in &r.accounts {
                        let detail = if a.detail.is_empty() { String::new() } else { format!(" ({})", a.detail) };
                        println!("  {}: {}{detail}, letzter Lauf {}", a.name, a.state.label(), a.last_run.as_deref().unwrap_or("–"));
                    }
                    if let Some(next) = &r.next_run {
                        println!("  nächster Lauf {next}");
                    }
                }
                _ => println!("Läuft nicht."),
            }
        }
    }
    Ok(Outcome::Ok)
}

async fn run(cli: Cli) -> Result<Outcome, (Outcome, anyhow::Error)> {
    let setup = |e: anyhow::Error| (Outcome::Setup, e);
    match &cli.command {
        Command::Accounts => {
            accounts_cmd(&settings().await.map_err(setup)?);
            Ok(Outcome::Ok)
        }
        Command::Herunterladen { an_aus, common, ja } => download_switch(*an_aus, common, *ja).await.map_err(setup),
        Command::Dienst { ohne_symbol, intervall, ruhe, einmal } => {
            let options = daemon::Options {
                tray: !ohne_symbol,
                interval: intervall.map(|m| std::time::Duration::from_secs(m * 60)),
                quiet: std::time::Duration::from_secs(*ruhe),
                once: *einmal,
            };
            daemon::run(options).await.map_err(setup)?;
            Ok(Outcome::Ok)
        }
        Command::Hintergrund { was } => background_cmd(*was).map_err(setup),
        Command::Bericht { namen_verbergen, mit_zustand, ziel, notiz } => {
            let options = ente_locker_sync::report::Options {
                hide_names: *namen_verbergen,
                with_state: *mit_zustand,
                note: notiz.clone().unwrap_or_default(),
                target_dir: ziel.clone(),
            };
            let report = tokio::task::spawn_blocking(move || ente_locker_sync::report::create(&options))
                .await
                .map_err(|e| (Outcome::FileErrors, e.into()))?
                .map_err(|e| (Outcome::FileErrors, e))?;
            println!("Fehlerbericht gespeichert: {}", report.path.display());
            for line in &report.check {
                println!("  {line}");
            }
            Ok(Outcome::Ok)
        }
        Command::Status(t) | Command::Sync(t) | Command::Push(t) | Command::Pull(t) => {
            if !t.common.alle {
                let target = target(&t.common).await.map_err(setup)?;
                return transfer(&cli.command, t, &target).await.map_err(|e| (classify(&e), e));
            }
            let settings = settings().await.map_err(setup)?;
            let mut outcome = Outcome::Ok;
            let mut any = false;
            for account in settings.accounts.iter().filter(|a| a.root.is_some()) {
                if account.root.as_ref().is_some_and(|r| r.paused) {
                    println!("{}: pausiert, übersprungen.", account.name);
                    continue;
                }
                any = true;
                println!("\n=== {} ===", account.name);
                let result = match target_for(account, None).await {
                    Ok(target) => transfer(&cli.command, t, &target).await.map_err(|e| (classify(&e), e)),
                    Err(e) => Err((Outcome::Setup, e)),
                };
                match result {
                    Ok(o) => outcome = outcome.max(o),
                    Err((o, e)) => {
                        let id = logging::report(&format!("{} fehlgeschlagen", account.name), &e);
                        println!("FEHLER bei {}: {e:#} (Fehler {id})", account.name);
                        outcome = outcome.max(o);
                    }
                }
                if progress::cancelled() {
                    println!("Angehalten; die übrigen Konten werden nicht abgeglichen.");
                    return Ok(outcome.max(Outcome::Cancelled));
                }
            }
            if !any {
                return Err((Outcome::Setup, anyhow::anyhow!("Kein Konto mit (nicht pausiertem) Ordner eingerichtet")));
            }
            Ok(outcome)
        }
    }
}

/// Exit-Code für einen Fehler, der einen ganzen Lauf abbricht.
fn classify(error: &anyhow::Error) -> Outcome {
    if progress::is_cancel(error) {
        return Outcome::Cancelled;
    }
    let auth = error.chain().any(|c| {
        matches!(
            c.downcast_ref::<ente_core::http::Error>(),
            Some(ente_core::http::Error::Http { status: 401 | 403, .. } | ente_core::http::Error::Api { status: 401 | 403, .. })
        )
    });
    if auth { Outcome::Setup } else { Outcome::FileErrors }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let guard = logging::init(if matches!(cli.command, Command::Dienst { .. }) { "dienst" } else { "cli" });
    if cli.ausfuehrlich {
        logging::set_verbose(true);
    }
    tracing::info!(target: logging::USER_TARGET, "Aufruf: {}", redacted_args());
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(error) => {
            let id = logging::report("Laufzeit nicht startbar", &error.into());
            eprintln!("FEHLER: Laufzeit nicht startbar (Fehler {id})");
            return ExitCode::from(Outcome::Setup as u8);
        }
    };
    watch_ctrl_c(&runtime);
    let outcome = match runtime.block_on(run(cli)) {
        Ok(o) => o,
        Err((o, error)) => {
            let id = logging::report("Befehl fehlgeschlagen", &error);
            eprintln!("FEHLER: {error:#} (Fehler {id})");
            eprintln!("Einzelheiten im Protokoll: {}", logging::tilde(logging::log_dir()));
            o
        }
    };
    match outcome {
        Outcome::Ok => logging::set_end_reason("fertig"),
        Outcome::Cancelled => logging::set_end_reason("angehalten"),
        o => logging::set_end_reason(format!("fertig mit Exit-Code {}", o as u8)),
    }
    drop(runtime);
    drop(guard);
    ExitCode::from(outcome as u8)
}

/// Aufrufzeile fürs Log; der Wert nach `--notiz` bleibt draußen (freier Text).
fn redacted_args() -> String {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in std::env::args().skip(1) {
        if skip {
            out.push("[notiz]".to_owned());
            skip = false;
            continue;
        }
        skip = arg == "--notiz";
        if arg.starts_with("--notiz=") {
            out.push("--notiz=[notiz]".to_owned());
        } else {
            out.push(logging::tilde(&arg));
        }
    }
    out.join(" ")
}
