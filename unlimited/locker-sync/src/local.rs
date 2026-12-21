//! Lokaler Ordner: erste Ebene = Sammlung, Rest des Pfads = Dateititel.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

pub const DEFAULT_COLLECTION: &str = "Uncategorized";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub collection: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct LocalFile {
    pub path: PathBuf,
    pub size: u64,
}

pub fn scan(root: &Path) -> Result<BTreeMap<Key, LocalFile>> {
    let mut files = BTreeMap::new();
    walk(root, root, &mut files)?;
    Ok(files)
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<Key, LocalFile>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("{} nicht lesbar", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(root, &path, out)?;
        } else if kind.is_file() {
            let relative: Vec<String> = path
                .strip_prefix(root)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            let key = match relative.as_slice() {
                [file] => Key { collection: DEFAULT_COLLECTION.into(), title: file.clone() },
                [first, rest @ ..] => Key { collection: first.clone(), title: rest.join("/") },
                [] => continue,
            };
            let size = entry.metadata()?.len();
            out.insert(key, LocalFile { path, size });
        }
    }
    Ok(())
}
