//! Kleines Fenster für den Locker-Sync: Anmelden, Ordner wählen, Status sehen, abgleichen.

use std::sync::mpsc::{Receiver, Sender};

use eframe::egui;
use ente_locker_sync::{
    engine::{Row, State},
    settings::Settings,
    worker::{self, Cmd, Event},
};

#[derive(PartialEq)]
enum Screen {
    Loading,
    Server,
    Code,
    Totp,
    Password,
    Main,
}

struct App {
    cmd: Sender<Cmd>,
    events: Receiver<Event>,
    settings: Settings,
    screen: Screen,
    email: String,
    code: String,
    password: String,
    account_email: String,
    rows: Vec<Row>,
    log: Vec<String>,
    message: Option<String>,
    busy: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let (cmd, events) = worker::spawn(move || ctx.request_repaint());
        let _ = cmd.send(Cmd::Init);
        Self {
            cmd,
            events,
            settings: Settings::load(),
            screen: Screen::Loading,
            email: String::new(),
            code: String::new(),
            password: String::new(),
            account_email: String::new(),
            rows: Vec::new(),
            log: Vec::new(),
            message: None,
            busy: false,
        }
    }

    fn send(&self, cmd: Cmd) {
        let _ = self.cmd.send(cmd);
    }

    fn poll(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::LoggedOut => {
                    self.screen = Screen::Server;
                    self.rows.clear();
                }
                Event::NeedCode => {
                    self.screen = Screen::Code;
                    self.code.clear();
                    self.message = None;
                }
                Event::NeedPassword => {
                    self.screen = Screen::Password;
                    self.password.clear();
                    self.message = None;
                }
                Event::NeedTotp => {
                    self.screen = Screen::Totp;
                    self.code.clear();
                    self.message = None;
                }
                Event::LoggedIn { email, server } => {
                    self.account_email = email;
                    self.settings.server = server;
                    let _ = self.settings.save();
                    self.screen = Screen::Main;
                    self.message = None;
                    self.password.clear();
                    self.code.clear();
                    if std::path::Path::new(&self.settings.folder).is_dir() {
                        self.send(Cmd::Refresh { folder: self.settings.folder.clone() });
                    }
                }
                Event::Rows(rows) => self.rows = rows,
                Event::Log(text) => {
                    self.log.push(text);
                    if self.log.len() > 200 {
                        self.log.remove(0);
                    }
                }
                Event::Error(text) => self.message = Some(text),
                Event::Busy(busy) => self.busy = busy,
                Event::Folder(path) => {
                    self.settings.folder = path;
                    let _ = self.settings.save();
                    self.send(Cmd::Refresh { folder: self.settings.folder.clone() });
                }
            }
        }
    }

    fn error_line(&self, ui: &mut egui::Ui) {
        if let Some(text) = &self.message {
            ui.colored_label(egui::Color32::from_rgb(200, 60, 60), text);
        }
    }

    fn login_server(&mut self, ui: &mut egui::Ui) {
        ui.heading("Anmelden");
        ui.add_space(8.0);
        ui.label("Server");
        ui.text_edit_singleline(&mut self.settings.server);
        ui.label("E-Mail-Adresse");
        let email = ui.text_edit_singleline(&mut self.email);
        ui.add_space(8.0);
        self.error_line(ui);
        let go = ui.add_enabled(!self.busy, egui::Button::new("Weiter")).clicked()
            || (email.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
        if go {
            self.message = None;
            let _ = self.settings.save();
            self.send(Cmd::StartLogin { server: self.settings.server.clone(), email: self.email.clone() });
        }
    }

    fn login_code(&mut self, ui: &mut egui::Ui, totp: bool) {
        ui.heading(if totp { "Authenticator-Code" } else { "E-Mail-Code" });
        ui.add_space(8.0);
        ui.label(if totp {
            "Bitte den 6-stelligen Code aus Ihrer Authenticator-App eingeben.".to_owned()
        } else {
            format!("Wir haben einen Code an {} gesendet.", self.email)
        });
        let field = ui.text_edit_singleline(&mut self.code);
        ui.add_space(8.0);
        self.error_line(ui);
        ui.horizontal(|ui| {
            let go = ui.add_enabled(!self.busy, egui::Button::new("Bestätigen")).clicked()
                || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
            if go {
                self.message = None;
                self.send(Cmd::SubmitCode(self.code.clone()));
            }
            if !totp && ui.add_enabled(!self.busy, egui::Button::new("Neuen Code senden")).clicked() {
                self.send(Cmd::ResendCode);
            }
            if ui.button("Zurück").clicked() {
                self.screen = Screen::Server;
                self.message = None;
            }
        });
    }

    fn login_password(&mut self, ui: &mut egui::Ui) {
        ui.heading("Passwort");
        ui.add_space(8.0);
        ui.label(format!("Konto: {}", self.email));
        let field = ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
        ui.add_space(8.0);
        self.error_line(ui);
        ui.horizontal(|ui| {
            let go = ui.add_enabled(!self.busy, egui::Button::new("Anmelden")).clicked()
                || (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.busy);
            if go {
                self.message = None;
                self.send(Cmd::SubmitPassword(self.password.clone()));
            }
            if ui.button("Zurück").clicked() {
                self.screen = Screen::Server;
                self.password.clear();
                self.message = None;
            }
        });
    }

    fn main_screen(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Locker-Sync");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Abmelden").clicked() {
                    self.send(Cmd::Logout);
                }
                ui.label(&self.account_email);
            });
        });
        ui.separator();
        ui.label("Ordner, der mit Locker abgeglichen wird");
        ui.horizontal(|ui| {
            let field = ui.text_edit_singleline(&mut self.settings.folder);
            if field.lost_focus() {
                let _ = self.settings.save();
            }
            if ui.button("Durchsuchen …").clicked() {
                self.send(Cmd::PickFolder);
            }
        });
        let folder_ok = std::path::Path::new(&self.settings.folder).is_dir();
        if !folder_ok {
            ui.colored_label(egui::Color32::from_rgb(200, 130, 40), "Dieser Ordner existiert nicht.");
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(folder_ok && !self.busy, egui::Button::new("Aktualisieren")).clicked() {
                self.send(Cmd::Refresh { folder: self.settings.folder.clone() });
            }
            if ui.add_enabled(folder_ok && !self.busy, egui::Button::new("Jetzt abgleichen")).clicked() {
                self.message = None;
                self.send(Cmd::Sync { folder: self.settings.folder.clone() });
            }
            if self.busy {
                ui.spinner();
                ui.label("Bitte warten …");
            }
        });
        self.error_line(ui);

        let count = |states: &[State]| self.rows.iter().filter(|r| states.contains(&r.state)).count();
        ui.label(format!(
            "{} synchron · {} hochzuladen · {} herunterzuladen · {} Konflikte · {} zu prüfen",
            count(&[State::Same]),
            count(&[State::OnlyLocal, State::LocalChanged]),
            count(&[State::OnlyServer, State::ServerChanged]),
            count(&[State::Conflict]),
            count(&[State::Unverified, State::DeletedLocally, State::DeletedOnServer, State::Duplicate]),
        ));
        ui.add_space(4.0);

        egui::ScrollArea::vertical().max_height(ui.available_height() - 150.0).show(ui, |ui| {
            egui::Grid::new("rows").striped(true).num_columns(3).show(ui, |ui| {
                for row in &self.rows {
                    let color = match row.state {
                        State::Same => egui::Color32::from_rgb(60, 150, 80),
                        State::OnlyLocal | State::LocalChanged => egui::Color32::from_rgb(200, 130, 40),
                        State::OnlyServer | State::ServerChanged => egui::Color32::from_rgb(70, 120, 200),
                        State::Unverified => egui::Color32::GRAY,
                        State::Conflict | State::Duplicate | State::DeletedLocally | State::DeletedOnServer => {
                            egui::Color32::from_rgb(200, 60, 60)
                        }
                    };
                    let (symbol, text) = (row.state.symbol(), row.state.label());
                    ui.colored_label(color, symbol);
                    ui.label(format!("{}/{}", row.collection, row.title));
                    ui.colored_label(color, text);
                    ui.end_row();
                }
            });
        });
        ui.separator();
        ui.label("Protokoll");
        egui::ScrollArea::vertical().id_salt("log").stick_to_bottom(true).show(ui, |ui| {
            for line in &self.log {
                ui.label(egui::RichText::new(line).small());
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        egui::CentralPanel::default().show(ui, |ui| match self.screen {
            Screen::Loading => {
                ui.spinner();
            }
            Screen::Server => self.login_server(ui),
            Screen::Code => self.login_code(ui, false),
            Screen::Totp => self.login_code(ui, true),
            Screen::Password => self.login_password(ui),
            Screen::Main => self.main_screen(ui),
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([640.0, 560.0]).with_title("Locker-Sync"),
        ..Default::default()
    };
    eframe::run_native("Locker-Sync", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
