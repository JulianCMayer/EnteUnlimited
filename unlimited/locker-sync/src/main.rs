//! Kommandozeile des Locker-Sync. Nutzt das Login der Ente-CLI (`--account`), bis die
//! Mehrkonto-Einstellungen aus Meilenstein 4 stehen.

use std::path::PathBuf;

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use ente_locker_sync::{
    engine::{self, State},
    vault,
};

#[derive(Parser)]
#[command(about = "Ordner-Sync für Ente Locker (Prototyp)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
struct Common {
    /// Lokaler Sync-Ordner (Root)
    #[arg(long, default_value = "~/Documents/EnteLocker")]
    root: String,
    /// Konto der Ente-CLI (Standard: das gewählte)
    #[arg(long)]
    account: Option<String>,
}

#[derive(clap::Args)]
struct Transfer {
    #[command(flatten)]
    common: Common,
    /// Nur diesen Tag (samt Unterordnern) berücksichtigen
    #[arg(long)]
    tag: Option<String>,
    /// Nur anzeigen, was passieren würde (nicht bei status)
    #[arg(long)]
    dry_run: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Zeigt pro Datei den Stand: synchron, neu, geändert, Konflikt, gelöscht
    Status(Transfer),
    /// Abgleich in beide Richtungen (löscht nichts; ersetzte lokale Fassungen werden gesichert)
    Sync(Transfer),
    /// Nur hochladen: neue und lokal geänderte Dateien
    Push(Transfer),
    /// Nur herunterladen: neue und auf dem Server geänderte Dateien
    Pull(Transfer),
}

fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let command = Cli::parse().command;
    let (Command::Status(t) | Command::Sync(t) | Command::Push(t) | Command::Pull(t)) = &command;
    let root = expand(&t.common.root);
    ensure!(root.is_dir(), "{} ist kein Ordner", root.display());
    let login = vault::open_locker(t.common.account.as_deref()).await?;
    println!("Konto {} ({}) auf {}", login.name, login.email, login.origin);
    let session = login.session();
    let mut log = |line: String| println!("{line}");

    let (upload, download) = match &command {
        Command::Status(t) => {
            let status = engine::status(session, &root, t.tag.as_deref()).await?;
            for row in &status.rows {
                println!("{}  {:<24} {}/{}", row.state.symbol(), row.state.label(), row.collection, row.title);
            }
            let count = |s: State| status.rows.iter().filter(|r| r.state == s).count();
            println!(
                "\n{} synchron, {} neu lokal, {} lokal geändert, {} neu auf Server, {} auf Server geändert, {} Konflikte, {} zu prüfen",
                count(State::Same),
                count(State::OnlyLocal),
                count(State::LocalChanged),
                count(State::OnlyServer),
                count(State::ServerChanged),
                count(State::Conflict),
                count(State::Unverified),
            );
            if status.skipped_items > 0 {
                println!("{} Notizen, Zugangsdaten u. Ä. werden nicht synchronisiert.", status.skipped_items);
            }
            for problem in &status.problems {
                println!("nicht lesbar: {problem}");
            }
            return Ok(());
        }
        Command::Sync(_) => (true, true),
        Command::Push(_) => (true, false),
        Command::Pull(_) => (false, true),
    };
    let options = engine::Options { upload, download, tag_filter: t.tag.as_deref(), dry_run: t.dry_run };
    let s = engine::run(session, &root, options, &mut log).await?;
    println!(
        "\n{} hochgeladen, {} ersetzt, {} heruntergeladen, {} lokal aktualisiert, {} Konflikte, {} Fehler",
        s.uploaded, s.replaced, s.downloaded, s.updated_locally, s.conflicts, s.failed
    );
    if t.dry_run {
        println!("Trockenlauf: nichts wurde verändert.");
    }
    ensure!(s.failed == 0, "Nicht alles wurde sauber abgeglichen");
    Ok(())
}
