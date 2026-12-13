//! Cartão "Aparência" (seção Overlay): tema e redução de movimento.

use eframe::egui::Ui;
use mirax_application::ThemeChoice;

use crate::gui::{theme::Appearance, widgets};

/// Devolve `true` quando o usuário mudou alguma opção.
pub fn ui(ui: &mut Ui, appearance: &mut Appearance) -> bool {
    let mut changed = false;
    widgets::group(
        ui,
        "Aparência",
        Some("Em “Sistema”, o Mirax acompanha o tema claro ou escuro do seu computador."),
        |card| {
            card.row("Tema", |ui| {
                changed |= widgets::segmented(
                    ui,
                    &mut appearance.theme,
                    &[
                        (ThemeChoice::System, "Sistema"),
                        (ThemeChoice::Light, "Claro"),
                        (ThemeChoice::Dark, "Escuro"),
                    ],
                );
            });
            changed |= card.toggle_with_help(
                "Reduzir movimento",
                Some("Desliga as animações da interface."),
                &mut appearance.reduce_motion,
            );
        },
    );
    changed
}
