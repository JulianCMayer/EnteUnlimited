//! Server-Seite: alle Sammlungen und Dateien von Locker (nur lesend).

use std::collections::{BTreeMap, HashMap};

use anyhow::Result;
use ente_core::Session;
use ente_locker::sync::{self, CollectionChange, FileChange};

use crate::local::{DEFAULT_COLLECTION, Key};

#[derive(Debug, Clone)]
pub struct RemoteFile {
    pub id: i64,
    pub collection_id: i64,
    pub size: Option<u64>,
}

pub struct Remote {
    pub files: BTreeMap<Key, RemoteFile>,
    /// Sammlungsname -> (ID, Schlüssel)
    pub collections: HashMap<String, (i64, ente_core::crypto::Key)>,
}

pub async fn list(session: &Session) -> Result<Remote> {
    // Sammlungen (aktuelle Stände, gelöschte entfernt)
    let mut collections: HashMap<i64, (String, ente_core::crypto::Key)> = HashMap::new();
    let mut since = 0;
    loop {
        let page = sync::collections_diff(session, since).await?;
        if page.changes.is_empty() {
            break;
        }
        for change in page.changes {
            match change {
                CollectionChange::Upsert(c) => {
                    let name = if c.kind == "uncategorized" {
                        DEFAULT_COLLECTION.to_owned()
                    } else {
                        c.name.clone().unwrap_or_else(|| "Untitled".into())
                    };
                    collections.insert(c.id, (name, ente_core::crypto::Key::from_bytes(*c.key.as_bytes())));
                }
                CollectionChange::Deleted { id, .. } => {
                    collections.remove(&id);
                }
            }
        }
        if page.cursor == since {
            break;
        }
        since = page.cursor;
    }

    let mut files = BTreeMap::new();
    for (id, (name, key)) in &collections {
        let mut pages = sync::file_pages(session, *id, key, 0);
        let mut current: HashMap<i64, (String, Option<u64>)> = HashMap::new();
        while let Some(page) = pages.next().await? {
            for change in page.changes {
                match change {
                    FileChange::Upsert(f) => {
                        let title = f
                            .documents
                            .metadata
                            .get("title")
                            .and_then(|t| t.as_str())
                            .unwrap_or("(ohne Titel)")
                            .to_owned();
                        current.insert(f.file_ref.file_id, (title, f.file_size));
                    }
                    FileChange::Deleted { file_ref, .. } => {
                        current.remove(&file_ref.file_id);
                    }
                }
            }
        }
        for (file_id, (title, size)) in current {
            files.insert(
                Key { collection: name.clone(), title },
                RemoteFile { id: file_id, collection_id: *id, size },
            );
        }
    }
    let collections = collections
        .into_iter()
        .map(|(id, (name, key))| (name, (id, key)))
        .collect();
    Ok(Remote { files, collections })
}
