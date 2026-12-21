//! Schreibt Git-Commit, „geändert ja/nein“, Bauzeit und Rust-Version in die Programmdatei,
//! damit jede Logdatei sagt, welcher Stand lief (LOG-PLAN.md, Teil 1, Abschnitt 1).
//! Fehlt Git oder ist es kein Git-Baum, steht dort `unbekannt`; der Bau bricht nie ab.

use std::process::Command;

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn main() {
    let commit = run("git", &["rev-parse", "--short=10", "HEAD"]).filter(|s| !s.is_empty());
    let dirty = match &commit {
        Some(_) => match run("git", &["status", "--porcelain", "--untracked-files=no", "--", "."]) {
            Some(s) if s.is_empty() => "nein",
            Some(_) => "ja",
            None => "unbekannt",
        },
        None => "unbekannt",
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let rustc = run(&rustc, &["--version"]).unwrap_or_else(|| "unbekannt".into());
    println!("cargo:rustc-env=LOCKER_SYNC_COMMIT={}", commit.as_deref().unwrap_or("unbekannt"));
    println!("cargo:rustc-env=LOCKER_SYNC_DIRTY={dirty}");
    println!("cargo:rustc-env=LOCKER_SYNC_BUILD_SECS={secs}");
    println!("cargo:rustc-env=LOCKER_SYNC_RUSTC={rustc}");
    println!("cargo:rustc-env=LOCKER_SYNC_PROFILE={}", std::env::var("PROFILE").unwrap_or_default());
    // Neu bauen, wenn sich der Commit oder der Index ändert (nicht bei jeder Quelländerung nötig:
    // Quelländerungen bauen ohnehin neu und setzen dabei „geändert“ neu).
    if let Some(git_dir) = run("git", &["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={git_dir}/HEAD");
        println!("cargo:rerun-if-changed={git_dir}/index");
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");
}
