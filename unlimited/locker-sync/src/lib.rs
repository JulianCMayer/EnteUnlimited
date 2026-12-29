//! Kern des Locker-Sync: lokaler Ordner, Server-Seite, Upload, Konto und Abgleich.
//! Oberfläche (`ente-locker-sync-gui`) und Kommandozeile (`ente-locker-sync`) nutzen denselben Kern.

#![warn(clippy::print_stdout, clippy::print_stderr, clippy::let_underscore_must_use)]

pub mod account;
pub mod download;
pub mod daemon;
pub mod engine;
pub mod folders;
pub mod local;
pub mod lock;
pub mod logging;
pub mod net;
pub mod report;
pub mod progress;
pub mod remote;
pub mod settings;
pub mod state;
pub mod status_file;
pub mod transfer;
pub mod tray;
pub mod upload;
pub mod vault;
pub mod worker;
