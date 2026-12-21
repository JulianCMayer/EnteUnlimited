//! Symbol im Systemabschnitt der Leiste (StatusNotifierItem über `ksni`, reines Rust mit zbus;
//! unter Cinnamon über `xapp-sn-watcher`). Zeigt das App-Icon mit einem farbigen Punkt für den
//! Zustand und bietet ein kleines Menü (SYNC-PLAN.md, Meilenstein 9, Punkt 7).

use ksni::{
    Icon, MenuItem, ToolTip, TrayMethods,
    menu::{CheckmarkItem, StandardItem},
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    daemon::{self, Health, Report, Wake},
    logging,
};

const ICON_32: &[u8] = include_bytes!("../assets/icon-32.png");
const ICON_64: &[u8] = include_bytes!("../assets/icon-64.png");

/// Farbe des Zustandspunkts (R, G, B).
pub fn dot_color(health: Health) -> Option<(u8, u8, u8)> {
    match health {
        Health::Synchron => Some((46, 160, 67)),
        Health::Laeuft => Some((45, 110, 210)),
        Health::Problem => Some((210, 45, 45)),
        Health::Wartet => Some((230, 170, 20)),
        Health::Abgemeldet | Health::Offline | Health::Pausiert | Health::KeinOrdner => Some((130, 130, 130)),
        Health::Unbekannt => None,
    }
}

/// PNG (RGBA) dekodieren → (Breite, Höhe, RGBA).
fn decode(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

/// Icon mit Zustandspunkt unten rechts als ARGB32 (Netzwerk-Byte-Reihenfolge) für SNI.
pub fn render(png_bytes: &[u8], health: Health) -> Option<Icon> {
    let (w, h, rgba) = decode(png_bytes)?;
    let mut argb = Vec::with_capacity(rgba.len());
    let r = w.min(h) as f32 * 0.22;
    let (cx, cy) = (w as f32 - r - 0.5, h as f32 - r - 0.5);
    let dot = dot_color(health);
    for (i, px) in rgba.chunks(4).enumerate() {
        let (x, y) = ((i as u32 % w) as f32 + 0.5, (i as u32 / w) as f32 + 0.5);
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let mut out = [px[3], px[0], px[1], px[2]];
        if let Some((dr, dg, db)) = dot {
            if d <= r {
                out = [255, dr, dg, db];
            } else if d <= r + 1.2 {
                out = [255, 255, 255, 255]; // heller Rand, damit der Punkt auf jedem Icon sichtbar ist
            }
        }
        argb.extend_from_slice(&out);
    }
    Some(Icon { width: w as i32, height: h as i32, data: argb })
}

pub struct LockerTray {
    report: Report,
    wake: UnboundedSender<Wake>,
}

fn open_window() {
    if let Err(error) = daemon::spawn_detached(&daemon::sibling_exe("ente-locker-sync-gui"), &[]) {
        tracing::warn!("Fenster nicht startbar: {error:#}");
    }
}

impl ksni::Tray for LockerTray {
    fn id(&self) -> String {
        "ente-locker-sync".into()
    }

    fn title(&self) -> String {
        "Locker-Sync".into()
    }

    fn icon_name(&self) -> String {
        // Leer: Wir liefern das Bild selbst, mit Zustandspunkt.
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let health = self.report.overall();
        [ICON_32, ICON_64].iter().filter_map(|b| render(b, health)).collect()
    }

    fn status(&self) -> ksni::Status {
        match self.report.overall() {
            Health::Problem | Health::Wartet => ksni::Status::NeedsAttention,
            _ => ksni::Status::Active,
        }
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: format!("Locker-Sync: {}", self.report.overall().label()),
            description: tooltip_lines(&self.report).join("\n"),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        open_window();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let paused = self.report.paused;
        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem { label: format!("Locker-Sync: {}", self.report.overall().label()), enabled: false, ..Default::default() }
                .into(),
        ];
        for line in tooltip_lines(&self.report) {
            items.push(StandardItem { label: line, enabled: false, ..Default::default() }.into());
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Fenster öffnen".into(),
                activate: Box::new(|_: &mut Self| open_window()),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "Jetzt abgleichen".into(),
                enabled: !paused && !self.report.running,
                activate: Box::new(|t: &mut Self| {
                    let _ = t.wake.send(Wake::SyncNow);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            CheckmarkItem {
                label: "Pausieren".into(),
                checked: paused,
                activate: Box::new(|t: &mut Self| {
                    let on = !daemon::is_paused();
                    if let Err(error) = daemon::set_paused(on) {
                        tracing::warn!("Pause nicht setzbar: {error:#}");
                        return;
                    }
                    t.report.paused = on;
                    if on {
                        crate::progress::request_cancel();
                    }
                    let _ = t.wake.send(Wake::PauseToggled);
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Hintergrund beenden (bis zur nächsten Anmeldung)".into(),
                activate: Box::new(|t: &mut Self| {
                    crate::progress::request_cancel();
                    logging::set_end_reason("Menü „Hintergrund beenden“");
                    let _ = t.wake.send(Wake::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );
        items
    }

    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        // Keine Leiste (oder sie startet neu): weiterlaufen, ksni meldet sich wieder an.
        tracing::info!("Leiste für das Symbol nicht verfügbar ({reason:?}); Abgleich läuft weiter");
        true
    }
}

/// Eine Zeile je Konto: „anna: synchron (3 Dateien abgeglichen)“.
pub fn tooltip_lines(report: &Report) -> Vec<String> {
    report
        .accounts
        .iter()
        .map(|a| {
            if a.detail.is_empty() {
                format!("{}: {}", a.name, a.state.label())
            } else {
                format!("{}: {} ({})", a.name, a.state.label(), a.detail)
            }
        })
        .collect()
}

/// Laufendes Symbol.
pub struct Handle(ksni::Handle<LockerTray>);

impl Handle {
    pub async fn show(&self, report: Report) {
        let _ = self.0.update(|t| t.report = report).await;
    }
}

/// Meldet das Symbol an. Ohne Sitzungsbus oder Leiste: `None`, der Dienst läuft weiter.
pub async fn spawn(wake: UnboundedSender<Wake>) -> Option<Handle> {
    let tray = LockerTray { report: Report::default(), wake };
    // `assume_sni_available`: auch starten, wenn die Leiste erst später kommt (Anmeldung).
    match tray.assume_sni_available(true).spawn().await {
        Ok(handle) => {
            tracing::info!("Symbol in der Leiste angemeldet");
            Some(Handle(handle))
        }
        Err(error) => {
            tracing::warn!("Symbol in der Leiste nicht möglich, Abgleich läuft ohne: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_gets_a_dot() {
        let plain = render(ICON_32, Health::Unbekannt).expect("Icon dekodierbar");
        assert_eq!((plain.width, plain.height), (32, 32));
        assert_eq!(plain.data.len(), 32 * 32 * 4);
        let red = render(ICON_32, Health::Problem).unwrap();
        // Pixel nahe der Mitte des Punkts (unten rechts) ist rot und deckend.
        let i = ((32 - 4) * 32 + (32 - 4)) * 4;
        assert_eq!(&red.data[i..i + 4], &[255, 210, 45, 45]);
        // Oben links bleibt das Icon unverändert.
        assert_eq!(&red.data[0..4], &plain.data[0..4]);
    }

    #[test]
    fn tooltip_has_one_line_per_account() {
        let report = Report {
            accounts: vec![
                daemon::AccountReport { name: "anna".into(), state: Health::Synchron, ..Default::default() },
                daemon::AccountReport { name: "ben".into(), state: Health::Problem, detail: "2 Fehler".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(tooltip_lines(&report), vec!["anna: synchron", "ben: Problem (2 Fehler)"]);
    }
}
