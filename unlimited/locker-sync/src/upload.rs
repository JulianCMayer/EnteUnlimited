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
use md5::{Digest, Md5};
use serde::Deserialize;
use serde_json::json;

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
    part_urls: Vec<String>,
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
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok((response.collection.id, key))
}

async fn put_object(session: &Session, url: &str, data: Vec<u8>, md5: &str) -> Result<Option<String>> {
    let response = session
        .api
        .http()
        .put(url)
        .header("Content-Type", "application/octet-stream")
        .header("Content-MD5", md5)
        .body(data)
        .send()
        .await?
        .error_for_status()?;
    Ok(response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned))
}

async fn upload_single(session: &Session, data: Vec<u8>) -> Result<String> {
    let md5 = md5_b64(&data);
    let mut last = None;
    for _ in 0..3 {
        let attempt = async {
            let url: UploadUrl = session
                .api
                .post("/files/upload-url")
                .query(&[("ts", chrono_free_ts())])
                .json(&json!({ "contentLength": data.len(), "contentMD5": md5 }))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            put_object(session, &url.url, data.clone(), &md5).await?;
            anyhow::Ok(url.object_key)
        }
        .await;
        match attempt {
            Ok(key) => return Ok(key),
            Err(error) => last = Some(error),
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
}

/// Verschlüsselt die Datei in 4-MiB-Blöcken und lädt sie hoch
/// (ab 5 Blöcken in Teilen, wie die Webapp).
async fn upload_file_body(session: &Session, path: &Path, file_key: &Key) -> Result<Uploaded> {
    let mut file = File::open(path).with_context(|| format!("{} nicht lesbar", path.display()))?;
    let length = file.metadata()?.len() as usize;
    let chunk_count = length.div_ceil(CHUNK).max(1);
    let mut encryptor = stream::Encryptor::new(file_key);
    let header = b64::encode(encryptor.header().as_bytes());

    let mut read_chunk = |index: usize| -> Result<Vec<u8>> {
        let start = index * CHUNK;
        let end = (start + CHUNK).min(length);
        let mut plain = vec![0u8; end - start];
        file.read_exact(&mut plain)?;
        Ok(encryptor.push(&plain, index == chunk_count - 1)?)
    };

    if chunk_count < CHUNKS_PER_PART {
        let mut all = Vec::new();
        for index in 0..chunk_count {
            all.extend(read_chunk(index)?);
        }
        let size = all.len();
        let object_key = upload_single(session, all).await?;
        return Ok(Uploaded { object_key, size, header });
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
    let urls: MultipartUrls = session
        .api
        .post("/files/multipart-upload-url")
        .query(&[("ts", chrono_free_ts())])
        .json(&json!({
            "contentLength": size,
            "partLength": part_lengths[0],
            "partMd5s": part_md5s,
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    ensure!(urls.part_urls.len() >= part_lengths.len(), "Server lieferte zu wenige Upload-Adressen");

    spool.seek(SeekFrom::Start(0))?;
    let mut parts_xml = Vec::new();
    for (index, part_length) in part_lengths.iter().enumerate() {
        let mut part = vec![0u8; *part_length];
        spool.read_exact(&mut part)?;
        let mut etag = None;
        for _ in 0..3 {
            match put_object(session, &urls.part_urls[index], part.clone(), &part_md5s[index]).await {
                Ok(Some(tag)) => {
                    etag = Some(tag);
                    break;
                }
                _ => continue,
            }
        }
        let etag = etag.context("Teil-Upload fehlgeschlagen")?;
        parts_xml.push(format!("<Part><PartNumber>{}</PartNumber><ETag>{etag}</ETag></Part>", index + 1));
    }
    let body = format!("<CompleteMultipartUpload>\n{}\n</CompleteMultipartUpload>", parts_xml.join("\n"));
    session
        .api
        .http()
        .post(&urls.complete_url)
        .header("Content-Type", "text/xml")
        .body(body.into_bytes())
        .send()
        .await?
        .error_for_status()?;
    Ok(Uploaded { object_key: urls.object_key, size, header })
}

/// Lädt eine Datei in die Sammlung hoch und gibt die neue Datei-ID zurück.
pub async fn upload_file(
    session: &Session,
    path: &Path,
    title: &str,
    collection_id: i64,
    collection_key: &Key,
) -> Result<i64> {
    let file_key = Key::generate();
    let body = upload_file_body(session, path, &file_key).await?;

    // Vorschaubild (Pflicht beim Server): 1x1 schwarz, mit demselben Dateischlüssel.
    let thumb_plain = b64::decode(THUMBNAIL_B64.trim())?;
    let mut thumb_encryptor = stream::Encryptor::new(&file_key);
    let thumb_header = b64::encode(thumb_encryptor.header().as_bytes());
    let thumb_data = thumb_encryptor.push(&thumb_plain, true)?;
    let thumb_size = thumb_data.len();
    let thumb_key = upload_single(session, thumb_data).await?;

    let encrypted_key = secretbox::encrypt(file_key.as_bytes(), collection_key);

    let modified_ms = std::fs::metadata(path)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let metadata = json!({
        "title": title,
        "creationTime": modified_ms,
        "modificationTime": modified_ms,
        "fileType": FILE_TYPE_OTHER,
    });
    let metadata = blob::encrypt(&serde_json::to_vec(&metadata)?, &file_key)?;
    let pub_magic = blob::encrypt(&serde_json::to_vec(&json!({ "noThumb": true }))?, &file_key)?;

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
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if created.id <= 0 {
        bail!("Server lieferte keine Datei-ID");
    }
    Ok(created.id)
}
