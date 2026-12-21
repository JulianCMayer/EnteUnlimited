//! HTTP-Client für die eigentlichen Daten (Objektspeicher), getrennt vom API-Client der
//! Ente-Crates. Dieser bricht nach 30 Sekunden ohne Antwort ab; bei großen Dateien und
//! langsamer Leitung dauert ein Upload länger. Die Web-App hat diese Grenze ebenfalls nicht.

use std::{sync::OnceLock, time::Duration};

pub fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .tcp_keepalive(Duration::from_secs(30))
            .http1_only()
            .user_agent(crate::account::USER_AGENT)
            .build()
            .expect("HTTP-Client konnte nicht starten")
    })
}
