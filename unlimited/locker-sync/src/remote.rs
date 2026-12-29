//! Server-Seite: alle eigenen Locker-Sammlungen und ihre Dateien (nur lesend).
//!
//! Nur echte Dateien zählen. Info-Einträge (Notizen, Zugangsdaten, physische Dokumente,
//! Notfallkontakte) werden erkannt und nur gezählt; siehe ZIEL.md, Grundsatz 4.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use ente_core::{
    Session,
    crypto::{Header, Key as CryptoKey},
};
use ente_locker::sync::{self, CollectionChange, FileChange, LockerFile};
use serde_json::Value;

use crate::folders;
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
    /// Ordnerpfad -> (ID, Schlüssel) der Sammlung, in die dorthin hochgeladen wird; nur eigene
    /// Sammlungen, die auch die Web-App als diesen Ordner liest.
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
    // ID -> (Name, Art, Schlüssel)
    let mut collections: BTreeMap<i64, (String, String, CryptoKey)> = BTreeMap::new();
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
                    let name = c.name.clone().unwrap_or_else(|| "Untitled".into());
                    foreign.remove(&c.id);
                    collections.insert(c.id, (name, c.kind.clone(), copy_key(&c.key)));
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

    // Datei-ID -> (Datei, Ordner, in denen sie liegt, mit Sammlungs-ID)
    let mut documents: BTreeMap<i64, (Box<LockerFile>, BTreeMap<String, i64>, i64)> = BTreeMap::new();
    let mut targets: HashMap<String, (i64, CryptoKey)> = HashMap::new();
    let mut skipped = BTreeSet::new();
    // Aufsteigend nach ID: Bei zwei Sammlungen für denselben Ordner gilt wie im Web die ältere.
    for (id, (name, kind, key)) in &collections {
        let path = match kind.as_str() {
            "uncategorized" => Some(DEFAULT_COLLECTION.to_owned()),
            // Favoriten sind kein Ordner.
            "favorites" => None,
            _ => Some(folders::path_of_name(name)),
        };
        if let Some(path) = &path
            && (kind == "uncategorized" || folders::web_reads_as(name, path))
        {
            targets.entry(path.clone()).or_insert_with(|| (*id, copy_key(key)));
        }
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
            if f.owner_id != session.user_id || is_info_item(&f) || f.file_header.is_none() {
                skipped.insert(file_id);
                continue;
            }
            let entry = documents.entry(file_id).or_insert_with(|| (f, BTreeMap::new(), *id));
            if let Some(path) = &path {
                entry.1.entry(path.clone()).or_insert(*id);
            }
        }
    }

    let mut files: BTreeMap<Key, Vec<RemoteFile>> = BTreeMap::new();
    for (file_id, (f, memberships, any_collection)) in documents {
        let Some(header) = &f.file_header else { continue };
        let paths: BTreeSet<String> = memberships.keys().cloned().collect();
        let mut shown = folders::leaves(&paths);
        if shown.is_empty() {
            // Nur in den Favoriten: liegt im Root.
            shown.push(DEFAULT_COLLECTION.to_owned());
        }
        let sha256 = pub_magic(&f)
            .and_then(|m| m.get(HASH_FIELD))
            .and_then(Value::as_str)
            .map(str::to_owned);
        for path in shown {
            let remote = RemoteFile {
                id: file_id,
                collection_id: memberships.get(&path).copied().unwrap_or(any_collection),
                key: copy_key(&f.key),
                header: header.clone(),
                size: f.file_size,
                updation_time: f.updation_time,
                modification_ms: f.documents.metadata.get("modificationTime").and_then(Value::as_i64),
                sha256: sha256.clone(),
                metadata: f.documents.metadata.clone(),
                pub_magic: f.documents.pub_magic_metadata.as_ref().map(|m| (m.version, m.data.clone())),
            };
            files.entry(Key { collection: path, title: title(&f) }).or_default().push(remote);
        }
    }
    for list in files.values_mut() {
        list.sort_by_key(|f| f.id);
    }

    Ok(Remote { files, collections: targets, skipped_items: skipped.len(), foreign_collections: foreign.len() })
}
