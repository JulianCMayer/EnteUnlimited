//! Liest (nur lesend) das Login der Ente-CLI: Server, Token und Schlüssel.
//!
//! Wir führen kein eigenes Login ein. Wer `ente account login --app locker` ausgeführt hat,
//! kann dieses Werkzeug nutzen. Das Format gehört der CLI; wir prüfen die Schema-Version.

use std::{collections::BTreeMap, env, fs, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};
use ente_accounts::pq::request_pq_key;
use ente_core::{
    Session, b64,
    crypto::{Key, SecretKey, blob},
    http::{ApiConfig, Auth},
    pq::KeyAttributes,
};
use serde::Deserialize;

const SCHEMA_VERSION: u8 = 1;
const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
const LOCKER_PACKAGE: &str = "io.ente.locker";

#[derive(Deserialize)]
struct EncryptedVault {
    data: String,
}

#[derive(Deserialize)]
struct Versioned<T> {
    schema_version: u8,
    state: T,
}

#[derive(Deserialize)]
struct State {
    accounts: Vec<Account>,
    selected: Option<String>,
}

#[derive(Deserialize)]
struct Account {
    storage_id: String,
    name: String,
    email: String,
    origin: String,
    user_id: i64,
    identity: Identity,
    sessions: BTreeMap<String, StoredSession>,
}

#[derive(Deserialize)]
struct Identity {
    master_key: Vec<u8>,
    recovery_key: Vec<u8>,
    secret_key: Vec<u8>,
    pq_key_attributes: Option<KeyAttributes>,
}

#[derive(Deserialize)]
struct StoredSession {
    token: Vec<u8>,
}

pub struct Login {
    pub name: String,
    pub email: String,
    pub origin: String,
    session: Session,
}

impl Login {
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn into_session(self) -> Session {
        self.session
    }
}

fn cli_home() -> Result<PathBuf> {
    if let Some(home) = env::var_os("ENTE_CLI_HOME") {
        ensure!(!home.is_empty(), "ENTE_CLI_HOME darf nicht leer sein");
        return Ok(home.into());
    }
    Ok(dirs::data_local_dir()
        .context("Datenordner nicht gefunden; ENTE_CLI_HOME setzen")?
        .join("ente-cli"))
}

fn vault_key(home: &std::path::Path) -> Result<Key> {
    if let Ok(value) = env::var("ENTE_CLI_VAULT_KEY") {
        return Key::try_from_slice(&b64::decode(&value)?).map_err(Into::into);
    }
    let entry = keyring::Entry::new("io.ente.cli", &home.to_string_lossy())
        .context("Zugriff auf den System-Schlüsselbund nicht möglich")?;
    let bytes = entry
        .get_secret()
        .context("Kein CLI-Schlüssel im System-Schlüsselbund gefunden (ist die CLI angemeldet?)")?;
    if bytes.len() == Key::BYTES {
        Ok(Key::try_from_slice(&bytes)?)
    } else {
        let text = std::str::from_utf8(&bytes).context("CLI-Schlüssel hat ein unbekanntes Format")?;
        Ok(Key::try_from_slice(&b64::decode(text)?)?)
    }
}

fn load_state() -> Result<State> {
    let home = fs::canonicalize(cli_home()?).context("CLI-Ordner nicht gefunden; zuerst `ente account login` ausführen")?;
    let raw = fs::read(home.join("vault.json")).context("CLI-Vault nicht lesbar")?;
    let key = vault_key(&home)?;
    let encrypted: EncryptedVault = serde_json::from_slice(&raw).context("Unbekanntes Vault-Format")?;
    let plaintext = blob::decrypt_combined(&b64::decode(&encrypted.data)?, &key)
        .map_err(|_| anyhow::anyhow!("CLI-Vault lässt sich nicht entsperren (falscher Schlüssel?)"))?;
    let version: Versioned<serde::de::IgnoredAny> = serde_json::from_slice(&plaintext)?;
    ensure!(
        version.schema_version == SCHEMA_VERSION,
        "CLI-Vault hat Format {}; dieses Werkzeug kennt nur {SCHEMA_VERSION}",
        version.schema_version
    );
    Ok(serde_json::from_slice::<Versioned<State>>(&plaintext)?.state)
}

pub async fn open_locker(account_name: Option<&str>) -> Result<Login> {
    // Der Schlüsselbund blockiert intern; deshalb in einem eigenen Thread.
    let state = tokio::task::spawn_blocking(load_state).await??;
    let index = match account_name {
        Some(name) => state
            .accounts
            .iter()
            .position(|a| a.name == name)
            .with_context(|| format!("Kein Konto namens {name:?}"))?,
        None => match state
            .accounts
            .iter()
            .position(|a| Some(&a.storage_id) == state.selected.as_ref())
        {
            Some(index) => index,
            None if state.accounts.len() == 1 => 0,
            None => bail!("Kein Konto gewählt; --account NAME angeben"),
        },
    };
    let account = &state.accounts[index];
    let token = &account
        .sessions
        .get("locker")
        .with_context(|| {
            format!(
                "Konto {:?} ist nicht bei Locker angemeldet. Zuerst ausführen: ente account login --account {:?} --app locker",
                account.name, account.name
            )
        })?
        .token;

    let open = |pq: Option<&KeyAttributes>| -> Result<Session> {
        let mut config = ApiConfig::new(account.origin.clone());
        config.client_package = Some(LOCKER_PACKAGE.into());
        config.user_agent = Some(USER_AGENT.into());
        config.auth = Some(Auth::User(b64::encode_url_safe(token)));
        let master_key = Key::try_from_slice(&account.identity.master_key)?;
        let pq_secret_key = pq.map(|a| a.unlock(&master_key)).transpose()?;
        Ok(Session::new(
            config,
            account.user_id,
            master_key,
            Key::try_from_slice(&account.identity.recovery_key)?,
            SecretKey::try_from_slice(&account.identity.secret_key)?,
            pq_secret_key,
        )?)
    };
    let mut session = open(account.identity.pq_key_attributes.as_ref())?;
    if !session.accepts_pq() {
        // Nur im Speicher: gespeichert wird nichts, das Login gehört der CLI.
        if let Ok(Some(stored)) = request_pq_key(&session).await {
            session = open(Some(&stored))?;
        }
    }
    Ok(Login {
        name: account.name.clone(),
        email: account.email.clone(),
        origin: account.origin.clone(),
        session,
    })
}
