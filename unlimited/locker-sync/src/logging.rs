//! Anwendungs-Log (LOG-PLAN.md, Teil 1): eine Textdatei pro Tag unter
//! `~/.local/state/ente-locker-sync/logs/`, damit eine zugeschickte Logdatei reicht, um einen
//! Fehler zu verstehen. Fenster, Kommandozeile und später der Dienst schreiben in dieselbe Datei;
//! jede Zeile trägt Programm und Lauf-ID.
//!
//! - Format: `2026-12-21T07:31:05.123Z INFO  gui 7f3a91c2 [span] ziel: Text feld=wert`, UTC.
//! - Stufe INFO; „ausführlich“ (DEBUG) über `LOCKER_SYNC_LOG=debug` oder `set_verbose`.
//! - Flugschreiber: die letzten DEBUG-Zeilen liegen im Speicher und werden vor einem ERROR
//!   ins Log geschrieben („Vorgeschichte“).
//! - Jede Zeile läuft durch `redact` (letzte Verteidigung gegen Geheimnisse).
//! - Aufräumen beim Start: älter als 30 Tage weg, alles zusammen höchstens 200 MB.

use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use regex::Regex;
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::{
    Layer,
    filter::filter_fn,
    fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields, MakeWriter, format::Writer},
    layer::SubscriberExt,
    registry::LookupSpan,
};

/// Größe, ab der eine Tagesdatei in `….2.log` weitergeht.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// Logdateien älter als das werden beim Start gelöscht.
pub const KEEP_DAYS: u64 = 30;
/// Alle Logdateien zusammen höchstens so groß.
pub const MAX_TOTAL_BYTES: u64 = 200 * 1024 * 1024;
/// So viele DEBUG-Zeilen hält der Flugschreiber.
pub const RING_LINES: usize = 2000;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = env!("LOCKER_SYNC_COMMIT");
pub const DIRTY: &str = env!("LOCKER_SYNC_DIRTY");
const BUILD_SECS: &str = env!("LOCKER_SYNC_BUILD_SECS");
const RUSTC: &str = env!("LOCKER_SYNC_RUSTC");
const PROFILE: &str = env!("LOCKER_SYNC_PROFILE");

/// Kurze Versionszeile für `--version` und das Fenster, z. B. `0.1.0 (Commit 1a2b3c4d5e)`;
/// bei einem Bau mit ungespeicherten Änderungen `0.1.0 (Commit 1a2b3c4d5e, geändert)`.
pub fn version_line() -> String {
    let changed = if DIRTY == "ja" { ", geändert" } else { "" };
    format!("{VERSION} (Commit {COMMIT}{changed})")
}

/// Ziel für Sätze, die auch die Person im Fenster/auf der Konsole liest.
pub const USER_TARGET: &str = "ente_locker_sync::nutzer";

// ---------------------------------------------------------------------------------------------
// Geheimnisse

/// Hält einen geheimen Wert. `Debug` und `Display` zeigen nie den Inhalt, nur `[geheim]`.
#[derive(Clone, Default)]
pub struct Geheim<T>(T);

impl<T> Geheim<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
    /// Der eigentliche Wert; nur dort benutzen, wo er gebraucht wird (nie formatieren).
    pub fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> std::fmt::Debug for Geheim<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[geheim]")
    }
}

impl<T> std::fmt::Display for Geheim<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[geheim]")
    }
}

/// E-Mail für das Log: erster Buchstabe, Länge, Domain (`m…(9)@example.org`).
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first: String = local.chars().take(1).collect();
            format!("{first}…({})@{domain}", local.chars().count())
        }
        None => format!("…({})", email.chars().count()),
    }
}

fn home() -> &'static str {
    static HOME: OnceLock<String> = OnceLock::new();
    HOME.get_or_init(|| {
        dirs::home_dir()
            .map(|h| h.to_string_lossy().trim_end_matches('/').to_owned())
            .filter(|h| h.len() > 1)
            .unwrap_or_default()
    })
}

/// Pfad mit `~` statt Home-Ordner.
pub fn tilde(path: impl AsRef<Path>) -> String {
    let text = path.as_ref().to_string_lossy().into_owned();
    tilde_in(&text, home())
}

fn tilde_in(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_owned();
    }
    // Nur ganze Pfadteile ersetzen: `/home/mama/x` → `~/x`, nicht `/home/mamaX`.
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(home) {
        let after = &rest[pos + home.len()..];
        out.push_str(&rest[..pos]);
        if after.is_empty() || after.starts_with('/') || after.starts_with(['"', ' ', ')', '\'', ',']) {
            out.push('~');
        } else {
            out.push_str(home);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------------------------------
// Redaktion (letzte Verteidigung)

static REDACTIONS: AtomicUsize = AtomicUsize::new(0);

struct Patterns {
    url_query: Regex,
    named: Regex,
    long_token: Regex,
    words: Regex,
    email: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        url_query: Regex::new(r#"(https?://[^\s?"'<>]+)\?[^\s"'<>]+"#).unwrap(),
        named: Regex::new(
            r#"(?i)\b(x-amz-[a-z-]+|signature|token|x-auth-token|authorization|password|passwort|secret|recovery_?key|master_?key)(\s*[=:]\s*)("[^"]*"|[^\s,;&]+)"#,
        )
        .unwrap(),
        long_token: Regex::new(r"[A-Za-z0-9+/_=-]{32,}").unwrap(),
        words: Regex::new(r"\b(?:[a-z]{3,8} ){11,}[a-z]{3,8}\b").unwrap(),
        email: Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+").unwrap(),
    })
}

/// Shannon-Entropie in Bit pro Zeichen.
fn entropy(text: &str) -> f64 {
    let mut counts = [0u32; 256];
    for b in text.bytes() {
        counts[b as usize] += 1;
    }
    let n = text.len() as f64;
    counts.iter().filter(|c| **c > 0).map(|c| f64::from(*c) / n).map(|p| -p * p.log2()).sum()
}

fn looks_random(text: &str) -> bool {
    let has = |f: fn(&char) -> bool| text.chars().any(|c| f(&c));
    entropy(text) >= 4.5 && has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase) && has(char::is_ascii_digit)
}

/// Entfernt, was nach Geheimnis aussieht, und ersetzt den Home-Ordner durch `~`.
/// Gibt die bereinigte Zeile und die Zahl der Ersetzungen zurück (ohne `~`).
pub fn redact(line: &str) -> (String, usize) {
    let p = patterns();
    let mut hits = 0;
    let text = p.url_query.replace_all(line, |c: &regex::Captures| {
        hits += 1;
        format!("{}?[entfernt]", &c[1])
    });
    let text = p.named.replace_all(&text, |c: &regex::Captures| {
        let value = &c[3];
        if value.starts_with("[") || value.starts_with("\"[") {
            return c[0].to_owned();
        }
        hits += 1;
        format!("{}{}[entfernt]", &c[1], &c[2])
    });
    let text = p.long_token.replace_all(&text, |c: &regex::Captures| {
        if looks_random(&c[0]) {
            hits += 1;
            "[entfernt:zeichenkette]".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    let text = p.words.replace_all(&text, |_: &regex::Captures| {
        hits += 1;
        "[entfernt:wörter]".to_owned()
    });
    // E-Mail-Adressen immer maskiert (Entscheidung 2); zählt nicht als Treffer.
    let text = p.email.replace_all(&text, |c: &regex::Captures| mask_email(&c[0]));
    (tilde_in(&text, home()), hits)
}

// ---------------------------------------------------------------------------------------------
// Zeit

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// `2026-12-21T07:31:05.123Z`
pub fn iso_ms(ms: i64) -> String {
    let base = crate::state::iso_from_ms(ms);
    format!("{}.{:03}Z", base.trim_end_matches('Z'), ms.rem_euclid(1000))
}

// ---------------------------------------------------------------------------------------------
// Dateien

/// Ordner der Logdateien.
pub fn log_dir() -> PathBuf {
    crate::state::state_dir().join("logs")
}

fn file_name(date: &str, part: u32) -> String {
    if part <= 1 { format!("locker-sync-{date}.log") } else { format!("locker-sync-{date}.{part}.log") }
}

/// Alle Logdateien (neueste zuletzt nach Name).
pub fn log_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("locker-sync-") && n.ends_with(".log"))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|p| sort_key(p));
    files
}

/// Sortiert `…-2026-12-21.log` vor `…-2026-12-21.2.log` vor `…-2026-12-21.10.log`.
fn sort_key(path: &Path) -> (String, u32) {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let core = name.trim_start_matches("locker-sync-").trim_end_matches(".log");
    match core.split_once('.') {
        Some((date, part)) => (date.to_owned(), part.parse().unwrap_or(0)),
        None => (core.to_owned(), 1),
    }
}

struct Current {
    date: String,
    part: u32,
    file: Option<File>,
    size: u64,
}

/// Schreibt Zeilen in die Tagesdatei; ein `write` pro Zeile, Anhängen, sofort auf Platte.
pub struct Sink {
    dir: PathBuf,
    max_bytes: u64,
    current: Mutex<Current>,
    ring: Mutex<VecDeque<String>>,
    ring_cap: usize,
    /// Fehler beim Schreiben einmal auf stderr melden, nicht bei jeder Zeile.
    complained: AtomicBool,
}

impl Sink {
    pub fn new(dir: PathBuf, max_bytes: u64, ring_cap: usize) -> Self {
        Self {
            dir,
            max_bytes,
            current: Mutex::new(Current { date: String::new(), part: 1, file: None, size: 0 }),
            ring: Mutex::new(VecDeque::new()),
            ring_cap,
            complained: AtomicBool::new(false),
        }
    }

    fn open(&self, cur: &mut Current, date: &str) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        if cur.date != date {
            // Höchsten vorhandenen Teil des Tages fortsetzen.
            cur.part = (1..)
                .take_while(|p| *p == 1 || self.dir.join(file_name(date, *p)).exists())
                .last()
                .unwrap_or(1);
            cur.date = date.to_owned();
        }
        loop {
            let path = self.dir.join(file_name(date, cur.part));
            let file = OpenOptions::new().create(true).append(true).open(&path)?;
            let size = file.metadata()?.len();
            if size >= self.max_bytes {
                cur.part += 1;
                continue;
            }
            cur.file = Some(file);
            cur.size = size;
            return Ok(());
        }
    }

    fn write_raw(&self, text: &str) {
        let date = crate::state::iso_from_ms(now_ms())[..10].to_owned();
        let mut cur = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let result = (|| -> io::Result<()> {
            if cur.file.is_none() || cur.date != date || cur.size >= self.max_bytes {
                if cur.date == date && cur.size >= self.max_bytes {
                    cur.part += 1;
                }
                cur.file = None;
                self.open(&mut cur, &date)?;
            }
            let file = cur.file.as_mut().expect("eben geöffnet");
            file.write_all(text.as_bytes())?;
            cur.size += text.len() as u64;
            Ok(())
        })();
        if let Err(error) = result
            && !self.complained.swap(true, Ordering::Relaxed)
        {
            // Letzter Ausweg, wenn das Log selbst nicht schreibbar ist.
            #[allow(clippy::print_stderr)]
            {
                eprintln!("Locker-Sync: Logdatei in {} nicht schreibbar: {error}", self.dir.display());
            }
        }
    }

    /// Eine fertige Zeile (ggf. mehrzeilig) bereinigen, Folgezeilen einrücken, schreiben.
    pub fn write_line(&self, line: &str, is_error: bool) {
        if is_error {
            self.flush_ring();
        }
        self.write_raw(&prepare(line));
    }

    fn remember(&self, line: &str) {
        if self.ring_cap == 0 {
            return;
        }
        let mut ring = self.ring.lock().unwrap_or_else(|e| e.into_inner());
        if ring.len() >= self.ring_cap {
            ring.pop_front();
        }
        ring.push_back(prepare(line));
    }

    fn flush_ring(&self) {
        let lines: Vec<String> = self.ring.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
        if lines.is_empty() {
            return;
        }
        let mut text = format!("    --- Vorgeschichte: die letzten {} ausführlichen Zeilen vor dem Fehler ---\n", lines.len());
        for line in lines {
            text.push_str("    | ");
            text.push_str(&line);
        }
        text.push_str("    --- Ende der Vorgeschichte ---\n");
        self.write_raw(&text);
    }
}

/// Bereinigen und Folgezeilen einrücken; endet immer mit `\n`.
fn prepare(line: &str) -> String {
    let (clean, hits) = redact(line.trim_end_matches('\n'));
    if hits > 0 {
        REDACTIONS.fetch_add(hits, Ordering::Relaxed);
    }
    let mut out = String::with_capacity(clean.len() + 8);
    for (i, part) in clean.split('\n').enumerate() {
        if i > 0 {
            out.push_str("\n    ");
        }
        out.push_str(part);
    }
    out.push('\n');
    out
}

/// Löscht alte Logdateien: älter als `keep`, dann die ältesten, bis alle zusammen höchstens
/// `max_total` groß sind. Dateien von `today` bleiben immer. Gibt die gelöschten zurück.
pub fn cleanup(dir: &Path, today: &str, keep: Duration, max_total: u64) -> Vec<PathBuf> {
    let now = SystemTime::now();
    let mut removed = Vec::new();
    let mut files: Vec<(PathBuf, u64)> = Vec::new();
    for path in log_files(dir) {
        let is_today = sort_key(&path).0 == today;
        let meta = fs::metadata(&path).ok();
        let old = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > keep);
        if old && !is_today && fs::remove_file(&path).is_ok() {
            removed.push(path);
            continue;
        }
        files.push((path, meta.map_or(0, |m| m.len())));
    }
    let mut total: u64 = files.iter().map(|(_, s)| s).sum();
    for (path, size) in &files {
        if total <= max_total {
            break;
        }
        if sort_key(path).0 == today {
            continue;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
            removed.push(path.clone());
        }
    }
    removed
}

// ---------------------------------------------------------------------------------------------
// tracing-Anbindung

static VERBOSE: AtomicBool = AtomicBool::new(false);
static SINK: OnceLock<Arc<Sink>> = OnceLock::new();
static RUN: OnceLock<String> = OnceLock::new();
static PROGRAM: OnceLock<&'static str> = OnceLock::new();
static ERRORS: AtomicU64 = AtomicU64::new(0);
static LAST_PANIC: Mutex<Option<String>> = Mutex::new(None);

/// Fehlernummer des letzten Absturzes (Panic) in diesem Prozess, für die Meldung im Fenster.
pub fn take_last_panic() -> Option<String> {
    LAST_PANIC.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Lauf-ID dieses Prozesses (8 Hex-Zeichen).
pub fn run_id() -> &'static str {
    RUN.get_or_init(|| hex::encode(ente_core::crypto::random_bytes(4)))
}

/// Neue Fehlernummer, z. B. `F-7f3a-0003`.
pub fn next_error_id() -> String {
    let n = ERRORS.fetch_add(1, Ordering::Relaxed) + 1;
    format!("F-{}-{n:04}", &run_id()[..4])
}

/// Ausführlich protokollieren (DEBUG) an/aus.
pub fn set_verbose(on: bool) {
    let before = VERBOSE.swap(on, Ordering::Relaxed);
    if before != on {
        tracing::info!("ausführliches Protokoll: {}", if on { "an" } else { "aus" });
    }
}

pub fn verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

fn is_ours(target: &str) -> bool {
    target.starts_with("ente_")
}

fn file_enabled(meta: &Metadata<'_>) -> bool {
    let level = *meta.level();
    if is_ours(meta.target()) {
        level <= if verbose() { Level::DEBUG } else { Level::INFO }
    } else {
        level <= Level::WARN
    }
}

fn ring_enabled(meta: &Metadata<'_>) -> bool {
    !verbose() && *meta.level() == Level::DEBUG && is_ours(meta.target())
}

struct LineFormat {
    program: &'static str,
}

impl<S, N> FormatEvent<S, N> for LineFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(&self, ctx: &FmtContext<'_, S, N>, mut writer: Writer<'_>, event: &Event<'_>) -> std::fmt::Result {
        let meta = event.metadata();
        write!(writer, "{} {:<5} {} {} ", iso_ms(now_ms()), meta.level(), self.program, run_id())?;
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                write!(writer, "[{}", span.name())?;
                let ext = span.extensions();
                if let Some(fields) = ext.get::<FormattedFields<N>>()
                    && !fields.is_empty()
                {
                    write!(writer, " {fields}")?;
                }
                write!(writer, "] ")?;
            }
        }
        let target = meta.target().trim_start_matches("ente_locker_sync::");
        write!(writer, "{target}: ")?;
        ctx.field_format().format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Ring,
}

struct Make {
    sink: Arc<Sink>,
    kind: Kind,
}

struct LineWriter<'a> {
    sink: &'a Sink,
    kind: Kind,
    error: bool,
    buf: Vec<u8>,
}

impl Write for LineWriter<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for LineWriter<'_> {
    fn drop(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        let line = String::from_utf8_lossy(&self.buf);
        match self.kind {
            Kind::File => self.sink.write_line(&line, self.error),
            Kind::Ring => self.sink.remember(&line),
        }
    }
}

impl<'a> MakeWriter<'a> for Make {
    type Writer = LineWriter<'a>;
    fn make_writer(&'a self) -> Self::Writer {
        LineWriter { sink: &self.sink, kind: self.kind, error: false, buf: Vec::new() }
    }
    fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Self::Writer {
        LineWriter { sink: &self.sink, kind: self.kind, error: *meta.level() == Level::ERROR, buf: Vec::new() }
    }
}

/// Hält den Lauf offen; beim Ende (Drop) wird die Endzeile geschrieben und die Lauf-Marke entfernt.
pub struct Guard {
    start: Instant,
    marker: Option<PathBuf>,
}

static END_REASON: Mutex<Option<String>> = Mutex::new(None);

/// Grund für die Endzeile (z. B. „Fenster geschlossen“, „Strg+C“).
pub fn set_end_reason(reason: impl Into<String>) {
    *END_REASON.lock().unwrap_or_else(|e| e.into_inner()) = Some(reason.into());
}

impl Drop for Guard {
    fn drop(&mut self) {
        let reason = END_REASON.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| "Ende".into());
        tracing::info!(
            "=== Locker-Sync endet ===  lauf={} grund={reason:?} dauer={} fehler={} redaktionen={}",
            run_id(),
            human_duration(self.start.elapsed()),
            ERRORS.load(Ordering::Relaxed),
            REDACTIONS.load(Ordering::Relaxed)
        );
        if let Some(marker) = &self.marker
            && let Err(error) = fs::remove_file(marker)
        {
            tracing::warn!("Lauf-Marke {} nicht entfernbar: {error}", tilde(marker));
        }
    }
}

pub fn human_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{} h {} min", s / 3600, s / 60 % 60)
    } else if s >= 60 {
        format!("{} min {} s", s / 60, s % 60)
    } else {
        format!("{:.1} s", d.as_secs_f64())
    }
}

/// Startet das Log. Als Erstes in `main` aufrufen, bevor weitere Threads laufen
/// (setzt `RUST_LIB_BACKTRACE`, damit Fehler einen Backtrace mitbringen).
pub fn init(program: &'static str) -> Guard {
    if std::env::var_os("RUST_LIB_BACKTRACE").is_none() {
        // SAFETY: wird als Erstes in `main` aufgerufen, bevor andere Threads existieren.
        unsafe { std::env::set_var("RUST_LIB_BACKTRACE", "1") };
    }
    // Bei einem zweiten `init` (nur in Tests denkbar) bleibt der erste Wert.
    PROGRAM.set(program).ok();
    let dir = log_dir();
    let sink = Arc::new(Sink::new(dir.clone(), MAX_FILE_BYTES, RING_LINES));
    SINK.set(sink.clone()).ok();
    if let Ok(level) = std::env::var("LOCKER_SYNC_LOG") {
        VERBOSE.store(matches!(level.to_lowercase().as_str(), "debug" | "trace" | "ausfuehrlich"), Ordering::Relaxed);
    }

    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .event_format(LineFormat { program })
        .with_writer(Make { sink: sink.clone(), kind: Kind::File })
        .with_filter(filter_fn(file_enabled));
    let ring_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .event_format(LineFormat { program })
        .with_writer(Make { sink: sink.clone(), kind: Kind::Ring })
        .with_filter(filter_fn(ring_enabled));
    let subscriber = tracing_subscriber::registry().with(file_layer).with(ring_layer);
    let installed = tracing::subscriber::set_global_default(subscriber).is_ok();
    if installed {
        // Meldungen der Ente-Crates (`log`) mitnehmen.
        if let Err(error) = tracing_log::LogTracer::init_with_filter(log::LevelFilter::Debug) {
            tracing::warn!("Meldungen der Ente-Crates werden nicht protokolliert: {error}");
        }
    }
    install_panic_hook();

    let today = crate::state::iso_from_ms(now_ms())[..10].to_owned();
    let removed = cleanup(&dir, &today, Duration::from_secs(KEEP_DAYS * 86_400), MAX_TOTAL_BYTES);
    let (marker, crashed) = markers(&dir, program);

    tracing::info!("=== Locker-Sync startet ===  lauf={} programm={program} pid={}", run_id(), std::process::id());
    for (key, value) in system_info() {
        tracing::info!("{key}: {value}");
    }
    for note in crashed {
        tracing::warn!("{note}");
    }
    if !removed.is_empty() {
        tracing::info!("{} alte Logdateien gelöscht", removed.len());
    }
    if verbose() {
        tracing::info!("ausführliches Protokoll ist an (LOCKER_SYNC_LOG)");
    }
    Guard { start: Instant::now(), marker }
}

/// Legt die Marke dieses Laufs an und meldet Marken früherer Läufe, deren Prozess nicht mehr
/// lebt (Absturz, kill, Strom weg).
fn markers(dir: &Path, program: &str) -> (Option<PathBuf>, Vec<String>) {
    let mut notes = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("laeuft-") && name.ends_with(".marke")) {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_default();
            let pid = text.lines().find_map(|l| l.strip_prefix("pid=")).and_then(|p| p.parse::<u32>().ok());
            let alive = pid.is_some_and(|p| Path::new(&format!("/proc/{p}")).exists());
            if alive {
                continue;
            }
            let run = name.trim_start_matches("laeuft-").trim_end_matches(".marke");
            let info = text.lines().filter(|l| !l.starts_with("pid=")).collect::<Vec<_>>().join(" ");
            notes.push(format!(
                "vorheriger Lauf {run} endete unerwartet (kein Abschlusseintrag; {info}). Mögliche Ursachen: Absturz, \
                 Prozess beendet, Rechner aus."
            ));
            if let Err(error) = fs::remove_file(&path) {
                notes.push(format!("alte Lauf-Marke {} nicht entfernbar: {error}", tilde(&path)));
            }
        }
    }
    let marker = dir.join(format!("laeuft-{}.marke", run_id()));
    let content = format!("pid={}\nprogramm={program}\nstart={}\n", std::process::id(), iso_ms(now_ms()));
    match fs::create_dir_all(dir).and_then(|_| fs::write(&marker, content)) {
        Ok(()) => (Some(marker), notes),
        Err(error) => {
            notes.push(format!("Lauf-Marke nicht anlegbar: {error}"));
            (None, notes)
        }
    }
}

fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unbenannt").to_owned();
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(unbekannt)".into());
        let id = next_error_id();
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(fehler = %id, "Absturz (Panic) im Thread {name:?} bei {location}: {payload}\nbacktrace:\n{backtrace}");
        *LAST_PANIC.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
        default(info);
    }));
}

// ---------------------------------------------------------------------------------------------
// Fehler

/// Ursachenkette eines Fehlers, eine Zeile je Ursache, mit Zusatzwissen (Server-Meldung,
/// Netzwerkart, Dateisystem-Fehler). Gleiche aufeinanderfolgende Zeilen werden zusammengefasst.
pub fn describe(error: &anyhow::Error) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for cause in error.chain() {
        let mut line = cause.to_string();
        if let Some(extra) = extra(cause) {
            line.push_str(&format!(" ({extra})"));
        }
        if lines.last() != Some(&line) {
            lines.push(line);
        }
    }
    lines
}

fn http_extra(e: &ente_core::http::Error) -> String {
    use ente_core::http::Error as H;
    match e {
        H::Api { status, path, code, message } => {
            format!("Server: HTTP {status} {code} bei {path}{}", message.as_deref().map(|m| format!(": {m}")).unwrap_or_default())
        }
        H::Http { status, path } => format!("Server: HTTP {status} bei {path}"),
        H::Network(_) if e.is_timeout() => "Netzwerk: Zeitüberschreitung".into(),
        H::Network(_) if e.is_connect() => "Netzwerk: keine Verbindung".into(),
        H::Network(_) => "Netzwerk".into(),
        H::Parse(_) => "Antwort des Servers nicht lesbar".into(),
        #[allow(unreachable_patterns)]
        _ => String::new(),
    }
}

fn extra(cause: &(dyn std::error::Error + 'static)) -> Option<String> {
    if let Some(e) = cause.downcast_ref::<ente_core::http::Error>() {
        return Some(http_extra(e)).filter(|s| !s.is_empty());
    }
    if let Some(e) = cause.downcast_ref::<ente_accounts::Error>() {
        return match e {
            ente_accounts::Error::Http(inner) => Some(http_extra(inner)).filter(|s| !s.is_empty()),
            other => Some(format!("Anmeldung: {}", variant_name(other))),
        };
    }
    if let Some(e) = cause.downcast_ref::<io::Error>() {
        return Some(match e.raw_os_error() {
            Some(code) => format!("Dateisystem: {:?}, OS-Fehler {code}", e.kind()),
            None => format!("Dateisystem: {:?}", e.kind()),
        });
    }
    if let Some(e) = cause.downcast_ref::<reqwest::Error>() {
        let kind = if e.is_timeout() {
            "Zeitüberschreitung"
        } else if e.is_connect() {
            "keine Verbindung"
        } else if e.is_body() {
            "Abbruch im Datenstrom"
        } else {
            "Netzwerk"
        };
        return Some(format!("Netzwerk: {kind}{}", e.status().map(|s| format!(", Status {s}")).unwrap_or_default()));
    }
    None
}

/// Name der Fehler-Variante ohne Inhalt (z. B. `IncorrectPassword`).
pub fn variant_name(error: &impl std::fmt::Debug) -> String {
    let text = format!("{error:?}");
    text.split(['(', ' ', '{']).next().unwrap_or_default().to_owned()
}

/// Schreibt einen Fehler als ERROR mit Ursachenkette und Backtrace ins Log und gibt seine
/// Fehlernummer zurück (für das Fenster: „… (Fehler F-7f3a-0003)“).
pub fn report(what: &str, error: &anyhow::Error) -> String {
    let id = next_error_id();
    let mut text = format!("{what}: {error}");
    for (i, line) in describe(error).iter().enumerate() {
        text.push_str(&format!("\nursache {}: {line}", i + 1));
    }
    let backtrace = error.backtrace();
    if backtrace.status() == std::backtrace::BacktraceStatus::Captured {
        text.push_str(&format!("\nbacktrace:\n{backtrace}"));
    }
    tracing::error!(fehler = %id, "{text}");
    id
}

// ---------------------------------------------------------------------------------------------
// System

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn os_release() -> String {
    fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                .map(|v| v.trim_matches('"').to_owned())
        })
        .unwrap_or_else(|| "unbekannt".into())
}

fn local_offset() -> String {
    // SAFETY: `localtime_r` schreibt nur in die übergebene Struktur.
    let secs = (now_ms() / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if !ok {
        return "unbekannt".into();
    }
    let off = tm.tm_gmtoff;
    format!("{}{:02}:{:02}", if off < 0 { '-' } else { '+' }, off.abs() / 3600, off.abs() / 60 % 60)
}

/// Lokale Zeit für Dateinamen, z. B. `2026-12-21-0731`.
pub fn local_stamp() -> String {
    let secs = (now_ms() / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `localtime_r` schreibt nur in die übergebene Struktur.
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if !ok {
        return crate::state::today();
    }
    format!("{:04}-{:02}-{:02}-{:02}{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// Freier Platz in Bytes auf dem Dateisystem von `path`.
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: gültiger C-String, `st` ist eine passende Struktur.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    (rc == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

pub fn human_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} B")
    }
}

/// Angaben für den Kopf des Logs und den Fehlerbericht (ohne Geheimnisse).
pub fn system_info() -> Vec<(String, String)> {
    let build = BUILD_SECS.parse::<i64>().map(|s| crate::state::iso_from_ms(s * 1000)).unwrap_or_default();
    let env = |k: &str| std::env::var(k).unwrap_or_else(|_| "–".into());
    let mem = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("MemTotal:")).map(|v| v.trim().to_owned()))
        .unwrap_or_else(|| "unbekannt".into());
    let free = |p: &Path| free_bytes(p).map_or("unbekannt".into(), human_bytes);
    let home_path = dirs::home_dir().unwrap_or_default();
    let state = crate::state::state_dir();
    let zone = read_trim("/etc/timezone")
        .or_else(|| fs::read_link("/etc/localtime").ok().map(|p| p.to_string_lossy().replace("/usr/share/zoneinfo/", "")))
        .unwrap_or_else(|| "unbekannt".into());
    vec![
        (
            "version".into(),
            format!("{VERSION} commit={COMMIT} (geändert: {DIRTY}) gebaut={build} profil={PROFILE} {RUSTC}"),
        ),
        (
            "system".into(),
            format!(
                "{} kernel={} desktop={} sitzung={} sprache={} zeitzone={zone} ({})",
                os_release(),
                read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "unbekannt".into()),
                env("XDG_CURRENT_DESKTOP"),
                env("XDG_SESSION_TYPE"),
                env("LANG"),
                local_offset()
            ),
        ),
        (
            "rechner".into(),
            format!(
                "cpu={} speicher={mem} frei_home={} frei_state={}",
                std::thread::available_parallelism().map_or(0, |n| n.get()),
                free(&home_path),
                free(state.parent().unwrap_or(&state))
            ),
        ),
        (
            "pfade".into(),
            format!(
                "config={} state={} daten={} log={}",
                crate::settings::config_dir().map(tilde).unwrap_or_else(|e| format!("fehlt ({e})")),
                tilde(&state),
                tilde(crate::state::data_dir()),
                tilde(log_dir())
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_removes_secrets() {
        let url = "Fehler bei https://s3.example.com/b/obj?X-Amz-Algorithm=AWS4&X-Amz-Signature=abcdef0123 Ende";
        let (out, hits) = redact(url);
        assert!(!out.contains("X-Amz-Signature=abc"), "{out}");
        assert!(out.contains("https://s3.example.com/b/obj?[entfernt]"));
        assert!(hits >= 1);

        let (out, _) = redact("X-Auth-Token: KANARIE-TOKEN-abc123 und password=geheim123");
        assert!(!out.contains("KANARIE") && !out.contains("geheim123"), "{out}");

        let token = "aB3dE5fG7hJ9kL1mN3pQ5rS7tU9vW1xY3zA5bC7dE9f";
        let (out, _) = redact(&format!("auth {token} ende"));
        assert!(!out.contains(token), "{out}");

        let words = "abandon ability able about above absent absorb abstract absurd abuse access accident";
        let (out, _) = redact(&format!("schlüssel: {words}"));
        assert!(!out.contains("abandon ability"), "{out}");

        let (out, hits) = redact("Konto mama.musterfrau@example.org hinzugefügt");
        assert_eq!(out, "Konto m…(15)@example.org hinzugefügt");
        assert_eq!(hits, 0);
    }

    #[test]
    fn redact_keeps_normal_text() {
        for line in [
            "hochgeladen tag=\"Familie/Archiv\" datei=\"Rechnung_2024_Stadtwerke_Muenchen_Abschlag_Januar.pdf\"",
            "sha256=9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "passwort=[geheim] code=[geheim]",
            "http GET api /files/download/v3/{id} status=200 dauer=184ms",
            "Der Ordner ist nicht erreichbar und wird beim nächsten Start erneut geprüft",
        ] {
            let (out, hits) = redact(line);
            assert_eq!(out, line);
            assert_eq!(hits, 0, "{line}");
        }
    }

    #[test]
    fn tilde_replaces_whole_home_only() {
        assert_eq!(tilde_in("/home/mama/Dokumente/x", "/home/mama"), "~/Dokumente/x");
        assert_eq!(tilde_in("pfad=\"/home/mama\" ende", "/home/mama"), "pfad=\"~\" ende");
        assert_eq!(tilde_in("/home/mamaX/y", "/home/mama"), "/home/mamaX/y");
    }

    #[test]
    fn email_is_masked() {
        assert_eq!(mask_email("mama@example.org"), "m…(4)@example.org");
        assert_eq!(mask_email("x"), "…(1)");
        assert_eq!(mask_email("@d.de"), "…(0)@d.de");
    }

    #[test]
    fn secrets_never_print() {
        let g = Geheim::new("KANARIE-PASSWORT".to_owned());
        assert_eq!(format!("{g:?} {g}"), "[geheim] [geheim]");
        assert_eq!(g.expose(), "KANARIE-PASSWORT");
    }

    #[test]
    fn sink_writes_rotates_and_indents() {
        let dir = tempfile::tempdir().unwrap();
        let sink = Sink::new(dir.path().to_path_buf(), 200, 3);
        sink.write_line("erste Zeile\nursache 1: x", false);
        for i in 0..10 {
            sink.write_line(&format!("zeile {i} mit etwas mehr Text, damit die Grenze erreicht wird"), false);
        }
        let files = log_files(dir.path());
        assert!(files.len() >= 2, "{files:?}");
        let first = fs::read_to_string(&files[0]).unwrap();
        assert!(first.starts_with("erste Zeile\n    ursache 1: x\n"), "{first}");
        for f in &files {
            assert!(fs::metadata(f).unwrap().len() <= 200 + 80);
        }
    }

    #[test]
    fn ring_is_written_before_error() {
        let dir = tempfile::tempdir().unwrap();
        let sink = Sink::new(dir.path().to_path_buf(), MAX_FILE_BYTES, 3);
        for i in 0..5 {
            sink.remember(&format!("debug {i}"));
        }
        sink.write_line("info", false);
        sink.write_line("ERROR kaputt", true);
        let text = fs::read_to_string(&log_files(dir.path())[0]).unwrap();
        assert!(!text.contains("debug 1"));
        let pos = |s: &str| text.find(s).unwrap();
        assert!(pos("debug 2") < pos("debug 4") && pos("debug 4") < pos("ERROR kaputt"), "{text}");
        assert!(pos("info") < pos("Vorgeschichte"));
        // Danach ist der Ring leer.
        sink.write_line("ERROR zweiter", true);
        assert_eq!(fs::read_to_string(&log_files(dir.path())[0]).unwrap().matches("Vorgeschichte:").count(), 1);
    }

    #[test]
    fn concurrent_lines_stay_whole() {
        let dir = tempfile::tempdir().unwrap();
        let sink = Arc::new(Sink::new(dir.path().to_path_buf(), MAX_FILE_BYTES, 0));
        let handles: Vec<_> = (0..4)
            .map(|t| {
                let sink = sink.clone();
                std::thread::spawn(move || {
                    for i in 0..200 {
                        sink.write_line(&format!("thread{t} zeile{i} {}", "x".repeat(100)), false);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let text = fs::read_to_string(&log_files(dir.path())[0]).unwrap();
        assert_eq!(text.lines().count(), 800);
        assert!(text.lines().all(|l| l.starts_with("thread") && l.ends_with(&"x".repeat(100))));
    }

    #[test]
    fn cleanup_by_age_and_size() {
        let dir = tempfile::tempdir().unwrap();
        let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
        let mk = |name: &str, size: usize, time: Option<SystemTime>| {
            let p = dir.path().join(name);
            fs::write(&p, vec![b'x'; size]).unwrap();
            if let Some(t) = time {
                File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
            }
            p
        };
        let ancient = mk("locker-sync-2026-10-01.log", 10, Some(old));
        let a = mk("locker-sync-2026-12-01.log", 100, None);
        let b = mk("locker-sync-2026-12-02.log", 100, None);
        let today = mk("locker-sync-2026-12-21.log", 500, Some(old));
        let removed = cleanup(dir.path(), "2026-12-21", Duration::from_secs(30 * 86_400), 650);
        assert!(!ancient.exists());
        assert!(!a.exists(), "älteste geht zuerst, um unter 650 Bytes zu kommen");
        assert!(b.exists() && today.exists());
        assert_eq!(removed.len(), 2);
    }

    #[test]
    fn error_chain_is_described() {
        let io = io::Error::from_raw_os_error(28);
        let error = anyhow::Error::new(io).context("Datei schreiben").context("Download fehlgeschlagen");
        let lines = describe(&error);
        assert_eq!(lines.len(), 3);
        assert!(lines[2].contains("Dateisystem") && lines[2].contains("28"), "{lines:?}");
    }

    #[test]
    fn iso_has_millis() {
        assert_eq!(iso_ms(1_766_302_265_123), "2025-12-21T07:31:05.123Z");
    }
}
