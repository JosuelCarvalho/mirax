//! Seção "Overlay": processo, visibilidade e início automático.

use eframe::egui::{Align, Layout, Ui};
use mirax_application::ControlOverlay;
use mirax_domain::OverlayState;

use crate::gui::{overlay_status::OverlayStatus, platform, theme, toast::Toasts, widgets};

pub use platform::TRAY_HINT;

pub fn ui(
    ui: &mut Ui,
    uc: &ControlOverlay,
    status: &mut OverlayStatus,
    overlay: &mut OverlayState,
    toasts: &mut Toasts,
) {
    widgets::page_header(
        ui,
        "Overlay",
        "O overlay desenha a mira por cima dos jogos. O editor só altera a configuração.",
    );

    widgets::group(ui, "Execução", Some(TRAY_HINT), |card| {
        card.row("Status", |ui| {
            if status.running {
                widgets::status_pill(ui, "Ativa", theme::SUCCESS, true);
            } else {
                widgets::status_pill(ui, "Parada", theme::TEXT_TERTIARY, false);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if status.running {
                    if ui.add(widgets::button("Parar")).clicked() {
                        status.stop(uc, toasts);
                    }
                } else if ui.add(widgets::primary_button("Iniciar")).clicked() {
                    status.start(uc, toasts);
                }
            });
        });
        card.toggle("Mostrar mira", &mut overlay.visible);
        let mut autostart = status.autostart;
        if card.toggle(platform::AUTOSTART_LABEL, &mut autostart) {
            status.set_autostart(uc, autostart, toasts);
        }
    });
}
