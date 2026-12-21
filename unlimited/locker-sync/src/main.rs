mod local;
mod remote;
mod upload;
mod vault;

use std::{collections::BTreeSet, path::PathBuf};

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Ordner-Sync für Ente Locker (Prototyp)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Zeigt pro Datei, ob sie nur lokal, nur auf dem Server oder auf beiden liegt
    Status {
        /// Lokaler Sync-Ordner
        #[arg(long, default_value = "~/Documents/EnteLocker")]
        root: String,
        /// Konto der Ente-CLI (Standard: das gewählte)
        #[arg(long)]
        account: Option<String>,
        /// Nur den lokalen Ordner auflisten, ohne Server
        #[arg(long)]
        offline: bool,
    },
    /// Lädt Dateien hoch, die nur lokal liegen (löscht und überschreibt nichts)
    Push {
        #[arg(long, default_value = "~/Documents/EnteLocker")]
        root: String,
        #[arg(long)]
        account: Option<String>,
        /// Nur anzeigen, was hochgeladen würde
        #[arg(long)]
        dry_run: bool,
    },
}

fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Status { root, account, offline } => status(expand(&root), account, offline).await,
        Command::Push { root, account, dry_run } => push(expand(&root), account, dry_run).await,
    }
}

async fn status(root: PathBuf, account: Option<String>, offline: bool) -> Result<()> {
    ensure!(root.is_dir(), "{} ist kein Ordner", root.display());
    let local = local::scan(&root)?;

    let remote = if offline {
        None
    } else {
        match vault::open_locker(account.as_deref()).await {
            Ok(login) => {
                println!("Konto {} ({}) auf {}", login.name, login.email, login.origin);
                Some(remote::list(login.session()).await?.files)
            }
            Err(error) => {
                eprintln!("Server nicht verfügbar: {error:#}\n");
                None
            }
        }
    };

    let keys: BTreeSet<_> = local
        .keys()
        .chain(remote.iter().flat_map(|r| r.keys()))
        .cloned()
        .collect();
    let (mut up, mut down, mut both) = (0, 0, 0);
    for key in &keys {
        let in_local = local.contains_key(key);
        let marker = match (&remote, in_local) {
            (None, _) => "?  nur lokal bekannt",
            (Some(r), true) if r.contains_key(key) => {
                both += 1;
                "=  lokal und Server"
            }
            (Some(_), true) => {
                up += 1;
                "↑  nur lokal"
            }
            (Some(_), false) => {
                down += 1;
                "↓  nur Server"
            }
        };
        println!("{marker:<22} {}/{}", key.collection, key.title);
    }
    if remote.is_some() {
        println!("\n{both} gleich, {up} hochzuladen, {down} nur auf dem Server");
    }
    Ok(())
}

async fn push(root: PathBuf, account: Option<String>, dry_run: bool) -> Result<()> {
    ensure!(root.is_dir(), "{} ist kein Ordner", root.display());
    let local = local::scan(&root)?;
    let login = vault::open_locker(account.as_deref()).await?;
    let session = login.session();
    println!("Konto {} ({}) auf {}", login.name, login.email, login.origin);

    let mut remote = remote::list(session).await?;
    let todo: Vec<_> = local.iter().filter(|(k, _)| !remote.files.contains_key(*k)).collect();
    if todo.is_empty() {
        println!("Nichts hochzuladen: alles liegt schon auf dem Server.");
        return Ok(());
    }
    for (key, file) in &todo {
        println!("↑ {}/{} ({} Bytes)", key.collection, key.title, file.size);
    }
    if dry_run {
        println!("\nTrockenlauf: nichts wurde hochgeladen.");
        return Ok(());
    }

    let mut failed = 0;
    let mut uploaded = Vec::new();
    for (key, file) in todo {
        let result = async {
            if !remote.collections.contains_key(&key.collection) {
                let kind = if key.collection == local::DEFAULT_COLLECTION { "uncategorized" } else { "folder" };
                let created = upload::create_collection(session, &key.collection, kind).await?;
                println!("  Sammlung {:?} angelegt", key.collection);
                remote.collections.insert(key.collection.clone(), created);
            }
            let (id, collection_key) = &remote.collections[&key.collection];
            upload::upload_file(session, &file.path, &key.title, *id, collection_key).await
        }
        .await;
        match result {
            Ok(id) => {
                println!("  hochgeladen: {}/{} (Datei {id})", key.collection, key.title);
                uploaded.push(key.clone());
            }
            Err(error) => {
                failed += 1;
                eprintln!("  FEHLER bei {}/{}: {error:#}", key.collection, key.title);
            }
        }
    }

    // Kontrolle: Titel müssen jetzt auf dem Server lesbar sein.
    let after = remote::list(session).await?;
    let missing = uploaded.iter().filter(|k| !after.files.contains_key(*k)).count();
    println!("\n{} hochgeladen, {failed} fehlgeschlagen, {missing} nach Kontrolle nicht auffindbar", uploaded.len());
    ensure!(failed == 0 && missing == 0, "Nicht alles wurde sauber hochgeladen");
    Ok(())
}
