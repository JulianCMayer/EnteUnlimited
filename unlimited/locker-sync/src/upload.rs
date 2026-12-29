//! Upload nach Locker. Folgt Schritt für Schritt `web/apps/locker/src/services/uploads.ts`
//! (Ente-Repo), damit die Dateien in jedem Locker-Client lesbar sind.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, bail, ensure};
use ente_collections::lock_collection_key;
use ente_core::{
    Session, b64,
    crypto::{Key, blob, secretbox, stream},
};
use md5::{Digest as _, Md5};
use sha2::Sha256;

use crate::net::Logged;
use crate::remote::{HASH_FIELD, RemoteFile};
use serde::Deserialize;
use serde_json::{Value, json};

const CHUNK: usize = stream::ENCRYPTION_CHUNK_SIZE; // 4 MiB
const CHUNKS_PER_PART: usize = 5;
/// Ein 1x1-Pixel-JPEG: der Server verlangt zu jeder Datei ein Vorschaubild.
const THUMBNAIL_B64: &str = include_str!("thumb.b64");
/// Dateityp "andere" in Locker.
const FILE_TYPE_OTHER: i64 = 3;

fn md5_b64(data: &[u8]) -> String {
    b64::encode(&Md5::digest(data))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UploadUrl {
    object_key: String,
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MultipartUrls {
    object_key: String,
    #[serde(rename = "partURLs")]
    part_urls: Vec<String>,
    #[serde(rename = "completeURL")]
    complete_url: String,
}

#[derive(Deserialize)]
struct IdResponse {
    id: i64,
}

#[derive(Deserialize)]
struct CollectionResponse {
    collection: IdResponse,
}

/// Legt eine Sammlung an und gibt ihre ID und ihren Schlüssel zurück.
pub async fn create_collection(session: &Session, name: &str, kind: &str) -> Result<(i64, Key)> {
    let key = Key::generate();
    let locked = lock_collection_key(session, &key)?;
    let name_box = secretbox::encrypt(name.as_bytes(), &key);
    let response: CollectionResponse = session
        .api
        .post("/collections")
        .json(&json!({
            "encryptedKey": locked.encrypted_key,
            "keyDecryptionNonce": locked.key_decryption_nonce,
            "kekEncryptedKey": locked.kek_encrypted_key,
            "kekKeyDecryptionNonce": locked.kek_key_decryption_nonce,
            "encryptedName": b64::encode(&name_box.encrypted_data),
            "nameDecryptionNonce": b64::encode(name_box.nonce.as_bytes()),
            "type": kind,
        }))
        .logged("POST /collections")
        .await?
        .json()
        .await?;
    Ok((response.collection.id, key))
}

async fn put_object(url: &str, data: Vec<u8>, md5: &str, attempt: (u32, u32)) -> Result<Option<String>> {
    put("PUT objekt", url, data, md5, true, attempt).await
}

/// PUT an eine vom Server signierte Adresse. Teile eines mehrteiligen Uploads werden wie in
/// der Web-App ohne `Content-Type` gesendet (die Signatur deckt nur `Content-MD5` ab).
async fn put(
    what: &'static str,
    url: &str,
    data: Vec<u8>,
    md5: &str,
    with_content_type: bool,
    attempt: (u32, u32),
) -> Result<Option<String>> {
    let mut request = crate::transfer::client().put(url).header("Content-MD5", md5);
    if with_content_type {
        request = request.header("Content-Type", "application/octet-stream");
    }
    // Als Strom in 64-KiB-Stücken senden, damit der Fortschritt mitgezählt werden kann. Die
    // Länge steht im Kopf, damit der Speicher keinen Teil-Upload (chunked) bekommt.
    let length = data.len();
    let pieces: Vec<bytes::Bytes> = data.chunks(64 * 1024).map(bytes::Bytes::copy_from_slice).collect();
    let stream = futures_util::stream::iter(pieces.into_iter().map(|piece| {
        if crate::progress::cancelled() {
            return Err(std::io::Error::other(crate::progress::CANCELLED));
        }
        crate::progress::transfer_add(piece.len() as u64);
        Ok::<_, std::io::Error>(piece)
    }));
    let request = request.header(reqwest::header::CONTENT_LENGTH, length).body(reqwest::Body::wrap_stream(stream));
    let response = crate::net::storage(what, url, length as u64, attempt, request)
        .await
        .map_err(|e| anyhow::anyhow!("Verbindung zum Speicher fehlgeschlagen: {}", e.without_url()))?;
    let status = response.status();
    if !status.is_success() {
        bail!("Speicher antwortete mit Status {status}");
    }
    Ok(response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned))
}

async fn upload_single(session: &Session, data: Vec<u8>) -> Result<String> {
    let md5 = md5_b64(&data);
    let mut last = None;
    for n in 1..=3u32 {
        ensure!(!crate::progress::cancelled(), crate::progress::CANCELLED);
        let attempt = async {
            let url: UploadUrl = session
                .api
                .post("/files/upload-url")
                .query(&[("ts", chrono_free_ts())])
                .json(&json!({ "contentLength": data.len(), "contentMD5": md5 }))
                .logged("POST /files/upload-url")
                .await?
                .json()
                .await?;
            crate::progress::transfer_start(crate::progress::Direction::Up, data.len() as u64);
            put_object(&url.url, data.clone(), &md5, (n, 3)).await?;
            anyhow::Ok(url.object_key)
        }
        .await;
        match attempt {
            Ok(key) => return Ok(key),
            Err(error) => {
                tracing::warn!("Upload-Versuch {n}/3 fehlgeschlagen: {error:#}");
                last = Some(error);
            }
        }
    }
    Err(last.unwrap()).context("Upload zum Speicher fehlgeschlagen")
}

fn chrono_free_ts() -> u128 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
}

struct Uploaded {
    object_key: String,
    size: usize,
    header: String,
    /// SHA-256 (hex) des Klartexts.
    sha256: String,
}

/// Verschlüsselt die Datei in 4-MiB-Blöcken und lädt sie hoch
/// (ab 5 Blöcken in Teilen, wie die Webapp).
async fn upload_file_body(session: &Session, path: &Path, file_key: &Key) -> Result<Uploaded> {
    let mut file = File::open(path).with_context(|| format!("{} nicht lesbar", path.display()))?;
    let length = file.metadata()?.len() as usize;
    let chunk_count = length.div_ceil(CHUNK).max(1);
    let mut encryptor = stream::Encryptor::new(file_key);
    let header = b64::encode(encryptor.header().as_bytes());
    let mut hasher = Sha256::new();

    let mut read_chunk = |index: usize| -> Result<Vec<u8>> {
        // Anhalten auch während des Verschlüsselns (große Dateien brauchen dafür eine Weile).
        ensure!(!crate::progress::cancelled(), crate::progress::CANCELLED);
        let start = index * CHUNK;
        let end = (start + CHUNK).min(length);
        let mut plain = vec![0u8; end - start];
        file.read_exact(&mut plain)?;
        sha2::Digest::update(&mut hasher, &plain);
        Ok(encryptor.push(&plain, index == chunk_count - 1)?)
    };

    if chunk_count < CHUNKS_PER_PART {
        let mut all = Vec::new();
        for index in 0..chunk_count {
            all.extend(read_chunk(index)?);
        }
        let size = all.len();
        drop(read_chunk);
        let sha256 = hex::encode(sha2::Digest::finalize(hasher));
        let object_key = upload_single(session, all).await?;
        return Ok(Uploaded { object_key, size, header, sha256 });
    }

    // Mehrteilig: Teile zwischenspeichern, damit nicht die ganze Datei im Speicher liegt.
    let mut spool = tempfile::tempfile()?;
    let mut part_md5s = Vec::new();
    let mut part_lengths = Vec::new();
    let mut pending = Vec::new();
    for index in 0..chunk_count {
        pending.extend(read_chunk(index)?);
        if (index + 1) % CHUNKS_PER_PART == 0 || index == chunk_count - 1 {
            part_md5s.push(md5_b64(&pending));
            part_lengths.push(pending.len());
            spool.write_all(&pending)?;
            pending.clear();
        }
    }
    let size: usize = part_lengths.iter().sum();
    drop(read_chunk);
    let sha256 = hex::encode(sha2::Digest::finalize(hasher));
    let urls: MultipartUrls = session
        .api
        .post("/files/multipart-upload-url")
        .query(&[("ts", chrono_free_ts())])
        .json(&json!({
            "contentLength": size,
            "partLength": part_lengths[0],
            "partMd5s": part_md5s,
        }))
        .logged("POST /files/multipart-upload-url")
        .await?
        .json()
        .await?;
    ensure!(urls.part_urls.len() >= part_lengths.len(), "Server lieferte zu wenige Upload-Adressen");

    spool.seek(SeekFrom::Start(0))?;
    let mut parts_xml = Vec::new();
    crate::progress::transfer_start(crate::progress::Direction::Up, size as u64);
    for (index, part_length) in part_lengths.iter().enumerate() {
        let mut part = vec![0u8; *part_length];
        spool.read_exact(&mut part)?;
        let mut etag = None;
        let mut last_error = None;
        for n in 1..=3u32 {
            ensure!(!crate::progress::cancelled(), crate::progress::CANCELLED);
            match put("PUT teil", &urls.part_urls[index], part.clone(), &part_md5s[index], false, (n, 3)).await {
                Ok(Some(tag)) => {
                    etag = Some(tag);
                    break;
                }
                Ok(None) => {
                    tracing::warn!("Teil {} Versuch {n}/3: Speicher lieferte kein ETag", index + 1);
                    last_error = Some(anyhow::anyhow!("Speicher lieferte kein ETag"));
                }
                Err(error) => {
                    tracing::warn!("Teil {} Versuch {n}/3 fehlgeschlagen: {error:#}", index + 1);
                    last_error = Some(error);
                }
            }
        }
        if etag.is_none()
            && let Some(error) = last_error
        {
            return Err(error).context(format!("Teil {} von {} fehlgeschlagen", index + 1, part_lengths.len()));
        }
        let etag = etag.context("Teil-Upload fehlgeschlagen")?;
        parts_xml.push(format!("<Part><PartNumber>{}</PartNumber><ETag>{etag}</ETag></Part>", index + 1));
    }
    let body = format!("<CompleteMultipartUpload>\n{}\n</CompleteMultipartUpload>", parts_xml.join("\n"));
    let request = crate::transfer::client()
        .post(&urls.complete_url)
        .header("Content-Type", "text/xml")
        .body(body.into_bytes());
    let response = crate::net::storage("POST abschluss", &urls.complete_url, 0, (1, 1), request)
        .await
        .map_err(|e| anyhow::anyhow!("Verbindung zum Speicher fehlgeschlagen: {}", e.without_url()))?;
    if !response.status().is_success() {
        bail!("Abschluss des Teil-Uploads fehlgeschlagen: Status {}", response.status());
    }
    Ok(Uploaded { object_key: urls.object_key, size, header, sha256 })
}

struct Thumbnail {
    object_key: String,
    header: String,
    size: usize,
}

/// Vorschaubild (Pflicht beim Server): 1x1 schwarz, mit demselben Dateischlüssel.
async fn upload_thumbnail(session: &Session, file_key: &Key) -> Result<Thumbnail> {
    let thumb_plain = b64::decode(THUMBNAIL_B64.trim())?;
    let mut thumb_encryptor = stream::Encryptor::new(file_key);
    let header = b64::encode(thumb_encryptor.header().as_bytes());
    let thumb_data = thumb_encryptor.push(&thumb_plain, true)?;
    let size = thumb_data.len();
    let object_key = upload_single(session, thumb_data).await?;
    Ok(Thumbnail { object_key, header, size })
}

fn modified_ms(path: &Path) -> Result<i64> {
    Ok(std::fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0))
}

/// Ergebnis eines Uploads: Datei-ID, Dateischlüssel und SHA-256 (hex) des hochgeladenen Inhalts.
pub struct Done {
    pub id: i64,
    pub key: Key,
    pub sha256: String,
}

/// Nimmt eine vorhandene Datei zusätzlich in eine weitere Sammlung auf (die Ordner darüber).
pub async fn add_to_collection(session: &Session, file: &Done, collection_id: i64, collection_key: &Key) -> Result<()> {
    let encrypted_key = secretbox::encrypt(file.key.as_bytes(), collection_key);
    session
        .api
        .post("/collections/add-files")
        .json(&json!({
            "collectionID": collection_id,
            "files": [{
                "id": file.id,
                "encryptedKey": b64::encode(&encrypted_key.encrypted_data),
                "keyDecryptionNonce": b64::encode(encrypted_key.nonce.as_bytes()),
            }],
        }))
        .logged("POST /collections/add-files")
        .await?;
    Ok(())
}

/// Lädt eine Datei in die Sammlung hoch und gibt die neue Datei-ID und ihren Hash zurück.
pub async fn upload_file(
    session: &Session,
    path: &Path,
    title: &str,
    collection_id: i64,
    collection_key: &Key,
) -> Result<Done> {
    let file_key = Key::generate();
    let body = upload_file_body(session, path, &file_key).await?;
    let thumb = upload_thumbnail(session, &file_key).await?;
    let (thumb_key, thumb_header, thumb_size) = (thumb.object_key, thumb.header, thumb.size);

    let encrypted_key = secretbox::encrypt(file_key.as_bytes(), collection_key);

    let modified_ms = modified_ms(path)?;
    let metadata = json!({
        "title": title,
        "creationTime": modified_ms,
        "modificationTime": modified_ms,
        "fileType": FILE_TYPE_OTHER,
    });
    let metadata = blob::encrypt(&serde_json::to_vec(&metadata)?, &file_key)?;
    let pub_magic = blob::encrypt(&serde_json::to_vec(&json!({ "noThumb": true, HASH_FIELD: body.sha256 }))?, &file_key)?;

    let created: IdResponse = session
        .api
        .post("/files")
        .json(&json!({
            "collectionID": collection_id,
            "encryptedKey": b64::encode(&encrypted_key.encrypted_data),
            "keyDecryptionNonce": b64::encode(encrypted_key.nonce.as_bytes()),
            "file": {
                "objectKey": body.object_key,
                "decryptionHeader": body.header,
                "size": body.size,
            },
            "thumbnail": {
                "objectKey": thumb_key,
                "decryptionHeader": thumb_header,
                "size": thumb_size,
            },
            "metadata": {
                "encryptedData": b64::encode(&metadata.encrypted_data),
                "decryptionHeader": b64::encode(metadata.decryption_header.as_bytes()),
            },
            "pubMagicMetadata": {
                "version": 1,
                "count": 1,
                "data": b64::encode(&pub_magic.encrypted_data),
                "header": b64::encode(pub_magic.decryption_header.as_bytes()),
            },
        }))
        .logged("POST /files")
        .await?
        .json()
        .await?;
    if created.id <= 0 {
        bail!("Server lieferte keine Datei-ID");
    }
    Ok(Done { id: created.id, key: file_key, sha256: body.sha256 })
}

/// Ersetzt den Inhalt einer bestehenden Server-Datei (gleiche ID, gleicher Dateischlüssel) über
/// `PUT /files/update`. Die alte Serverfassung ist danach weg (Entscheidung in ZIEL.md:
/// "einfach ersetzen"). Danach wird der neue Hash in die öffentlichen Magic-Metadaten
/// geschrieben; alle übrigen Felder dort (z. B. `editedName`) bleiben erhalten.
pub async fn replace_file(session: &Session, path: &Path, remote: &RemoteFile) -> Result<String> {
    let body = upload_file_body(session, path, &remote.key).await?;
    let thumb = upload_thumbnail(session, &remote.key).await?;

    let mut metadata = match &remote.metadata {
        Value::Object(map) => map.clone(),
        _ => Default::default(),
    };
    metadata.insert("modificationTime".into(), json!(modified_ms(path)?));
    metadata.entry("fileType").or_insert(json!(FILE_TYPE_OTHER));
    let metadata = blob::encrypt(&serde_json::to_vec(&Value::Object(metadata))?, &remote.key)?;

    session
        .api
        .put("/files/update")
        .json(&json!({
            "id": remote.id,
            "collectionID": remote.collection_id,
            "file": {
                "objectKey": body.object_key,
                "decryptionHeader": body.header,
                "size": body.size,
            },
            "thumbnail": {
                "objectKey": thumb.object_key,
                "decryptionHeader": thumb.header,
                "size": thumb.size,
            },
            "metadata": {
                "encryptedData": b64::encode(&metadata.encrypted_data),
                "decryptionHeader": b64::encode(metadata.decryption_header.as_bytes()),
            },
        }))
        .logged("PUT /files/update")
        .await
        .context("Server hat das Ersetzen abgelehnt")?;

    // Hash nachtragen (wie die Web-App beim Umbenennen: bestehende Felder übernehmen).
    let (version, existing) = remote.pub_magic.clone().unwrap_or((1, json!({})));
    let mut pub_magic = match existing {
        Value::Object(map) => map,
        _ => Default::default(),
    };
    pub_magic.insert("noThumb".into(), json!(true));
    pub_magic.insert(HASH_FIELD.into(), json!(body.sha256));
    let count = pub_magic.len();
    let encrypted = blob::encrypt(&serde_json::to_vec(&Value::Object(pub_magic))?, &remote.key)?;
    session
        .api
        .put("/files/public-magic-metadata")
        .json(&json!({
            "metadataList": [{
                "id": remote.id,
                "magicMetadata": {
                    "version": version.max(1),
                    "count": count,
                    "data": b64::encode(&encrypted.encrypted_data),
                    "header": b64::encode(encrypted.decryption_header.as_bytes()),
                },
            }],
        }))
        .logged("PUT /files/public-magic-metadata")
        .await
        .context("Inhalt ersetzt, aber Hash nicht gespeichert (wird beim nächsten Abgleich wiederholt)")?;
    Ok(body.sha256)
}
