//! Seção "Overlay": processo, visibilidade, início automático e atalho.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use reticula_application::ControlOverlay;
use reticula_domain::OverlayState;

use crate::gui::{overlay_status::OverlayStatus, theme, toast::Toasts, widgets};

pub const TRAY_HINT: &str = "Fechar a janela não desliga a mira — ela continua ativa e fica \
                             no ícone da bandeja (canto superior direito).";

const TOGGLE_COMMAND: &str = "reticula toggle";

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
        if card.toggle("Iniciar com o sistema", &mut autostart) {
            status.set_autostart(uc, autostart, toasts);
        }
    });

    widgets::group(
        ui,
        "Atalho de teclado",
        Some("Também existem reticula show e reticula hide."),
        |card| {
            card.full(|ui| {
                ui.label(
                    RichText::new(
                        "Para mostrar/esconder a mira durante o jogo, crie um atalho no \
                         COSMIC: Configurações › Teclado › Atalhos de teclado › Atalhos \
                         personalizados, com o comando:",
                    )
                    .color(theme::TEXT),
                );
                ui.horizontal(|ui| {
                    egui::Frame::none()
                        .fill(theme::FIELD)
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(TOGGLE_COMMAND)
                                    .monospace()
                                    .color(theme::ACCENT),
                            );
                        });
                    if ui.add(widgets::button("Copiar")).clicked() {
                        ui.ctx().copy_text(TOGGLE_COMMAND.to_owned());
                        toasts.ok("Comando copiado.");
                    }
                });
            });
        },
    );
}
