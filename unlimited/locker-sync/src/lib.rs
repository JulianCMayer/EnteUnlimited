//! Kern des Locker-Sync: lokaler Ordner, Server-Seite, Upload, Konto und Abgleich.
//! Oberfläche (`ente-locker-sync-gui`) und Kommandozeile (`ente-locker-sync`) nutzen denselben Kern.

pub mod account;
pub mod download;
pub mod engine;
pub mod local;
pub mod remote;
pub mod settings;
pub mod state;
pub mod transfer;
pub mod upload;
pub mod vault;
pub mod worker;
