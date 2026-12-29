//! Lokaler Ordner: Jeder Ordner unter dem Root ist ein Locker-Ordner, hier als ganzer Pfad
//! (`Familie/Archiv/2024`, auf dem Server siehe `folders.rs`); der Titel ist nur der Dateiname.
//! Dateien direkt im Root liegen im Tag `Uncategorized`.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

pub const DEFAULT_COLLECTION: &str = "Uncategorized";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    pub collection: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct LocalFile {
    pub path: PathBuf,
    pub size: u64,
    /// Änderungszeit in Millisekunden.
    pub mtime_ms: i64,
}

pub struct Scan {
    pub files: BTreeMap<Key, LocalFile>,
    /// Einträge, die nicht gelesen werden konnten; der Rest des Scans läuft weiter.
    pub problems: Vec<String>,
}

pub fn scan(root: &Path) -> Result<Scan> {
    // Der Root selbst muss lesbar sein; sonst gilt er als nicht erreichbar (nie als "leer").
    fs::read_dir(root).with_context(|| format!("{} ist nicht erreichbar", root.display()))?;
    let mut scan = Scan { files: BTreeMap::new(), problems: Vec::new() };
    walk(root, root, &mut scan);
    Ok(scan)
}

fn walk(root: &Path, dir: &Path, out: &mut Scan) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            out.problems.push(format!("{}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                out.problems.push(format!("{}: {error}", dir.display()));
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        // Versteckte Dateien, auch unsere `.name.partial`, gehören nicht zum Abgleich.
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(error) => {
                out.problems.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        if kind.is_dir() {
            walk(root, &path, out);
        } else if kind.is_file() {
            let Ok(relative) = path.strip_prefix(root) else { continue };
            let parts: Vec<String> = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            let key = match parts.as_slice() {
                [file] => Key { collection: DEFAULT_COLLECTION.into(), title: file.clone() },
                // Die Web-App schneidet Leerraum an Ordnernamen ab, also hier auch.
                [folders @ .., file] => Key { collection: crate::folders::path_of_name(&folders.join("/")), title: file.clone() },
                [] => continue,
            };
            match entry.metadata() {
                Ok(meta) => {
                    let mtime_ms = crate::state::mtime_ms(&meta);
                    if let Some(other) = out.files.insert(key, LocalFile { path, size: meta.len(), mtime_ms }) {
                        out.problems.push(format!("{}: gleicher Ordner und Name bis auf Leerzeichen", other.path.display()));
                    }
                }
                Err(error) => out.problems.push(format!("{}: {error}", path.display())),
            }
        }
    }
}

/// SHA-256 einer Datei als Hex-Text.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("{} nicht lesbar", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn clean_part(part: &str) -> Result<String> {
    let cleaned: String = part
        .chars()
        .map(|c| if c.is_control() || c == '\\' || c == '/' { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().to_owned();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        bail!("ungültiger Namensteil {part:?}");
    }
    Ok(cleaned)
}

/// Lokaler Pfad für (Tag, Titel) unter `root`, bereinigt und garantiert innerhalb von `root`.
/// Der Tag wird an `/` in Ordner zerlegt; ein `/` im Titel wird zu `_` (Titel = nur Dateiname).
pub fn local_path(root: &Path, key: &Key) -> Result<PathBuf> {
    let mut path = root.to_path_buf();
    if key.collection != DEFAULT_COLLECTION {
        for part in key.collection.split('/') {
            path.push(clean_part(part)?);
        }
    }
    path.push(clean_part(&key.title)?);
    let relative = path.strip_prefix(root)?;
    if relative.as_os_str().is_empty()
        || relative.components().any(|c| !matches!(c, Component::Normal(_)))
    {
        bail!("Pfad {:?} liegt nicht sicher im Ordner", key.title);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: &str, t: &str) -> Key {
        Key { collection: c.into(), title: t.into() }
    }

    #[test]
    fn local_path_maps_tag_and_subfolders() {
        let root = Path::new("/r");
        assert_eq!(local_path(root, &key("Familie/Archiv/2024", "b.pdf")).unwrap(), Path::new("/r/Familie/Archiv/2024/b.pdf"));
        // Ein "/" im Titel (z. B. aus einer anderen App) wird kein Unterordner.
        assert_eq!(local_path(root, &key("Tag", "a/b.pdf")).unwrap(), Path::new("/r/Tag/a_b.pdf"));
        assert_eq!(local_path(root, &key(DEFAULT_COLLECTION, "x.txt")).unwrap(), Path::new("/r/x.txt"));
    }

    #[test]
    fn local_path_rejects_escapes() {
        let root = Path::new("/r");
        assert!(local_path(root, &key("Tag/../..", "x")).is_err());
        assert!(local_path(root, &key("..", "x")).is_err());
        assert!(local_path(root, &key("Tag//Leer", "x")).is_err());
        assert!(local_path(root, &key("Tag", "..")).is_err());
        assert!(local_path(root, &key("Tag", "")).is_err());
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    #[test]
    fn scan_maps_folder_path_to_tag() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Familie/Archiv/2024")).unwrap();
        fs::write(root.join("Familie/Archiv/2024/rechnung.pdf"), b"x").unwrap();
        fs::write(root.join("lose.txt"), b"y").unwrap();
        fs::write(root.join("Familie/.versteckt.partial"), b"z").unwrap();
        let scan = scan(root).unwrap();
        let keys: Vec<_> = scan.files.keys().cloned().collect();
        assert_eq!(keys, vec![
            Key { collection: "Familie/Archiv/2024".into(), title: "rechnung.pdf".into() },
            Key { collection: DEFAULT_COLLECTION.into(), title: "lose.txt".into() },
        ]);
    }
}
