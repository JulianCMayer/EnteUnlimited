//! Download aus Locker. Gegenstück zu `upload.rs`, nach dem Vorbild von
//! `web/apps/locker/src/services/download.ts` (Ente-Repo).
//!
//! Ablauf: Adresse über `GET /files/download/v3/{id}` holen, Inhalt streamen, in Blöcken
//! entschlüsseln, dabei SHA-256 rechnen, in `.<name>.partial` schreiben und erst nach
//! erfolgreicher Prüfung umbenennen. Eine bestehende Datei wird nie überschrieben.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use ente_core::{Session, crypto::stream};
use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::remote::RemoteFile;

#[derive(Deserialize)]
struct UrlResponse {
    url: String,
}

fn partial_path(dest: &Path) -> Result<PathBuf> {
    let name = dest.file_name().context("Zielpfad ohne Dateinamen")?.to_string_lossy();
    Ok(dest.with_file_name(format!(".{name}.partial")))
}

/// Ein vollständig geladener und entschlüsselter Inhalt in `.<name>.partial` neben dem Ziel.
pub struct Fetched {
    pub partial: PathBuf,
    pub sha256: String,
}

impl Fetched {
    /// Verwirft den geladenen Inhalt.
    pub fn discard(self) {
        let _ = fs::remove_file(&self.partial);
    }

    /// Legt den Inhalt unter `dest` ab; eine bestehende Datei wird nie überschrieben.
    pub fn place(self, dest: &Path) -> Result<()> {
        if dest.exists() {
            let shown = dest.display().to_string();
            self.discard();
            bail!("{shown} existiert schon; nichts überschrieben");
        }
        fs::rename(&self.partial, dest)?;
        Ok(())
    }
}

/// Lädt `file` in eine `.partial`-Datei neben `dest` (mit bis zu drei Versuchen) und setzt die
/// Änderungszeit aus den Server-Metadaten. `dest` selbst wird nicht angefasst.
pub async fn fetch(session: &Session, file: &RemoteFile, dest: &Path) -> Result<Fetched> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = partial_path(dest)?;
    // Bis zu drei Versuche: Abbrüche mitten im Strom kommen bei langsamer Leitung vor.
    let mut attempt = 0;
    let sha256 = loop {
        attempt += 1;
        let _ = fs::remove_file(&partial);
        match fetch_into(session, file, &partial).await {
            Ok(sha256) => break sha256,
            Err(error) if attempt < 3 => {
                eprintln!("Download-Versuch {attempt} fehlgeschlagen, neuer Versuch: {error:#}");
            }
            Err(error) => {
                let _ = fs::remove_file(&partial);
                return Err(error.context(format!("nach {attempt} Versuchen")));
            }
        }
    };
    if let Some(ms) = file.modification_ms.filter(|ms| *ms > 0) {
        let time = UNIX_EPOCH + Duration::from_millis(ms as u64);
        let _ = File::options().write(true).open(&partial).and_then(|f| f.set_modified(time));
    }
    Ok(Fetched { partial, sha256 })
}

/// Lädt `file` nach `dest` und gibt den SHA-256 (hex) des Inhalts zurück.
/// Ist `expected_sha256` gesetzt und passt nicht, bleibt `dest` unangetastet.
pub async fn download(
    session: &Session,
    file: &RemoteFile,
    dest: &Path,
    expected_sha256: Option<&str>,
) -> Result<String> {
    ensure!(!dest.exists(), "{} existiert schon; nichts überschrieben", dest.display());
    let fetched = fetch(session, file, dest).await?;
    if let Some(expected) = expected_sha256
        && !expected.eq_ignore_ascii_case(&fetched.sha256)
    {
        let got = fetched.sha256.clone();
        fetched.discard();
        bail!("Prüfsumme passt nicht (Server {expected}, geladen {got}); nichts abgelegt");
    }
    let sha256 = fetched.sha256.clone();
    fetched.place(dest)?;
    Ok(sha256)
}

async fn fetch_into(session: &Session, file: &RemoteFile, partial: &Path) -> Result<String> {
    let url: UrlResponse = session
        .api
        .get(&format!("/files/download/v3/{}", file.id))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("Download-Adresse nicht erhalten")?;
    let response = crate::transfer::client()
        .get(&url.url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| anyhow::anyhow!("Download vom Speicher fehlgeschlagen: {}", e.without_url()))?;

    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial)
        .with_context(|| format!("{} nicht anlegbar", partial.display()))?;
    let mut decryptor = stream::Decryptor::new(&file.header, &file.key);
    let mut hasher = Sha256::new();
    let mut buffer: Vec<u8> = Vec::new();
    let mut seen_final = false;

    let mut write_chunk = |chunk: &[u8], decryptor: &mut stream::Decryptor| -> Result<bool> {
        let (plain, is_final) = decryptor.pull(chunk).context("Entschlüsseln fehlgeschlagen")?;
        hasher.update(&plain);
        out.write_all(&plain)?;
        Ok(is_final)
    };

    let mut body = response.bytes_stream();
    while let Some(bytes) = body.next().await {
        let bytes = bytes.map_err(|e| anyhow::anyhow!("Download abgebrochen: {}", e.without_url()))?;
        buffer.extend_from_slice(&bytes);
        while buffer.len() > stream::DECRYPTION_CHUNK_SIZE {
            ensure!(!seen_final, "Daten nach dem Ende des verschlüsselten Stroms");
            let rest = buffer.split_off(stream::DECRYPTION_CHUNK_SIZE);
            seen_final = write_chunk(&buffer, &mut decryptor)?;
            buffer = rest;
        }
    }
    if !buffer.is_empty() {
        ensure!(!seen_final, "Daten nach dem Ende des verschlüsselten Stroms");
        seen_final = write_chunk(&buffer, &mut decryptor)?;
    }
    ensure!(seen_final, "Download unvollständig (Ende des Stroms fehlt)");
    decryptor.finish().context("Download unvollständig")?;
    out.sync_all()?;
    Ok(hex::encode(hasher.finalize()))
}
