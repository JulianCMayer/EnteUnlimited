//! Konten der App (ein Schlüsselbund-Eintrag pro Konto-ID). Token und Schlüssel liegen im System-Schlüsselbund, nie im Klartext
//! in einer Datei. Das Passwort wird nicht gespeichert.

use anyhow::{Context, Result};
use ente_accounts::{
    AccountsClient, AccountsClientConfig, AuthenticatedAccount, auth, pq::request_pq_key,
};
use ente_core::{
    Session, b64,
    crypto::{Key, SecretKey},
    http::{ApiConfig, Auth},
    pq::KeyAttributes,
};
use serde::{Deserialize, Serialize};

pub const USER_AGENT: &str = concat!("ente-locker-sync/", env!("CARGO_PKG_VERSION"));
pub const LOCKER_PACKAGE: &str = "io.ente.locker";
const KEYRING_SERVICE: &str = "ente-locker-sync";
/// Name des einzigen Eintrags vor den Mehrkonto-Einstellungen (v1).
const LEGACY_USER: &str = "konto";

#[derive(Serialize, Deserialize, Clone)]
pub struct Stored {
    pub origin: String,
    pub email: String,
    pub user_id: i64,
    pub token: Vec<u8>,
    pub master_key: Vec<u8>,
    pub recovery_key: Vec<u8>,
    pub secret_key: Vec<u8>,
    pub pq_key_attributes: Option<KeyAttributes>,
}

pub fn client(origin: &str) -> Result<AccountsClient> {
    Ok(AccountsClient::new(
        AccountsClientConfig::new(LOCKER_PACKAGE)
            .with_origin(origin)
            .with_user_agent(USER_AGENT),
    )?)
}

pub fn from_authenticated(
    origin: &str,
    email: &str,
    account: &mut AuthenticatedAccount,
) -> Result<Stored> {
    let recovery = auth::recovery_key_from_mnemonic_or_hex(&std::mem::take(&mut account.recovery_key))?;
    Ok(Stored {
        origin: origin.to_owned(),
        email: email.to_owned(),
        user_id: account.user_id,
        token: std::mem::take(&mut account.secrets.token),
        master_key: std::mem::take(&mut account.secrets.master_key),
        recovery_key: recovery.into_vec(),
        secret_key: std::mem::take(&mut account.secrets.secret_key),
        pq_key_attributes: account.key_attributes.pq_key_attributes.take(),
    })
}

/// Schlüsselbund-Eintrag eines Kontos: Dienst `ente-locker-sync`, Name = zufällige Konto-ID.
fn entry(id: &str) -> Result<keyring::Entry> {
    anyhow::ensure!(!id.is_empty() && id != LEGACY_USER, "ungültige Konto-ID");
    keyring::Entry::new(KEYRING_SERVICE, id).context("Zugriff auf den System-Schlüsselbund nicht möglich")
}

fn legacy_entry() -> Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, LEGACY_USER).context("Zugriff auf den System-Schlüsselbund nicht möglich")
}

fn read(entry: keyring::Entry) -> Result<Option<Stored>> {
    match entry.get_secret() {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).context("Gespeichertes Konto unlesbar")?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error).context("Schlüsselbund nicht lesbar"),
    }
}

fn delete(entry: keyring::Entry) -> Result<()> {
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error).context("Konto konnte nicht aus dem Schlüsselbund entfernt werden"),
    }
}

/// Blockierend: vom Aufrufer in `spawn_blocking` ausführen.
pub fn save(id: &str, stored: &Stored) -> Result<()> {
    entry(id)?
        .set_secret(&serde_json::to_vec(stored)?)
        .context("Konto konnte nicht im Schlüsselbund gespeichert werden")
}

/// Blockierend: vom Aufrufer in `spawn_blocking` ausführen.
pub fn load(id: &str) -> Result<Option<Stored>> {
    read(entry(id)?)
}

/// Blockierend: vom Aufrufer in `spawn_blocking` ausführen.
pub fn forget(id: &str) -> Result<()> {
    delete(entry(id)?)
}

/// Eintrag aus der Zeit mit nur einem Konto (Name `konto`); nur für den Umzug.
pub fn load_legacy() -> Result<Option<Stored>> {
    read(legacy_entry()?)
}

pub fn forget_legacy() -> Result<()> {
    delete(legacy_entry()?)
}

pub async fn open_session(stored: &Stored) -> Result<Session> {
    let open = |pq: Option<&KeyAttributes>| -> Result<Session> {
        let mut config = ApiConfig::new(stored.origin.clone());
        config.client_package = Some(LOCKER_PACKAGE.into());
        config.user_agent = Some(USER_AGENT.into());
        config.auth = Some(Auth::User(b64::encode_url_safe(&stored.token)));
        let master_key = Key::try_from_slice(&stored.master_key)?;
        let pq_secret_key = pq.map(|a| a.unlock(&master_key)).transpose()?;
        Ok(Session::new(
            config,
            stored.user_id,
            master_key,
            Key::try_from_slice(&stored.recovery_key)?,
            SecretKey::try_from_slice(&stored.secret_key)?,
            pq_secret_key,
        )?)
    };
    let mut session = open(stored.pq_key_attributes.as_ref())?;
    if !session.accepts_pq() {
        if let Ok(Some(attributes)) = request_pq_key(&session).await {
            session = open(Some(&attributes))?;
        }
    }
    Ok(session)
}
