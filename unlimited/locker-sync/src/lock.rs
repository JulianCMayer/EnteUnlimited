//! Sperrdateien: höchstens ein Abgleich pro Root zur Zeit (Fenster, Kommandozeile und Dienst
//! gleich) und höchstens ein Hintergrunddienst pro Person (SYNC-PLAN.md, Meilenstein 9, Punkt 2).
//! `flock` gibt das System auch nach einem Absturz frei; es bleibt keine „tote“ Sperre liegen.

use std::{
    fmt, fs,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use crate::state;

/// Gehaltene Sperre; wird beim Verwerfen freigegeben.
#[derive(Debug)]
pub struct Guard {
    _file: fs::File,
    path: PathBuf,
}

impl Guard {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Fehler: Die Sperre hält gerade ein anderer Prozess.
#[derive(Debug)]
pub struct Busy {
    pub what: String,
}

impl fmt::Display for Busy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.what)
    }
}

impl std::error::Error for Busy {}

/// Ist der Fehler „gerade belegt“?
pub fn is_busy(error: &anyhow::Error) -> bool {
    error.chain().any(|c| c.downcast_ref::<Busy>().is_some())
}

/// Versucht die Sperre `path` zu nehmen. `Ok(None)`: belegt.
pub fn try_lock(path: &Path) -> Result<Option<Guard>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .with_context(|| format!("Sperrdatei {} nicht anlegbar", path.display()))?;
    // SAFETY: gültiger Dateideskriptor, solange `file` lebt.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(Some(Guard { _file: file, path: path.to_owned() }));
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(None)
    } else {
        Err(error).with_context(|| format!("Sperre {} nicht nehmbar", path.display()))
    }
}

pub fn root_lock_path(root: &Path, user_id: i64) -> PathBuf {
    state::state_dir().join(format!("{}.lock", state::root_id(root, user_id)))
}

/// Sperre für den Abgleich eines Roots; belegt → Fehler `Busy`.
pub fn lock_root(root: &Path, user_id: i64) -> Result<Guard> {
    match try_lock(&root_lock_path(root, user_id))? {
        Some(guard) => Ok(guard),
        None => Err(Busy {
            what: format!(
                "Für {} läuft gerade schon ein Abgleich (Fenster, Hintergrund oder Kommandozeile). Bitte warten.",
                root.display()
            ),
        }
        .into()),
    }
}

/// Ist der Root gerade gesperrt (läuft ein Abgleich)?
pub fn root_busy(root: &Path, user_id: i64) -> bool {
    matches!(try_lock(&root_lock_path(root, user_id)), Ok(None))
}

pub fn daemon_lock_path() -> PathBuf {
    state::state_dir().join("dienst.lock")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_lock_is_refused_and_released_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.lock");
        let first = try_lock(&path).unwrap().expect("erste Sperre");
        assert!(try_lock(&path).unwrap().is_none(), "zweite Sperre muss abgewiesen werden");
        assert_eq!(first.path(), path);
        drop(first);
        assert!(try_lock(&path).unwrap().is_some(), "nach dem Freigeben wieder frei");
    }

    #[test]
    fn busy_error_is_recognised() {
        let error: anyhow::Error = Busy { what: "belegt".into() }.into();
        assert!(is_busy(&error.context("Abgleich")));
        assert!(!is_busy(&anyhow::anyhow!("anders")));
    }
}
