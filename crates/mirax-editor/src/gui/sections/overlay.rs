//! Seção "Overlay": processo, visibilidade, início automático e atalho.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::ControlOverlay;
use mirax_domain::OverlayState;

use crate::gui::{
    icons::Icon, overlay_status::OverlayStatus, platform, theme, toast::Toasts, widgets,
};

pub use platform::TRAY_HINT;

#[cfg(not(windows))]
const TOGGLE_COMMAND: &str = "mirax toggle";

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

    let head = widgets::Head {
        title: "Execução",
        icon: Some(Icon::Pulse),
        footnote: Some(TRAY_HINT),
        ..Default::default()
    };
    widgets::group_head(ui, head, |card| {
        card.row("Status", |ui| {
            if status.running {
                widgets::status_pill(ui, "Ativa", theme::pal().success, true);
            } else {
                widgets::status_pill(ui, "Parada", theme::pal().label_3, false);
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

    shortcut_card(ui, toasts);
}

/// Linux: o atalho é criado no ambiente (COSMIC) chamando `mirax toggle`.
#[cfg(not(windows))]
fn shortcut_card(ui: &mut Ui, toasts: &mut Toasts) {
    let head = widgets::Head {
        title: "Atalho de teclado",
        icon: Some(Icon::Keyboard),
        footnote: Some("Também existem mirax show e mirax hide."),
        ..Default::default()
    };
    widgets::group_head(ui, head, |card| {
        card.full(|ui| {
            ui.label(
                RichText::new(
                    "Para mostrar/esconder a mira durante o jogo, crie um atalho no \
                         COSMIC: Configurações › Teclado › Atalhos de teclado › Atalhos \
                         personalizados, com o comando:",
                )
                .color(theme::pal().label),
            );
            ui.horizontal(|ui| {
                egui::Frame::none()
                    .fill(theme::pal().field)
                    .rounding(6.0)
                    .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(TOGGLE_COMMAND)
                                .monospace()
                                .color(theme::pal().accent),
                        );
                    });
                if ui.add(widgets::button("Copiar")).clicked() {
                    ui.ctx().copy_text(TOGGLE_COMMAND.to_owned());
                    toasts.ok("Comando copiado.");
                }
            });
        });
    });
}

/// Windows: o próprio overlay registra os atalhos globais.
#[cfg(windows)]
fn shortcut_card(ui: &mut Ui, _toasts: &mut Toasts) {
    let head = widgets::Head {
        title: "Atalhos de teclado",
        icon: Some(Icon::Keyboard),
        footnote: Some(
            "Funcionam com o overlay ativo. Se outro programa já usar essas teclas, o \
             Mirax usa Ctrl+Alt+F9 e Ctrl+Alt+Shift+F9.",
        ),
        ..Default::default()
    };
    widgets::group_head(ui, head, |card| {
        for (keys, action) in [
            ("Win+F9", "Mostrar ou esconder a mira"),
            ("Win+Shift+F9", "Abrir o editor"),
        ] {
            card.row(action, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::Frame::none()
                        .fill(theme::pal().field)
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(keys).monospace().color(theme::pal().accent));
                        });
                });
            });
        }
    });
}
