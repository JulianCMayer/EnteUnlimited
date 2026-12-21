//! Fortschritt eines Abgleichs (LOG-PLAN.md, Teil 2, H): Phase, welche Datei gerade dran ist,
//! wie viele Bytes übertragen sind, Gesamtstand mit Restzeit, und das Signal „Anhalten“.
//! Der Abgleich läuft immer nur für eine Datei zur Zeit, darum genügt ein prozessweiter
//! Empfänger. Ohne Empfänger passiert nichts außer der Logzeile alle 30 Sekunden.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

/// Abschnitte eines Laufs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Lokalen Ordner lesen.
    Scan,
    /// Liste vom Server holen.
    ServerList,
    /// Vergleichen (dabei geänderte Dateien hashen).
    Compare,
    /// Hoch- und herunterladen.
    Transfer,
    /// Fertig (oder angehalten).
    Done,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Scan => "Ordner lesen",
            Phase::ServerList => "Liste vom Server holen",
            Phase::Compare => "Dateien vergleichen",
            Phase::Transfer => "Übertragen",
            Phase::Done => "Fertig",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Progress {
    /// Neuer Abschnitt bzw. Stand darin (`total` 0 = unbekannt).
    Phase { phase: Phase, done: usize, total: usize },
    /// Eine Datei wird bearbeitet (Nummer `index` von `count`, ab 1); `size` ist die geplante Größe.
    File { index: usize, count: usize, collection: String, title: String, direction: Direction, size: u64 },
    /// Bytes der laufenden Übertragung (verschlüsselte Größe).
    Bytes { direction: Direction, done: u64, total: u64 },
    /// Datei fertig; `error` ist gesetzt, wenn es nicht geklappt hat.
    FileDone { collection: String, title: String, error: Option<String> },
    /// Gesamtstand der Übertragung mit geschätzter Restzeit (erst nach 10 s Messung).
    Overall { files_done: usize, files_total: usize, bytes_done: u64, bytes_total: u64, eta: Option<Duration> },
}

pub type Sink = Arc<dyn Fn(Progress) + Send + Sync>;

struct Transfer {
    direction: Direction,
    done: u64,
    total: u64,
    last: Option<Instant>,
}

#[derive(Default)]
struct Totals {
    files_total: usize,
    bytes_total: u64,
    files_done: usize,
    bytes_finished: u64,
    current_size: u64,
    current_done: u64,
    start: Option<Instant>,
    last_log: Option<Instant>,
}

static SINK: Mutex<Option<Sink>> = Mutex::new(None);
static TRANSFER: Mutex<Transfer> = Mutex::new(Transfer { direction: Direction::Down, done: 0, total: 0, last: None });
static TOTALS: Mutex<Option<Totals>> = Mutex::new(None);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Höchstens so oft wird ein Byte-Stand gemeldet.
const EVERY: Duration = Duration::from_millis(150);
/// So oft steht der Fortschritt im Log.
const LOG_EVERY: Duration = Duration::from_secs(30);
/// Fehlertext, wenn ein Lauf angehalten wurde.
pub const CANCELLED: &str = "Angehalten";

pub fn set_sink(sink: Option<Sink>) {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = sink;
}

pub fn emit(progress: Progress) {
    let sink = SINK.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(sink) = sink {
        sink(progress);
    }
}

// ---------- Anhalten ----------

/// Bittet den laufenden Abgleich, nach der aktuellen Datei bzw. sofort im Datenstrom anzuhalten.
pub fn request_cancel() {
    if !CANCEL.swap(true, Ordering::SeqCst) {
        tracing::info!(target: crate::logging::USER_TARGET, "Anhalten angefordert");
    }
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}

/// Zu Beginn eines Laufs.
pub fn reset_cancel() {
    CANCEL.store(false, Ordering::SeqCst);
}

/// Ist dieser Fehler nur die Folge von „Anhalten“?
pub fn is_cancel(error: &anyhow::Error) -> bool {
    error.chain().any(|c| c.to_string() == CANCELLED)
}

// ---------- Phasen und Gesamtstand ----------

pub fn phase(phase: Phase, done: usize, total: usize) {
    if done == 0 || phase == Phase::Done {
        tracing::info!("Abschnitt: {}{}", phase.label(), if total > 0 { format!(" ({total})") } else { String::new() });
    }
    emit(Progress::Phase { phase, done, total });
}

/// Beginn der Übertragungen mit Gesamtzahl und -größe.
pub fn totals_start(files: usize, bytes: u64) {
    *TOTALS.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Totals { files_total: files, bytes_total: bytes, start: Some(Instant::now()), ..Default::default() });
    tracing::info!("Zu übertragen: {files} Dateien, {}", crate::logging::human_bytes(bytes));
    emit_overall(true);
}

/// Eine Datei beginnt (Nummer `index` von `count`).
pub fn file_start(index: usize, count: usize, collection: &str, title: &str, direction: Direction, size: u64) {
    if let Some(t) = TOTALS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        t.current_size = size;
        t.current_done = 0;
    }
    emit(Progress::File { index, count, collection: collection.into(), title: title.into(), direction, size });
}

/// Eine Datei ist fertig (mit oder ohne Fehler).
pub fn file_done(collection: &str, title: &str, error: Option<String>) {
    if let Some(t) = TOTALS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        t.files_done += 1;
        t.bytes_finished += t.current_size;
        t.current_size = 0;
        t.current_done = 0;
    }
    emit(Progress::FileDone { collection: collection.into(), title: title.into(), error });
    emit_overall(true);
}

pub fn totals_end() {
    emit_overall(true);
    *TOTALS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Geschätzte Restzeit: Durchschnitt seit Beginn, erst nach 10 s und etwas Fortschritt.
pub fn eta(bytes_done: u64, bytes_total: u64, elapsed: Duration) -> Option<Duration> {
    if elapsed < Duration::from_secs(10) || bytes_done == 0 || bytes_total <= bytes_done {
        return None;
    }
    let rate = bytes_done as f64 / elapsed.as_secs_f64();
    Some(Duration::from_secs_f64((bytes_total - bytes_done) as f64 / rate))
}

fn emit_overall(force_log: bool) {
    let report = {
        let mut guard = TOTALS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(t) = guard.as_mut() else { return };
        let bytes_done = (t.bytes_finished + t.current_done.min(t.current_size)).min(t.bytes_total);
        let elapsed = t.start.map_or(Duration::ZERO, |s| s.elapsed());
        let eta = eta(bytes_done, t.bytes_total, elapsed);
        let log_due = t.last_log.is_none_or(|l| l.elapsed() >= LOG_EVERY);
        if log_due && (force_log || t.last_log.is_some()) {
            t.last_log = Some(Instant::now());
            tracing::info!(
                "Fortschritt: {} von {} Dateien, {} von {}{}",
                t.files_done,
                t.files_total,
                crate::logging::human_bytes(bytes_done),
                crate::logging::human_bytes(t.bytes_total),
                eta.map(|d| format!(", noch etwa {}", crate::logging::human_duration(d))).unwrap_or_default()
            );
        }
        Progress::Overall { files_done: t.files_done, files_total: t.files_total, bytes_done, bytes_total: t.bytes_total, eta }
    };
    emit(report);
}

// ---------- Bytes der laufenden Datei ----------

/// Beginnt eine Übertragung mit `total` Bytes (ein neuer Versuch beginnt wieder bei 0).
pub fn transfer_start(direction: Direction, total: u64) {
    {
        let mut t = TRANSFER.lock().unwrap_or_else(|e| e.into_inner());
        *t = Transfer { direction, done: 0, total, last: Some(Instant::now()) };
    }
    if let Some(t) = TOTALS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        t.current_done = 0;
    }
    emit(Progress::Bytes { direction, done: 0, total });
}

/// `n` weitere Bytes übertragen; gemeldet wird gedrosselt und immer am Ende.
pub fn transfer_add(n: u64) {
    let report = {
        let mut t = TRANSFER.lock().unwrap_or_else(|e| e.into_inner());
        t.done += n;
        let due = t.last.is_none_or(|l| l.elapsed() >= EVERY) || t.done >= t.total;
        if due {
            t.last = Some(Instant::now());
            Some(Progress::Bytes { direction: t.direction, done: t.done.min(t.total), total: t.total })
        } else {
            None
        }
    };
    if let Some(t) = TOTALS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        t.current_done += n;
    }
    if let Some(p) = report {
        emit(p);
        emit_overall(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eta_only_after_measuring() {
        assert_eq!(eta(100, 1000, Duration::from_secs(5)), None);
        assert_eq!(eta(0, 1000, Duration::from_secs(20)), None);
        assert_eq!(eta(1000, 1000, Duration::from_secs(20)), None);
        // 100 Bytes in 10 s → 10 B/s; 900 übrig → 90 s.
        assert_eq!(eta(100, 1000, Duration::from_secs(10)), Some(Duration::from_secs(90)));
    }

    #[test]
    fn cancel_is_recognised_in_chain() {
        let error = anyhow::anyhow!(CANCELLED).context("Download fehlgeschlagen");
        assert!(is_cancel(&error));
        assert!(!is_cancel(&anyhow::anyhow!("anders")));
    }
}
