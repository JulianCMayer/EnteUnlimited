//! Server-Seite: alle eigenen Locker-Sammlungen und ihre Dateien (nur lesend).
//!
//! Nur echte Dateien zählen. Info-Einträge (Notizen, Zugangsdaten, physische Dokumente,
//! Notfallkontakte) werden erkannt und nur gezählt; siehe ZIEL.md, Grundsatz 4.

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ente_core::{
    Session,
    crypto::{Header, Key as CryptoKey},
};
use ente_locker::sync::{self, CollectionChange, FileChange, LockerFile};
use serde_json::Value;

use crate::local::{DEFAULT_COLLECTION, Key};

/// Feld in den öffentlichen Magic-Metadaten, in dem wir den SHA-256 des Klartexts ablegen.
pub const HASH_FIELD: &str = "lockerSyncSha256";
/// Dateityp "Info-Eintrag" in Locker (Notiz, Zugangsdaten …).
const FILE_TYPE_INFO: i64 = 4;

pub struct RemoteFile {
    pub id: i64,
    pub collection_id: i64,
    pub key: CryptoKey,
    pub header: Header,
    /// Verschlüsselte Größe laut Server.
    pub size: Option<u64>,
    pub updation_time: i64,
    /// Änderungszeit aus den Metadaten, in Millisekunden.
    pub modification_ms: Option<i64>,
    /// SHA-256 (hex) des Klartexts, falls beim Hochladen mitgeschrieben.
    pub sha256: Option<String>,
    /// Entschlüsselte Metadaten (Titel, Zeiten, Typ); beim Ersetzen weiterverwendet.
    pub metadata: Value,
    /// Öffentliche Magic-Metadaten (Version, Inhalt); beim Ersetzen zusammengeführt.
    pub pub_magic: Option<(i64, Value)>,
}

pub struct Remote {
    /// (Tag, Titel) -> alle Dateien mit diesem Schlüssel; mehr als eine = Dublette.
    pub files: BTreeMap<Key, Vec<RemoteFile>>,
    /// Sammlungsname -> (ID, Schlüssel); nur eigene Sammlungen.
    pub collections: HashMap<String, (i64, CryptoKey)>,
    /// Übersprungene Info-Einträge (Notizen, Zugangsdaten …).
    pub skipped_items: usize,
    /// Übersprungene Sammlungen, die andere mit uns teilen.
    pub foreign_collections: usize,
}

fn copy_key(key: &CryptoKey) -> CryptoKey {
    CryptoKey::from_bytes(*key.as_bytes())
}

fn pub_magic(file: &LockerFile) -> Option<&Value> {
    file.documents.pub_magic_metadata.as_ref().map(|m| &m.data)
}

fn is_info_item(file: &LockerFile) -> bool {
    pub_magic(file).and_then(|m| m.get("info")).is_some_and(|v| !v.is_null())
        || file.documents.metadata.get("fileType").and_then(Value::as_i64) == Some(FILE_TYPE_INFO)
        || !file.has_object
}

/// Titel: ein in Locker umbenannter Name (`editedName`) hat Vorrang (wie `decrypt.ts`).
fn title(file: &LockerFile) -> String {
    pub_magic(file)
        .and_then(|m| m.get("editedName"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| file.documents.metadata.get("title").and_then(Value::as_str))
        .unwrap_or("(ohne Titel)")
        .to_owned()
}

pub async fn list(session: &Session) -> Result<Remote> {
    let mut collections: HashMap<i64, (String, CryptoKey)> = HashMap::new();
    let mut foreign = std::collections::HashSet::new();
    let mut since = 0;
    loop {
        let page = sync::collections_diff(session, since).await?;
        if page.changes.is_empty() {
            break;
        }
        for change in page.changes {
            match change {
                CollectionChange::Upsert(c) if c.owner_id != session.user_id => {
                    foreign.insert(c.id);
                    collections.remove(&c.id);
                }
                CollectionChange::Upsert(c) => {
                    let name = if c.kind == "uncategorized" {
                        DEFAULT_COLLECTION.to_owned()
                    } else {
                        c.name.clone().unwrap_or_else(|| "Untitled".into())
                    };
                    foreign.remove(&c.id);
                    collections.insert(c.id, (name, copy_key(&c.key)));
                }
                CollectionChange::Deleted { id, .. } => {
                    collections.remove(&id);
                    foreign.remove(&id);
                }
            }
        }
        if page.cursor == since {
            break;
        }
        since = page.cursor;
    }

    let mut files: BTreeMap<Key, Vec<RemoteFile>> = BTreeMap::new();
    let mut skipped_items = 0;
    for (id, (name, key)) in &collections {
        let mut pages = sync::file_pages(session, *id, key, 0);
        let mut current: HashMap<i64, Box<LockerFile>> = HashMap::new();
        while let Some(page) = pages.next().await? {
            for change in page.changes {
                match change {
                    FileChange::Upsert(f) => {
                        current.insert(f.file_ref.file_id, f);
                    }
                    FileChange::Deleted { file_ref, .. } => {
                        current.remove(&file_ref.file_id);
                    }
                }
            }
        }
        for (file_id, f) in current {
            if f.owner_id != session.user_id || is_info_item(&f) {
                skipped_items += 1;
                continue;
            }
            let Some(header) = f.file_header else {
                skipped_items += 1;
                continue;
            };
            let sha256 = pub_magic(&f)
                .and_then(|m| m.get(HASH_FIELD))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let remote = RemoteFile {
                id: file_id,
                collection_id: *id,
                key: copy_key(&f.key),
                header,
                size: f.file_size,
                updation_time: f.updation_time,
                modification_ms: f.documents.metadata.get("modificationTime").and_then(Value::as_i64),
                sha256,
                metadata: f.documents.metadata.clone(),
                pub_magic: f.documents.pub_magic_metadata.as_ref().map(|m| (m.version, m.data.clone())),
            };
            files
                .entry(Key { collection: name.clone(), title: title(&f) })
                .or_default()
                .push(remote);
        }
    }
    for list in files.values_mut() {
        list.sort_by_key(|f| f.id);
    }

    let collections = collections
        .into_iter()
        .map(|(id, (name, key))| (name, (id, key)))
        .collect();
    Ok(Remote { files, collections, skipped_items, foreign_collections: foreign.len() })
}
