//! Fenster für den Locker-Sync: links der Baum Konto → Root, rechts Konto (Name, Tag-Auswahl,
//! entfernen) oder Root (Ordner, Herunterladen, Pause, Status und Abgleich). Schlicht gehalten;
//! das Aussehen wird später besprochen.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender},
    time::Duration,
};

use eframe::egui;
use ente_locker_sync::{
    daemon::{self, Health},
    engine::{Preview, Row, State},
    local::{self, Key},
    logging::{self, Geheim},
    progress::{self, Direction, Phase, Progress},
    report,
    settings::{self, DEFAULT_SERVER, Settings, TagMode, TagSelection},
    worker::{self, AccountId, Cmd, Event, PreviewReason},
};

#[derive(PartialEq, Clone, Copy)]
enum LoginStep {
    Server,
    Code,
    Totp,
    Password,
}

#[derive(PartialEq, Clone)]
enum Selected {
    Nothing,
    Account(AccountId),
    Root(AccountId),
    Login,
}

/// Anmeldung (neues Konto oder Neuanmeldung eines vorhandenen).
struct LoginForm {
    step: LoginStep,
    server: String,
    email: String,
    code: String,
    password: String,
    /// Neuanmeldung dieses Kontos; `None` = neues Konto.
    account: Option<AccountId>,
}

/// Statusliste eines Roots mit Filter; Filter und Zählung nur bei Änderung neu berechnet.
#[derive(Default)]
struct View {
    rows: Vec<Row>,
    /// Zeitpunkt des angezeigten Stands (ISO, UTC) und ob er aus der Statusdatei kommt.
    checked: String,
    from_file: bool,
    filter: Option<State>,
    search: String,
    view: Vec<usize>,
    counts: [usize; State::ORDER.len()],
    dirty: bool,
    /// Datei, die gerade übertragen wird.
    current: Option<Current>,
    /// Abschnitt des laufenden Abgleichs (Phase, erledigt, gesamt).
    phase: Option<(Phase, usize, usize)>,
    /// Gesamtstand der Übertragung.
    overall: Option<Overall>,
}

#[derive(Clone, Copy)]
struct Overall {
    files_done: usize,
    files_total: usize,
    bytes_done: u64,
    bytes_total: u64,
    eta: Option<Duration>,
}

impl Overall {
    fn fraction(&self) -> f32 {
        if self.bytes_total > 0 {
            (self.bytes_done as f32 / self.bytes_total as f32).clamp(0.0, 1.0)
        } else if self.files_total > 0 {
            self.files_done as f32 / self.files_total as f32
        } else {
            0.0
        }
    }

    fn text(&self) -> String {
        format!(
            "gesamt: {} von {} Dateien, {} von {}{}",
            self.files_done,
            self.files_total,
            size(self.bytes_done),
            size(self.bytes_total),
            self.eta.map(|d| format!(", noch etwa {}", logging::human_duration(d))).unwrap_or_default()
        )
    }
}

/// Dialog „Fehlerbericht speichern“.
#[derive(Default)]
struct ReportDialog {
    hide_names: bool,
    note: String,
    /// Läuft gerade; Ergebnis kommt über den Kanal.
    running: Option<Receiver<Result<report::Report, String>>>,
    done: Option<Result<report::Report, String>>,
}

/// Was im Kontextmenü einer Zeile gewählt wurde.
enum RowAction {
    Open(PathBuf),
    Done { collection: String, title: String },
}

struct Current {
    index: usize,
    count: usize,
    collection: String,
    title: String,
    direction: Direction,
    done: u64,
    total: u64,
}

impl Current {
    fn fraction(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.done as f32 / self.total as f32).clamp(0.0, 1.0) }
    }
}

struct App {
    cmd: Sender<Cmd>,
    events: Receiver<Event>,
    settings: Settings,
    loaded: bool,
    signed_in: HashSet<AccountId>,
    selected: Selected,
    login: LoginForm,
    views: HashMap<AccountId, View>,
    /// Bearbeitete Felder des gewählten Kontos (erst beim Übernehmen gesendet).
    name_edit: (AccountId, String),
    root_edit: (AccountId, String),
    tags_edit: Option<(AccountId, TagSelection)>,
    confirm_remove: Option<AccountId>,
    log: Vec<String>,
    message: Option<String>,
    busy: bool,
    /// Vorschau, die bestätigt werden soll.
    preview: Option<(AccountId, Preview, PreviewReason)>,
    /// Konflikt-Kopien des letzten Laufs je Konto (für den Hinweis).
    new_conflicts: HashMap<AccountId, Vec<String>>,
    report: Option<ReportDialog>,
    cancel_requested: bool,
    /// Beim Schließen während eines Abgleichs nachfragen.
    close_ask: bool,
    close_confirmed: bool,
    background: Background,
}

/// Stand des Hintergrunddienstes (aus `dienst.json`, alle 3 s gelesen).
#[derive(Default)]
struct Background {
    autostart: bool,
    paused: bool,
    pid: Option<u32>,
    report: Option<daemon::Report>,
    checked: Option<std::time::Instant>,
    /// Zuletzt gesehene Laufzahl je Konto: ändert sie sich, wird die Statusliste neu geladen.
    runs: HashMap<AccountId, u64>,
}

const RED: egui::Color32 = egui::Color32::from_rgb(200, 60, 60);
const ORANGE: egui::Color32 = egui::Color32::from_rgb(200, 130, 40);

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let (cmd, events) = worker::spawn(move || ctx.request_repaint());
        if cmd.send(Cmd::Init).is_err() {
            tracing::error!("Arbeiter ließ sich nicht starten");
        }
        Self {
            cmd,
            events,
            settings: Settings::default(),
            loaded: false,
            signed_in: HashSet::new(),
            selected: Selected::Nothing,
            login: LoginForm {
                step: LoginStep::Server,
                server: DEFAULT_SERVER.into(),
                email: String::new(),
                code: String::new(),
                password: String::new(),
                account: None,
            },
            views: HashMap::new(),
            name_edit: Default::default(),
            root_edit: Default::default(),
            tags_edit: None,
            confirm_remove: None,
            log: Vec::new(),
            message: None,
            busy: false,
            preview: None,
            new_conflicts: HashMap::new(),
            report: None,
            cancel_requested: false,
            close_ask: false,
            close_confirmed: false,
            background: Background::default(),
        }
    }

    /// `dienst.json`, Autostart und Pause neu lesen; frisch abgeglichene Konten neu laden.
    fn check_background(&mut self, ctx: &egui::Context) {
        let due = self.background.checked.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(3));
        ctx.request_repaint_after(std::time::Duration::from_secs(3));
        if !due {
            return;
        }
        let bg = &mut self.background;
        bg.checked = Some(std::time::Instant::now());
        bg.autostart = daemon::autostart_enabled();
        bg.paused = daemon::is_paused();
        bg.pid = daemon::running_pid();
        bg.report = daemon::read_report();
        let mut reload = Vec::new();
        if let Some(report) = &bg.report {
            for a in &report.accounts {
                let before = bg.runs.insert(a.id.clone(), a.runs);
                if before.is_some_and(|b| b != a.runs) {
                    reload.push(a.id.clone());
                }
            }
        }
        if !self.busy {
            for id in reload {
                if self.signed_in.contains(&id) {
                    self.send(Cmd::LoadSaved(id));
                }
            }
        }
    }

    /// Unten links: der Hintergrund-Abgleich als „Job“ mit Schalter, letztem und nächstem Lauf
    /// und Pause.
    fn job_box(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Hintergrund-Abgleich").strong());
        let mut on = self.background.autostart;
        let toggle = ui
            .checkbox(&mut on, "Im Hintergrund abgleichen")
            .on_hover_text(
                "Gleicht von selbst ab, auch ohne offenes Fenster; startet bei jeder Anmeldung. Symbol in der Leiste.",
            );
        if toggle.changed() {
            let result = if on {
                daemon::enable_autostart(&daemon::sibling_exe("ente-locker-sync")).and_then(|_| {
                    if daemon::running_pid().is_none() { daemon::start() } else { Ok(()) }
                })
            } else {
                daemon::disable_autostart().and_then(|_| daemon::stop().map(|_| ()))
            };
            if let Err(error) = result {
                self.message = Some(format!("{error:#}"));
            }
            self.background.checked = None;
        }
        let mut schedule = self.settings.schedule;
        ui.horizontal(|ui| {
            ui.label("Abgleichen:");
            egui::ComboBox::from_id_salt("takt").selected_text(schedule.label()).show_ui(ui, |ui| {
                for s in settings::Schedule::ALL {
                    ui.selectable_value(&mut schedule, s, s.label());
                }
            });
        })
        .response
        .on_hover_text(
            "Wie oft der Hintergrund ganz abgleicht (auch Änderungen auf dem Server). Lokale Änderungen \
             werden außer bei „Mitternacht“ zusätzlich nach 20 Sekunden Ruhe abgeglichen. Bei „Mitternacht“ \
             gleicht er außerdem einmal beim Start ab, falls der Rechner um 0 Uhr aus war.",
        );
        if schedule != self.settings.schedule {
            self.settings.schedule = schedule;
            self.send(Cmd::SetSchedule(schedule));
        }
        let running = self.background.pid.is_some();
        let paused = self.background.paused;
        match (&self.background.report, running) {
            (Some(r), true) => {
                let health = r.overall();
                let tip = ente_locker_sync::tray::tooltip_lines(r).join("\n");
                ui.label(egui::RichText::new(format!("Zustand: {}", health.label())).color(health_color(health)))
                    .on_hover_text(tip);
                let last = r.accounts.iter().filter_map(|a| a.last_run.as_deref()).max();
                ui.label(format!("Zuletzt: {}", last.map_or("noch nie".into(), show_time)));
                let next = if paused {
                    "pausiert".into()
                } else {
                    r.next_run.as_deref().map_or("läuft gerade oder nach Änderung".into(), show_time)
                };
                ui.label(format!("Nächster Lauf: {next}"));
            }
            (_, false) if self.background.autostart => {
                ui.colored_label(ORANGE, "Eingeschaltet, läuft aber nicht");
                if ui.button("Starten").clicked() {
                    if let Err(error) = daemon::start() {
                        self.message = Some(format!("{error:#}"));
                    }
                    self.background.checked = None;
                }
            }
            _ => {
                ui.label(egui::RichText::new("Aus: abgeglichen wird nur über die Knöpfe bei den Konten.").weak());
            }
        }
        if self.background.autostart || running {
            let mut paused = paused;
            if ui
                .checkbox(&mut paused, "Pausiert")
                .on_hover_text("Hält den Hintergrund-Abgleich an, bis Sie ihn fortsetzen (wirkt innerhalb einer Minute).")
                .changed()
            {
                if let Err(error) = daemon::set_paused(paused) {
                    self.message = Some(format!("{error:#}"));
                }
                self.background.checked = None;
            }
        }
        ui.add_space(4.0);
    }

    fn send(&self, cmd: Cmd) {
        if let Err(error) = self.cmd.send(cmd) {
            tracing::error!("Befehl nicht zustellbar, Arbeiter läuft nicht mehr: {:?}", error.0);
        }
    }

    fn start_login(&mut self, account: Option<AccountId>) {
        let known = account.as_ref().and_then(|id| self.settings.account(id));
        self.login.server = known.map_or(DEFAULT_SERVER.into(), |a| a.server.clone());
        self.login.email = known.map(|a| a.email.clone()).unwrap_or_default();
        self.login.code.clear();
        self.login.password.clear();
        self.login.step = LoginStep::Server;
        self.login.account = account;
        self.message = None;
        self.selected = Selected::Login;
    }

    fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Settings(settings) => {
                    let first = !self.loaded;
                    self.loaded = true;
                    self.settings = settings;
                    self.views.retain(|id, _| self.settings.account(id).is_some());
                    let still_there = match &self.selected {
                        Selected::Account(id) | Selected::Root(id) => self.settings.account(id).is_some(),
                        _ => true,
                    };
                    if !still_there || (first && self.selected == Selected::Nothing) {
                        self.selected = match self.settings.accounts.first() {
                            Some(a) if a.root.is_some() => Selected::Root(a.id.clone()),
                            Some(a) => Selected::Account(a.id.clone()),
                            None => Selected::Nothing,
                        };
                    }
                    if self.settings.accounts.is_empty() && first {
                        self.start_login(None);
                    }
                }
                Event::SignedIn { account, yes } => {
                    if yes {
                        self.signed_in.insert(account);
                    } else {
                        self.signed_in.remove(&account);
                    }
                }
                Event::NeedCode => {
                    self.login.step = LoginStep::Code;
                    self.login.code.clear();
                    self.message = None;
                }
                Event::NeedPassword => {
                    self.login.step = LoginStep::Password;
                    self.login.password.clear();
                    self.message = None;
                }
                Event::NeedTotp => {
                    self.login.step = LoginStep::Totp;
                    self.login.code.clear();
                    self.message = None;
                }
                Event::LoginDone(id) => {
                    self.login.password.clear();
                    self.login.code.clear();
                    self.login.step = LoginStep::Server;
                    self.message = None;
                    let has_root = self.settings.account(&id).is_some_and(|a| a.root.is_some());
                    self.selected = if has_root { Selected::Root(id) } else { Selected::Account(id) };
                }
                Event::Status { account, rows, checked, from_file } => {
                    let view = self.views.entry(account).or_default();
                    view.rows = rows;
                    view.checked = checked;
                    view.from_file = from_file;
                    view.dirty = true;
                    view.current = None;
                    view.overall = None;
                    view.phase = None;
                }
                Event::Progress { account, progress } => {
                    let view = self.views.entry(account).or_default();
                    match progress {
                        Progress::Phase { phase, done, total } => {
                            view.phase = (phase != Phase::Done).then_some((phase, done, total));
                        }
                        Progress::Overall { files_done, files_total, bytes_done, bytes_total, eta } => {
                            view.overall = Some(Overall { files_done, files_total, bytes_done, bytes_total, eta });
                        }
                        Progress::File { index, count, collection, title, direction, .. } => {
                            view.current = Some(Current { index, count, collection, title, direction, done: 0, total: 0 });
                        }
                        Progress::Bytes { direction, done, total } => {
                            if let Some(c) = &mut view.current {
                                c.direction = direction;
                                c.done = done;
                                c.total = total;
                            }
                        }
                        Progress::FileDone { collection, title, error } => {
                            if let Some(row) = view.rows.iter_mut().find(|r| r.collection == collection && r.title == title) {
                                match error {
                                    None => {
                                        row.state = State::Same;
                                        row.detail.clear();
                                    }
                                    Some(e) => {
                                        row.state = State::Error;
                                        row.detail = e;
                                    }
                                }
                                view.dirty = true;
                            }
                            if view.current.as_ref().is_some_and(|c| c.collection == collection && c.title == title) {
                                if let Some(c) = &mut view.current {
                                    c.done = c.total;
                                }
                            }
                        }
                    }
                }
                Event::Log(text) => {
                    self.log.push(text);
                    if self.log.len() > 500 {
                        self.log.remove(0);
                    }
                }
                Event::Error(text) => self.message = Some(text),
                Event::Busy(busy) => {
                    self.busy = busy;
                    if !busy {
                        self.cancel_requested = false;
                        for view in self.views.values_mut() {
                            view.current = None;
                            view.phase = None;
                            view.overall = None;
                        }
                    }
                }
                Event::Preview { account, preview, reason } => self.preview = Some((account, preview, reason)),
                Event::SyncDone { account, conflict_copies, cancelled, .. } => {
                    if cancelled {
                        self.message = Some("Der Abgleich wurde angehalten. „Jetzt abgleichen“ macht später weiter.".into());
                    }
                    if conflict_copies.is_empty() {
                        self.new_conflicts.remove(&account);
                    } else {
                        self.new_conflicts.insert(account, conflict_copies);
                    }
                }
            }
        }
    }

    fn error_line(&mut self, ui: &mut egui::Ui) {
        if let Some(text) = &self.message {
            let mut open = false;
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(RED, text);
                open = text.contains("(Fehler ") && ui.small_button("Fehlerbericht speichern …").clicked();
            });
            if open {
                self.open_report();
            }
        }
    }

    fn open_report(&mut self) {
        if self.report.as_ref().is_none_or(|r| r.running.is_none()) {
            self.report = Some(ReportDialog::default());
        }
    }

    /// Dialog „Fehlerbericht speichern“ (LOG-PLAN.md, E4).
    fn report_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.report.as_mut() else { return };
        if let Some(rx) = &dialog.running
            && let Ok(result) = rx.try_recv()
        {
            dialog.running = None;
            dialog.done = Some(result);
        }
        let mut close = false;
        egui::Modal::new(egui::Id::unique("bericht")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("Fehlerbericht speichern");
            ui.add_space(6.0);
            match &dialog.done {
                None => {
                    ui.label(
                        "Der Bericht enthält das Protokoll der letzten 14 Tage, den Sync-Stand und Angaben zu \
                         Programmversion und Rechner.",
                    );
                    ui.label(egui::RichText::new("Er enthält keine Passwörter, keine Codes und keine Dateiinhalte.").strong());
                    ui.add_space(6.0);
                    ui.checkbox(&mut dialog.hide_names, "Datei- und Ordnernamen unkenntlich machen");
                    ui.label("Was ist passiert? (freiwillig)");
                    ui.add(egui::TextEdit::multiline(&mut dialog.note).desired_rows(3).desired_width(f32::INFINITY));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let running = dialog.running.is_some();
                        if ui.add_enabled(!running, egui::Button::new("Speichern")).clicked() {
                            let options = report::Options {
                                hide_names: dialog.hide_names,
                                note: dialog.note.clone(),
                                ..Default::default()
                            };
                            let (tx, rx) = std::sync::mpsc::channel();
                            let ctx = ctx.clone();
                            std::thread::spawn(move || {
                                let result = report::create(&options).map_err(|e| {
                                    let id = logging::report("Fehlerbericht", &e);
                                    format!("{e:#} (Fehler {id})")
                                });
                                let _ = tx.send(result);
                                ctx.request_repaint();
                            });
                            dialog.running = Some(rx);
                        }
                        if running {
                            ui.spinner();
                        } else if ui.button("Abbrechen").clicked() {
                            close = true;
                        }
                    });
                }
                Some(Ok(r)) => {
                    let name = r.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let dir = r.path.parent().map(Path::to_path_buf).unwrap_or_default();
                    ui.label(format!("Der Bericht liegt in {}:", logging::tilde(&dir)));
                    ui.label(egui::RichText::new(&name).strong());
                    ui.label(format!(
                        "Bitte schicken Sie diese Datei an {} (per E-Mail oder Messenger).",
                        report::RECIPIENT
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Ordner öffnen").clicked() {
                            open_path(&dir);
                        }
                        if ui.button("Schließen").clicked() {
                            close = true;
                        }
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(RED, format!("Der Bericht konnte nicht gespeichert werden: {e}"));
                    if ui.button("Schließen").clicked() {
                        close = true;
                    }
                }
            }
        });
        if close {
            self.report = None;
        }
    }

    /// Vorschau bestätigen: Herunterladen einschalten, erster Abgleich, großes Herunterladen.
    fn preview_ui(&mut self, ctx: &egui::Context) {
        let Some((id, p, reason)) = self.preview.clone() else { return };
        let name = self.settings.account(&id).map(|a| a.name.clone()).unwrap_or_default();
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("vorschau")).show(ctx, |ui| {
            ui.set_max_width(480.0);
            ui.heading(match reason {
                PreviewReason::EnableDownload => "Herunterladen einschalten?",
                PreviewReason::FirstSync => "Erster Abgleich",
                PreviewReason::LargeDownload => "Viel herunterzuladen",
            });
            ui.add_space(6.0);
            ui.label(match reason {
                PreviewReason::EnableDownload => format!("Beim nächsten Abgleich von {name} kommt vom Server:"),
                PreviewReason::FirstSync => format!("Der Ordner von {name} wird zum ersten Mal abgeglichen:"),
                PreviewReason::LargeDownload => {
                    "Das Hochladen ist erledigt. Herunterladen wurde zurückgehalten, weil es viel ist:".to_owned()
                }
            });
            egui::Grid::new("vorschau_zahlen").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                if reason != PreviewReason::FirstSync || p.download_files() > 0 {
                    ui.label("Herunterladen");
                    ui.label(p.download_text());
                    ui.end_row();
                }
                if reason == PreviewReason::FirstSync {
                    ui.label("Hochladen");
                    ui.label(p.upload_text());
                    ui.end_row();
                }
                if let Some(free) = p.free_bytes {
                    ui.label("Freier Platz");
                    ui.label(size(free));
                    ui.end_row();
                }
                if p.excluded > 0 {
                    ui.label("Nicht ausgewählt");
                    ui.label(format!("{} Dateien (bleiben unberührt)", p.excluded));
                    ui.end_row();
                }
            });
            if !p.largest.is_empty() && p.download_files() > 0 {
                ui.label("Größte Dateien:");
                for (file, bytes) in &p.largest {
                    ui.label(format!("   {file} ({})", size(*bytes)));
                }
            }
            if p.conflicts.0 > 0 {
                ui.label(format!(
                    "{} Dateien wurden hier und auf dem Server geändert; die Server-Fassung kommt als Kopie daneben.",
                    p.conflicts.0
                ));
            }
            if p.too_big() {
                ui.colored_label(RED, "Achtung: Das ist mehr als 90 % des freien Platzes auf diesem Rechner.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let yes = match reason {
                    PreviewReason::EnableDownload => "Herunterladen einschalten",
                    PreviewReason::FirstSync => "Abgleich starten",
                    PreviewReason::LargeDownload => "Alles herunterladen",
                };
                if ui.button(yes).clicked() {
                    answer = Some(true);
                }
                if ui.button(if reason == PreviewReason::LargeDownload { "Später" } else { "Abbrechen" }).clicked() {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => {
                tracing::info!(target: logging::USER_TARGET, "Vorschau bestätigt ({reason:?}) für {name}");
                match reason {
                    PreviewReason::EnableDownload => self.send(Cmd::SetDownload { account: id, on: true }),
                    PreviewReason::FirstSync | PreviewReason::LargeDownload => self.send(Cmd::ConfirmSync(id)),
                }
                self.preview = None;
            }
            Some(false) => {
                tracing::info!(target: logging::USER_TARGET, "Vorschau abgelehnt ({reason:?}) für {name}");
                self.preview = None;
            }
            None => {}
        }
    }

    /// Nachfrage, wenn das Fenster während eines Abgleichs geschlossen wird (H5).
    fn close_ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.busy && !self.close_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_ask = true;
        }
        if !self.close_ask {
            return;
        }
        if !self.busy {
            self.close_ask = false;
            return;
        }
        egui::Modal::new(egui::Id::unique("schliessen")).show(ctx, |ui| {
            ui.heading("Abgleich läuft noch");
            ui.label("Wenn Sie jetzt beenden, wird die laufende Datei beim nächsten Abgleich neu übertragen. Es geht nichts verloren.");
            ui.horizontal(|ui| {
                if ui.button("Anhalten und beenden").clicked() {
                    tracing::info!(target: logging::USER_TARGET, "Beenden während des Abgleichs bestätigt");
                    logging::set_end_reason("Fenster während des Abgleichs geschlossen");
                    progress::request_cancel();
                    self.close_confirmed = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Weiterlaufen lassen").clicked() {
                    self.close_ask = false;
                }
            });
        });
    }

    // ---------- Links: Baum Konto → Root ----------

    fn tree(&mut self, ui: &mut egui::Ui) {
        let can_sync = |a: &ente_locker_sync::settings::Account| {
            !self.busy && a.root.as_ref().is_some_and(|r| !r.paused) && self.signed_in.contains(&a.id)
        };
        let mut sync = None;
        ui.horizontal(|ui| {
            ui.heading("Konten");
            let any = self.settings.accounts.iter().any(|a| can_sync(a));
            if ui
                .add_enabled(any, egui::Button::new("⇅ Alle abgleichen"))
                .on_hover_text("Gleicht alle angemeldeten, nicht pausierten Konten nacheinander ab.")
                .clicked()
            {
                sync = Some(Cmd::SyncAll);
            }
        });
        ui.add_space(4.0);
        let mut select = None;
        for account in &self.settings.accounts {
            let signed_in = self.signed_in.contains(&account.id);
            let mut label = egui::RichText::new(&account.name).strong();
            if !signed_in {
                label = label.color(egui::Color32::GRAY);
            }
            ui.horizontal(|ui| {
                let r = ui.selectable_label(self.selected == Selected::Account(account.id.clone()), label);
                let r = if signed_in { r } else { r.on_hover_text("abgemeldet") };
                if r.clicked() {
                    select = Some(Selected::Account(account.id.clone()));
                }
                let tip = match &account.root {
                    _ if !signed_in => "Erst anmelden.",
                    None => "Erst einen Ordner wählen.",
                    Some(root) if root.paused => "Ordner ist pausiert.",
                    _ => "Nur dieses Konto abgleichen.",
                };
                if ui
                    .add_enabled(can_sync(account), egui::Button::new("⇅ Abgleichen").small())
                    .on_hover_text(tip)
                    .on_disabled_hover_text(tip)
                    .clicked()
                {
                    sync = Some(Cmd::Sync(account.id.clone()));
                }
            });
            ui.indent(&account.id, |ui| {
                let text = match &account.root {
                    Some(root) => {
                        let name = std::path::Path::new(&root.path)
                            .file_name()
                            .map_or(root.path.clone(), |n| n.to_string_lossy().into_owned());
                        let mut text = format!("📁 {name}");
                        if root.paused {
                            text.push_str(" (pausiert)");
                        }
                        if let Some(view) = self.views.get(&account.id) {
                            let problems = view.rows.iter().filter(|r| r.state.is_problem()).count();
                            let open = view
                                .rows
                                .iter()
                                .filter(|r| !r.state.is_problem() && !matches!(r.state, State::Same | State::Excluded))
                                .count();
                            if problems > 0 {
                                text.push_str(&format!("  ⚠ {problems}"));
                            }
                            if open > 0 {
                                text.push_str(&format!("  ⇅ {open}"));
                            }
                        }
                        text
                    }
                    None => "📁 Ordner wählen …".into(),
                };
                let r = ui.selectable_label(self.selected == Selected::Root(account.id.clone()), text);
                let r = match &account.root {
                    Some(root) => r.on_hover_text(&root.path),
                    None => r,
                };
                if r.clicked() {
                    select = Some(Selected::Root(account.id.clone()));
                }
            });
            ui.add_space(4.0);
        }
        if let Some(s) = select {
            self.selected = s;
            self.message = None;
            self.confirm_remove = None;
        }
        if let Some(cmd) = sync {
            self.message = None;
            self.send(cmd);
        }
        ui.add_space(8.0);
        if ui.add_enabled(!self.busy, egui::Button::new("+ Konto hinzufügen")).clicked() {
            self.start_login(None);
        }
    }

    // ---------- Rechts: Anmelden ----------

    fn login_ui(&mut self, ui: &mut egui::Ui) {
        let relogin = self.login.account.is_some();
        match self.login.step {
            LoginStep::Server => {
                ui.heading(if relogin { "Neu anmelden" } else { "Konto hinzufügen" });
                ui.add_space(8.0);
                ui.label("Server");
                ui.text_edit_singleline(&mut self.login.server);
                ui.label("E-Mail-Adresse");
                let email = ui.text_edit_singleline(&mut self.login.email);
                ui.add_space(8.0);
                self.error_line(ui);
                ui.horizontal(|ui| {
                    let go = ui.add_enabled(!self.busy, egui::Button::new("Weiter")).clicked()
                        || (email.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
                    if go {
                        self.message = None;
                        self.send(Cmd::StartLogin {
                            server: self.login.server.clone(),
                            email: self.login.email.clone(),
                            account: self.login.account.clone(),
                        });
                    }
                    if !self.settings.accounts.is_empty() && ui.button("Abbrechen").clicked() {
                        self.cancel_login();
                    }
                });
            }
            LoginStep::Code | LoginStep::Totp => {
                let totp = self.login.step == LoginStep::Totp;
                ui.heading(if totp { "Authenticator-Code" } else { "E-Mail-Code" });
                ui.add_space(8.0);
                ui.label(if totp {
                    "Bitte den 6-stelligen Code aus Ihrer Authenticator-App eingeben.".to_owned()
                } else {
                    format!("Wir haben einen Code an {} gesendet.", self.login.email)
                });
                let field = ui.text_edit_singleline(&mut self.login.code);
                ui.add_space(8.0);
                self.error_line(ui);
                ui.horizontal(|ui| {
                    let go = ui.add_enabled(!self.busy, egui::Button::new("Bestätigen")).clicked()
                        || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
                    if go {
                        self.message = None;
                        self.send(Cmd::SubmitCode(Geheim::new(self.login.code.clone())));
                    }
                    if !totp && ui.add_enabled(!self.busy, egui::Button::new("Neuen Code senden")).clicked() {
                        self.send(Cmd::ResendCode);
                    }
                    if ui.button("Abbrechen").clicked() {
                        self.cancel_login();
                    }
                });
            }
            LoginStep::Password => {
                ui.heading("Passwort");
                ui.label("Ihr Passwort verlässt diesen Rechner nicht und wird nirgends gespeichert.");
                ui.add_space(8.0);
                ui.label(format!("Konto: {}", self.login.email));
                let field = ui.add(egui::TextEdit::singleline(&mut self.login.password).password(true));
                ui.add_space(8.0);
                self.error_line(ui);
                ui.horizontal(|ui| {
                    let go = ui.add_enabled(!self.busy, egui::Button::new("Anmelden")).clicked()
                        || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
                    if go {
                        self.message = None;
                        self.send(Cmd::SubmitPassword(Geheim::new(self.login.password.clone())));
                    }
                    if ui.button("Abbrechen").clicked() {
                        self.cancel_login();
                    }
                });
            }
        }
        self.login_footer(ui);
    }

    fn login_footer(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.0);
        if ui.small_button("Fehlerbericht speichern …").on_hover_text("Wenn die Anmeldung nicht klappt").clicked() {
            self.open_report();
        }
    }

    fn cancel_login(&mut self) {
        self.send(Cmd::CancelLogin);
        self.login.password.clear();
        self.login.code.clear();
        self.login.step = LoginStep::Server;
        self.message = None;
        self.selected = match self.login.account.take() {
            Some(id) => Selected::Account(id),
            None => self.settings.accounts.first().map_or(Selected::Nothing, |a| Selected::Account(a.id.clone())),
        };
    }

    // ---------- Rechts: Konto ----------

    fn account_ui(&mut self, ui: &mut egui::Ui, id: &AccountId) {
        let Some(account) = self.settings.account(id).cloned() else { return };
        let signed_in = self.signed_in.contains(id);
        if self.name_edit.0 != *id {
            self.name_edit = (id.clone(), account.name.clone());
        }
        ui.heading(&account.name);
        ui.add_space(4.0);
        egui::Grid::new("konto").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Anzeigename");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.name_edit.1);
                if self.name_edit.1 != account.name && ui.add_enabled(!self.busy, egui::Button::new("Speichern")).clicked() {
                    self.send(Cmd::Rename { account: id.clone(), name: self.name_edit.1.clone() });
                }
            });
            ui.end_row();
            ui.label("E-Mail");
            ui.label(&account.email);
            ui.end_row();
            ui.label("Server");
            ui.label(&account.server);
            ui.end_row();
            ui.label("Anmeldung");
            ui.horizontal(|ui| {
                if signed_in {
                    ui.label("angemeldet");
                } else {
                    ui.colored_label(ORANGE, "abgemeldet");
                    if ui.add_enabled(!self.busy, egui::Button::new("Anmelden")).clicked() {
                        self.start_login(Some(id.clone()));
                    }
                }
            });
            ui.end_row();
        });
        self.error_line(ui);
        ui.separator();
        self.tags_ui(ui, id, &account.tags);
        ui.separator();

        match &self.confirm_remove {
            Some(confirm) if confirm == id => {
                ui.colored_label(
                    RED,
                    format!(
                        "Konto {} wirklich entfernen? Ihre lokalen Dateien und die Daten auf dem Server bleiben \
                         unberührt. Die Anmeldung wird auf diesem Rechner gelöscht.",
                        account.email
                    ),
                );
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.busy, egui::Button::new("Ja, Konto entfernen")).clicked() {
                        self.send(Cmd::RemoveAccount(id.clone()));
                        self.confirm_remove = None;
                    }
                    if ui.button("Abbrechen").clicked() {
                        self.confirm_remove = None;
                    }
                });
            }
            _ => {
                if ui.add_enabled(!self.busy, egui::Button::new("Konto entfernen …")).clicked() {
                    self.confirm_remove = Some(id.clone());
                }
            }
        }
    }

    fn tags_ui(&mut self, ui: &mut egui::Ui, id: &AccountId, saved: &TagSelection) {
        ui.label(egui::RichText::new("Tag-Auswahl").strong());
        ui.label("Gilt für die Ordner der obersten Ebene und alles darunter, in beide Richtungen.");
        if self.tags_edit.as_ref().is_none_or(|(a, _)| a != id) {
            self.tags_edit = Some((id.clone(), saved.clone()));
        }
        // Bekannte Haupt-Tags: aus der letzten Statusliste und der gespeicherten Auswahl.
        let mut known: BTreeSet<String> = self
            .views
            .get(id)
            .map(|v| settings::main_tags(v.rows.iter().map(|r| r.collection.as_str())))
            .unwrap_or_default();
        known.extend(saved.list.iter().cloned());
        let Some((_, edit)) = self.tags_edit.as_mut() else { return };
        ui.horizontal(|ui| {
            let mut mode = edit.mode;
            ui.radio_value(&mut mode, TagMode::AllExcept, "Alle außer den abgewählten (neue Tags sind dabei)");
            ui.radio_value(&mut mode, TagMode::OnlyThese, "Nur die ausgewählten");
            edit.switch_mode(mode, &known);
        });
        if known.is_empty() {
            ui.label("Noch keine Tags bekannt; zuerst einen Ordner wählen und „Aktualisieren“.");
        }
        egui::ScrollArea::vertical().id_salt("tags").max_height(220.0).show(ui, |ui| {
            for tag in &known {
                let mut on = edit.includes(tag);
                let label = if settings::is_default_tag(tag) { format!("{tag} (Dateien direkt im Ordner)") } else { tag.clone() };
                if ui.checkbox(&mut on, label).changed() {
                    edit.set(tag, on);
                }
            }
        });
        let changed = *edit != *saved;
        ui.horizontal(|ui| {
            if ui.add_enabled(changed && !self.busy, egui::Button::new("Auswahl übernehmen")).clicked() {
                let tags = edit.clone();
                if self.cmd.send(Cmd::SetTags { account: id.clone(), tags }).is_err() {
                    tracing::error!("Befehl nicht zustellbar, Arbeiter läuft nicht mehr: SetTags");
                }
            }
            if changed && ui.button("Verwerfen").clicked() {
                *edit = saved.clone();
            }
        });
    }

    // ---------- Rechts: Root ----------

    fn root_ui(&mut self, ui: &mut egui::Ui, id: &AccountId) {
        let Some(account) = self.settings.account(id).cloned() else { return };
        let signed_in = self.signed_in.contains(id);
        ui.horizontal(|ui| {
            ui.heading(format!("Ordner von {}", account.name));
            if !signed_in {
                ui.colored_label(ORANGE, "(abgemeldet)");
                if ui.add_enabled(!self.busy, egui::Button::new("Anmelden")).clicked() {
                    self.start_login(Some(id.clone()));
                }
            }
        });
        if self.root_edit.0 != *id {
            let path = account
                .root
                .as_ref()
                .map(|r| r.path.clone())
                .or_else(|| self.settings.suggested_root.clone())
                .unwrap_or_else(|| {
                    dirs::document_dir().map(|d| d.join("EnteLocker").to_string_lossy().into_owned()).unwrap_or_default()
                });
            self.root_edit = (id.clone(), path);
        }
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.root_edit.1);
            let differs = account.root.as_ref().is_none_or(|r| r.path != self.root_edit.1);
            if differs && ui.add_enabled(!self.busy, egui::Button::new("Übernehmen")).clicked() {
                self.message = None;
                self.send(Cmd::SetRoot { account: id.clone(), path: self.root_edit.1.clone() });
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Durchsuchen …")).clicked() {
                self.message = None;
                self.root_edit.0.clear();
                self.send(Cmd::PickRoot(id.clone()));
            }
        });
        let Some(root) = account.root.clone() else {
            ui.label("Für dieses Konto ist noch kein Ordner gewählt.");
            self.error_line(ui);
            return;
        };
        let folder_ok = std::path::Path::new(&root.path).is_dir();
        if !folder_ok {
            ui.colored_label(ORANGE, "Dieser Ordner ist nicht erreichbar.");
        }
        ui.horizontal(|ui| {
            let mut download = root.download;
            if ui
                .add_enabled(!self.busy, egui::Checkbox::new(&mut download, "Herunterladen"))
                .on_hover_text("Aus: Es wird nur hochgeladen. An: Was nur auf dem Server liegt, wird geladen.")
                .changed()
            {
                self.message = None;
                if download {
                    self.send(Cmd::PreviewDownload(id.clone()));
                } else {
                    self.send(Cmd::SetDownload { account: id.clone(), on: false });
                }
            }
            let mut paused = root.paused;
            if ui.add_enabled(!self.busy, egui::Checkbox::new(&mut paused, "Pausiert")).changed() {
                self.send(Cmd::SetPaused { account: id.clone(), on: paused });
            }
        });
        let ready = folder_ok && signed_in && !self.busy;
        ui.horizontal(|ui| {
            if ui.add_enabled(ready, egui::Button::new("Aktualisieren")).clicked() {
                self.message = None;
                self.send(Cmd::Refresh(id.clone()));
            }
            if ui.add_enabled(ready && !root.paused, egui::Button::new("Jetzt abgleichen")).clicked() {
                self.message = None;
                self.send(Cmd::Sync(id.clone()));
            }
            if !account.tags.is_all() {
                ui.label("Tag-Auswahl aktiv").on_hover_text("Einstellbar beim Konto (links den Namen anklicken).");
            }
        });
        self.error_line(ui);
        let copies = self.views.get(id).map_or(0, |v| v.rows.iter().filter(|r| r.state == State::ConflictCopy).count());
        if copies > 0 {
            let fresh = self.new_conflicts.get(id).map_or(0, Vec::len);
            egui::Frame::group(ui.style()).fill(ui.visuals().faint_bg_color).show(ui, |ui| {
                ui.colored_label(
                    color(State::ConflictCopy),
                    format!(
                        "⚡ {copies} Konflikt-Kopien{}: Eine Datei wurde hier und auf dem Server geändert. \
                         Beide Fassungen liegen nebeneinander.",
                        if fresh > 0 { format!(" ({fresh} neu)") } else { String::new() }
                    ),
                );
                ui.label("Bitte vergleichen, die richtige behalten und bei der Kopie (Rechtsklick) „Erledigt“ wählen.");
                if ui.small_button("Nur Konflikt-Kopien zeigen").clicked()
                    && let Some(view) = self.views.get_mut(id)
                {
                    view.filter = Some(State::ConflictCopy);
                    view.dirty = true;
                }
            });
        }
        let view = self.views.entry(id.clone()).or_default();
        match status_list(ui, view, Path::new(&root.path)) {
            Some(RowAction::Open(path)) => open_path(&path),
            Some(RowAction::Done { collection, title }) => {
                self.send(Cmd::ConflictDone { account: id.clone(), collection, title });
            }
            None => {}
        }
    }
}

/// Filter und sichtbare Zeilen neu berechnen (nur nach Änderung, nicht bei jedem Bild).
fn rebuild_view(view: &mut View) {
    let needle = view.search.trim().to_lowercase();
    view.counts = [0; State::ORDER.len()];
    view.view.clear();
    for (index, row) in view.rows.iter().enumerate() {
        let matches_search = needle.is_empty()
            || row.collection.to_lowercase().contains(&needle)
            || row.title.to_lowercase().contains(&needle);
        if !matches_search {
            continue;
        }
        view.counts[row.state.rank()] += 1;
        if view.filter.is_none_or(|f| f == row.state) {
            view.view.push(index);
        }
    }
    view.dirty = false;
}

fn status_list(ui: &mut egui::Ui, view: &mut View, root: &Path) -> Option<RowAction> {
    let mut action = None;
    if view.dirty {
        rebuild_view(view);
    }
    if let Some((phase, done, total)) = view.phase
        && phase != Phase::Transfer
    {
        let text = if total > 0 { format!("{}: {done} von {total}", phase.label()) } else { format!("{} …", phase.label()) };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text);
        });
    }
    if let Some(c) = &view.current {
        let arrow = match c.direction {
            Direction::Up => "↑ hochladen",
            Direction::Down => "↓ herunterladen",
        };
        ui.label(egui::RichText::new(format!("Datei {} von {}: {arrow}  {}/{}", c.index, c.count, c.collection, c.title)).strong());
        let file_text = if c.total > 0 { format!("{} von {}", size(c.done), size(c.total)) } else { "wird vorbereitet …".into() };
        ui.add(egui::ProgressBar::new(c.fraction()).text(file_text));
        match &view.overall {
            Some(o) => ui.add(egui::ProgressBar::new(o.fraction()).text(o.text())),
            None => {
                let overall = ((c.index - 1) as f32 + c.fraction()) / c.count.max(1) as f32;
                ui.add(egui::ProgressBar::new(overall).text(format!("gesamt: {} von {} Dateien", c.index - 1, c.count)))
            }
        };
        ui.add_space(4.0);
    }
    if !view.checked.is_empty() {
        let source = if view.from_file { " (gespeichert, „Aktualisieren“ prüft neu)" } else { "" };
        ui.label(format!("Stand vom {}{source}", show_time(&view.checked)));
    }

    // Filterknöpfe: "Alle" und je Zustand mit Anzahl, Probleme zuerst.
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let total: usize = view.counts.iter().sum();
        if ui.selectable_label(view.filter.is_none(), format!("Alle {}", group(total))).clicked() {
            view.filter = None;
            changed = true;
        }
        for state in State::ORDER {
            let count = view.counts[state.rank()];
            if count == 0 && view.filter != Some(state) {
                continue;
            }
            let text = egui::RichText::new(format!("{} {} {}", state.symbol(), state.label(), group(count))).color(color(state));
            if ui.selectable_label(view.filter == Some(state), text).clicked() {
                view.filter = Some(state);
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Suchen:");
        if ui.text_edit_singleline(&mut view.search).changed() {
            changed = true;
        }
        if !view.search.is_empty() && ui.button("✕").clicked() {
            view.search.clear();
            changed = true;
        }
    });
    if changed {
        rebuild_view(view);
    }
    ui.add_space(4.0);

    // Nur sichtbare Zeilen zeichnen: bleibt auch bei Hunderttausenden Zeilen flüssig.
    let row_height = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_height, view.view.len(), |ui, range| {
        for &index in &view.view[range] {
            let row = &view.rows[index];
            let c = color(row.state);
            let running = view
                .current
                .as_ref()
                .filter(|cur| cur.collection == row.collection && cur.title == row.title && cur.done < cur.total.max(1));
            let response = ui
                .horizontal(|ui| {
                    ui.add_sized([18.0, row_height], egui::Label::new(egui::RichText::new(row.state.symbol()).color(c)));
                    if let Some(cur) = running {
                        ui.add_sized(
                            [170.0, row_height],
                            egui::ProgressBar::new(cur.fraction()).text(format!("{:.0} %", cur.fraction() * 100.0)),
                        );
                    } else {
                        ui.add_sized(
                            [170.0, row_height],
                            egui::Label::new(egui::RichText::new(row.state.label()).color(c)).truncate(),
                        );
                    }
                    let mut text = format!("{}/{}", row.collection, row.title);
                    if !row.detail.is_empty() {
                        text.push_str(" — ");
                        text.push_str(&row.detail);
                    }
                    ui.add(egui::Label::new(text).truncate());
                })
                .response;
            let response = response.interact(egui::Sense::click());
            let response = if row.detail.is_empty() { response } else { response.on_hover_text(&row.detail) };
            let key = Key { collection: row.collection.clone(), title: row.title.clone() };
            let path = local::local_path(root, &key).ok();
            let is_copy = row.state == State::ConflictCopy;
            response.context_menu(|ui| {
                if let Some(path) = &path {
                    if path.exists() && ui.button("Datei öffnen").clicked() {
                        action = Some(RowAction::Open(path.clone()));
                        ui.close();
                    }
                    if let Some(dir) = path.parent()
                        && ui.button("Ordner öffnen").clicked()
                    {
                        action = Some(RowAction::Open(dir.to_path_buf()));
                        ui.close();
                    }
                }
                if is_copy && ui.button("Erledigt (Hinweis entfernen, Datei bleibt)").clicked() {
                    action = Some(RowAction::Done { collection: row.collection.clone(), title: row.title.clone() });
                    ui.close();
                }
            });
        }
    });
    action
}

/// Datei oder Ordner mit dem Standardprogramm öffnen.
fn open_path(path: &Path) {
    tracing::info!(target: logging::USER_TARGET, "Öffnen: {}", logging::tilde(path));
    match std::process::Command::new("xdg-open").arg(path).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                if let Err(error) = child.wait() {
                    tracing::warn!("xdg-open: {error}");
                }
            });
        }
        Err(error) => tracing::error!("xdg-open ließ sich nicht starten: {error}"),
    }
}

fn color(state: State) -> egui::Color32 {
    match state {
        State::Same => egui::Color32::from_rgb(60, 150, 80),
        State::OnlyLocal | State::LocalChanged => ORANGE,
        State::OnlyServer | State::ServerChanged => egui::Color32::from_rgb(70, 120, 200),
        State::Unverified | State::Excluded => egui::Color32::GRAY,
        State::ConflictCopy => egui::Color32::from_rgb(160, 90, 200),
        State::Conflict | State::Error | State::Duplicate | State::DeletedLocally | State::DeletedOnServer => RED,
    }
}

/// Zahl mit Tausenderpunkten: 180233 -> "180.233".
fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "2026-12-21T07:31:05Z" -> "21.12.2026 07:31 UTC".
fn health_color(health: Health) -> egui::Color32 {
    match health {
        Health::Synchron => egui::Color32::from_rgb(60, 150, 80),
        Health::Laeuft => egui::Color32::from_rgb(70, 120, 200),
        Health::Problem => RED,
        Health::Wartet => ORANGE,
        _ => egui::Color32::GRAY,
    }
}

fn show_time(iso: &str) -> String {
    match (iso.get(0..4), iso.get(5..7), iso.get(8..10), iso.get(11..16)) {
        (Some(y), Some(m), Some(d), Some(hm)) => format!("{d}.{m}.{y} {hm} UTC"),
        _ => iso.to_owned(),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        let ctx = ui.ctx().clone();
        self.close_ui(&ctx);
        self.preview_ui(&ctx);
        self.report_ui(&ctx);
        self.check_background(&ctx);
        egui::Panel::top("kopf").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Locker-Sync");
                if self.busy {
                    ui.spinner();
                    let running = self.views.iter().find_map(|(id, v)| v.current.as_ref().map(|c| (id, c, v.overall)));
                    let phase = self.views.values().find_map(|v| v.phase);
                    match (running, phase) {
                        (Some((id, c, overall)), _) => {
                            let name = self.settings.account(id).map(|a| a.name.clone()).unwrap_or_default();
                            ui.label(format!("{name}: Datei {} von {} – {}", c.index, c.count, c.title));
                            let (fraction, eta) = overall.map_or((c.fraction(), None), |o| (o.fraction(), o.eta));
                            ui.add(egui::ProgressBar::new(fraction).desired_width(120.0).show_percentage());
                            if let Some(eta) = eta {
                                ui.label(format!("noch etwa {}", logging::human_duration(eta)));
                            }
                        }
                        (None, Some((phase, done, total))) => {
                            ui.label(if total > 0 { format!("{}: {done} von {total}", phase.label()) } else { format!("{} …", phase.label()) });
                        }
                        (None, None) => {
                            ui.label("Bitte warten …");
                        }
                    }
                    if self.cancel_requested {
                        ui.label("wird angehalten …");
                    } else if ui
                        .button("Anhalten")
                        .on_hover_text("Hält nach dem laufenden Datenstück an; die Datei wird beim nächsten Mal neu übertragen.")
                        .clicked()
                    {
                        progress::request_cancel();
                        self.cancel_requested = true;
                    }
                }
            });
        });
        egui::Panel::bottom("protokoll").resizable(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button("Fehlerbericht speichern …").clicked() {
                    self.open_report();
                }
                if ui.small_button("Protokoll-Ordner öffnen").clicked() {
                    open_path(&logging::log_dir());
                }
                let mut verbose = logging::verbose();
                if ui
                    .checkbox(&mut verbose, "Ausführlich protokollieren (24 Stunden)")
                    .on_hover_text("Nur einschalten, wenn darum gebeten wird; das Protokoll wird dann größer.")
                    .changed()
                {
                    self.send(Cmd::SetVerbose(verbose));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("Version {}", logging::version_line())).small().weak());
                });
            });
            egui::CollapsingHeader::new("Protokoll (nur dieser Sitzung)").default_open(false).show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("log")
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                    for line in &self.log {
                        ui.label(egui::RichText::new(line).small());
                    }
                });
            });
        });
        let full = ui.available_width();
        egui::Panel::left("baum")
            .resizable(true)
            .default_size((full * 0.25).max(200.0))
            .size_range(180.0..=(full * 0.8).max(200.0))
            .show(ui, |ui| {
            egui::Panel::bottom("job").resizable(false).show(ui, |ui| self.job_box(ui));
            egui::ScrollArea::vertical().id_salt("konten").auto_shrink([false, false]).show(ui, |ui| {
                if self.loaded {
                    self.tree(ui);
                } else {
                    ui.spinner();
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| match self.selected.clone() {
            Selected::Nothing => {
                if self.loaded {
                    ui.label("Links ein Konto wählen oder eines hinzufügen.");
                    self.error_line(ui);
                } else {
                    ui.spinner();
                }
            }
            Selected::Login => self.login_ui(ui),
            Selected::Account(id) => self.account_ui(ui, &id),
            Selected::Root(id) => self.root_ui(ui, &id),
        });
    }
}

/// Grafik-Schnittstelle: Standard OpenGL (`glow`), weil es auf alter Hardware und in VMs ohne
/// 3D-Beschleunigung zuverlässiger läuft; `LOCKER_SYNC_RENDERER=wgpu` wählt wgpu (Vulkan).
/// Scheitert die gewählte, wird einmal die andere versucht (RELEASE-PLAN.md, Entscheidung 5).
fn renderers() -> [eframe::Renderer; 2] {
    match std::env::var("LOCKER_SYNC_RENDERER").ok().as_deref().map(str::trim) {
        Some(name) if name.eq_ignore_ascii_case("wgpu") => [eframe::Renderer::Wgpu, eframe::Renderer::Glow],
        _ => [eframe::Renderer::Glow, eframe::Renderer::Wgpu],
    }
}

fn native_options(renderer: eframe::Renderer) -> eframe::NativeOptions {
    eframe::NativeOptions {
        renderer,
        viewport: {
            let v = egui::ViewportBuilder::default()
                .with_inner_size([900.0, 620.0])
                .with_title("Locker-Sync")
                .with_app_id("ente-locker-sync");
            match eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon-256.png")) {
                Ok(icon) => v.with_icon(icon),
                Err(_) => v,
            }
        },
        ..Default::default()
    }
}

fn main() -> eframe::Result<()> {
    // `--version` ohne Fenster (für den Release-Workflow und für Rückfragen).
    if std::env::args().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("ente-locker-sync-gui {}", logging::version_line());
        return Ok(());
    }
    let guard = logging::init("gui");
    let [first, second] = renderers();
    let mut result =
        eframe::run_native("Locker-Sync", native_options(first), Box::new(|cc| Ok(Box::new(App::new(cc)))));
    // Nur ein Fehler beim Öffnen des Fensters führt zum zweiten Versuch; ein Abbruch später nicht.
    if let Err(error @ (eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..) | eframe::Error::OpenGL(_)
        | eframe::Error::Wgpu(_))) = &result
    {
        tracing::warn!("Grafik {first} ließ sich nicht starten ({error}); versuche {second}");
        result =
            eframe::run_native("Locker-Sync", native_options(second), Box::new(|cc| Ok(Box::new(App::new(cc)))));
    }
    match &result {
        Ok(()) => logging::set_end_reason("Fenster geschlossen"),
        Err(error) => {
            tracing::error!("Fenster ließ sich nicht öffnen oder brach ab: {error}");
            logging::set_end_reason(format!("Fensterfehler: {error}"));
        }
    }
    drop(guard);
    result
}

fn size(bytes: u64) -> String {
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
