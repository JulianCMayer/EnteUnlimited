//! Das Ordnermodell der Locker-Web-App (`web/apps/locker/src/unlimited/folder-paths.ts` auf dem
//! Zweig `locker-web`): Jeder Ordner ist eine Sammlung, die nach ihrem ganzen Pfad heißt
//! (`Steuer / 2026`), und ein Dokument in einem Ordner gehört auch zu allen Ordnern darüber.
//! Im Sync heißt derselbe Pfad `Steuer/2026`.

use std::collections::BTreeSet;

use crate::local::DEFAULT_COLLECTION;

/// Sync-Pfad zu einem Sammlungsnamen. Auch `A/B` ohne Leerzeichen (so hat der Sync früher
/// angelegt) gilt als Ordner `B` in `A`, damit nichts ein zweites Mal hochgeladen wird.
pub fn path_of_name(name: &str) -> String {
    let parts: Vec<&str> = name
        .split('/')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        name.to_owned()
    } else {
        parts.join("/")
    }
}

/// Sammlungsname, wie ihn die Web-App für diesen Pfad bildet.
pub fn name_of_path(path: &str) -> String {
    path.split('/').collect::<Vec<_>>().join(" / ")
}

/// Liest die Web-App diesen Sammlungsnamen als genau diesen Pfad? Sie trennt nur an `/` mit
/// Leerraum auf beiden Seiten; nur solche Sammlungen nimmt der Sync zum Hochladen.
pub fn web_reads_as(name: &str, path: &str) -> bool {
    let mut segments = vec![String::new()];
    let words: Vec<&str> = name.split_whitespace().collect();
    for (n, word) in words.iter().enumerate() {
        if *word == "/" && n > 0 && n + 1 < words.len() {
            segments.push(String::new());
        } else if let Some(segment) = segments.last_mut() {
            if !segment.is_empty() {
                segment.push(' ');
            }
            segment.push_str(word);
        }
    }
    let wanted: Vec<String> = path
        .split('/')
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    segments == wanted
}

/// Alle Ordner, zu denen ein Dokument in `path` gehören muss, von oben nach unten.
pub fn with_parents(path: &str) -> Vec<String> {
    if path == DEFAULT_COLLECTION {
        return vec![path.to_owned()];
    }
    let mut prefix = String::new();
    path.split('/')
        .map(|part| {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            prefix.clone()
        })
        .collect()
}

/// Die Ordner, in denen ein Dokument gezeigt wird: ohne die, die nur über einem anderen liegen.
/// `Uncategorized` ist der Root und liegt damit über allen.
pub fn leaves(paths: &BTreeSet<String>) -> Vec<String> {
    paths
        .iter()
        .filter(|path| {
            !paths.iter().any(|other| {
                other != *path
                    && (*path == DEFAULT_COLLECTION || other.starts_with(&format!("{path}/")))
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn names_and_paths() {
        assert_eq!(path_of_name("Steuer / 2026"), "Steuer/2026");
        assert_eq!(path_of_name("Steuer/2026"), "Steuer/2026");
        assert_eq!(path_of_name("  Haus  /  Dach "), "Haus/Dach");
        assert_eq!(name_of_path("Steuer/2026"), "Steuer / 2026");
        assert!(web_reads_as("Steuer / 2026", "Steuer/2026"));
        assert!(web_reads_as("Steuer", "Steuer"));
        assert!(!web_reads_as("Steuer/2026", "Steuer/2026"));
        assert!(!web_reads_as("Steuer /2026", "Steuer/2026"));
    }

    #[test]
    fn parents_and_leaves() {
        assert_eq!(with_parents("a/b/c"), ["a", "a/b", "a/b/c"]);
        assert_eq!(with_parents(DEFAULT_COLLECTION), [DEFAULT_COLLECTION]);
        assert_eq!(leaves(&set(&["a", "a/b", "a/b/c", "d"])), ["a/b/c", "d"]);
        assert_eq!(leaves(&set(&["a", "ab/c"])), ["a", "ab/c"]);
        assert_eq!(leaves(&set(&[DEFAULT_COLLECTION, "a"])), ["a"]);
        assert_eq!(leaves(&set(&[DEFAULT_COLLECTION])), [DEFAULT_COLLECTION]);
    }
}
