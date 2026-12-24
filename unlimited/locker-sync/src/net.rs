//! Netzwerk-Log (LOG-PLAN.md, Teil 1, Abschnitt 5): jede eigene Anfrage an die API und an den
//! Objektspeicher hinterlässt eine Zeile mit Ziel, Status, Dauer und der `X-Request-ID` des
//! Servers. Nie mit Abfrageteil, Kopfzeilen oder Inhalt; beim Speicher nur der Host, weil die
//! Adresse signiert ist.

use std::time::Instant;

use ente_core::http::{Error as HttpError, RequestBuilder, SuccessResponse};

const TARGET: &str = "ente_locker_sync::http";

fn request_id(headers: &reqwest::header::HeaderMap) -> String {
    headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-")
        .to_owned()
}

/// Nur der Host einer (signierten) Adresse.
pub fn host(url: &str) -> String {
    url.split("://").nth(1).and_then(|rest| rest.split(['/', '?']).next()).unwrap_or("?").to_owned()
}

pub trait Logged {
    /// Wie `send().await?.error_for_status()`, aber mit Logzeile. `what` ist z. B.
    /// `"POST /files"`; IDs gehören nicht hinein (Platzhalter `{id}`).
    fn logged(self, what: &'static str) -> impl Future<Output = Result<SuccessResponse, HttpError>> + Send;
}

impl Logged for RequestBuilder {
    async fn logged(self, what: &'static str) -> Result<SuccessResponse, HttpError> {
        let start = Instant::now();
        match self.send().await {
            Ok(response) => {
                let status = response.status();
                let id = request_id(response.headers());
                let ms = start.elapsed().as_millis();
                if status >= 400 {
                    tracing::warn!(target: TARGET, "api {what} status={status} dauer={ms}ms request_id={id}");
                } else {
                    tracing::debug!(target: TARGET, "api {what} status={status} dauer={ms}ms request_id={id}");
                }
                response.error_for_status()
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "api {what} ohne Antwort nach {}ms: {error}", start.elapsed().as_millis());
                Err(error)
            }
        }
    }
}

/// Anfrage an den Objektspeicher senden und protokollieren (INFO: Datenübertragung).
/// `bytes` ist die gesendete Menge (0 beim Laden; dort meldet der Aufrufer das Ende).
pub async fn storage(
    what: &'static str,
    url: &str,
    bytes: u64,
    attempt: (u32, u32),
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response, reqwest::Error> {
    let start = Instant::now();
    let host = host(url);
    let result = request.send().await;
    let took = crate::logging::human_duration(start.elapsed());
    let (n, of) = attempt;
    match &result {
        Ok(r) if r.status().is_success() => tracing::info!(
            target: TARGET,
            "speicher {what} host={host} status={} dauer={took} bytes={} versuch={n}/{of}",
            r.status().as_u16(),
            crate::logging::human_bytes(bytes)
        ),
        Ok(r) => tracing::warn!(
            target: TARGET,
            "speicher {what} host={host} status={} dauer={took} bytes={} versuch={n}/{of}",
            r.status().as_u16(),
            crate::logging::human_bytes(bytes)
        ),
        Err(error) => tracing::warn!(
            target: TARGET,
            "speicher {what} host={host} fehlgeschlagen nach {took} versuch={n}/{of}: {}",
            // Ohne Adresse: sie ist signiert.
            error.without_url_ref()
        ),
    }
    result
}

trait WithoutUrlRef {
    fn without_url_ref(&self) -> String;
}

impl WithoutUrlRef for reqwest::Error {
    fn without_url_ref(&self) -> String {
        let mut text = self.to_string();
        if let Some(url) = self.url() {
            text = text.replace(url.as_str(), "[adresse]");
        }
        let kind = if self.is_timeout() {
            " (Zeitüberschreitung)"
        } else if self.is_connect() {
            " (keine Verbindung)"
        } else if self.is_body() {
            " (Abbruch im Datenstrom)"
        } else {
            ""
        };
        format!("{text}{kind}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beide Clients müssen starten. Sind in rustls zwei Krypto-Anbieter aktiv (ring und aws-lc-rs),
    /// bricht der Client der Ente-Crates erst zur Laufzeit ab, nicht beim Bauen.
    #[test]
    fn clients_start() {
        ente_core::http::Http::new().unwrap();
        crate::transfer::client();
    }

    #[test]
    fn host_only() {
        assert_eq!(host("https://s3.example.com/bucket/x?X-Amz-Signature=abc"), "s3.example.com");
        assert_eq!(host("http://localhost:3200?x"), "localhost:3200");
        assert_eq!(host("kaputt"), "?");
    }
}
