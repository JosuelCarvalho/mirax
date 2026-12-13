//! Seção "Partilhar": exportar a mira como código e importar códigos.

use eframe::egui::{self, vec2, Align, Layout, RichText, Ui};
use mirax_application::ShareCrosshair;
use mirax_domain::Crosshair;

use crate::gui::{theme, toast::Toasts, widgets};

#[derive(Default)]
pub struct ShareSection {
    import_text: String,
}

impl ShareSection {
    /// Copia o código da mira atual (botão ou Ctrl+C nesta seção).
    pub fn copy_code(ctx: &egui::Context, uc: &ShareCrosshair, c: &Crosshair, toasts: &mut Toasts) {
        ctx.copy_text(uc.export(c));
        toasts.ok("Código copiado para a área de transferência.");
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        uc: &ShareCrosshair,
        crosshair: &mut Crosshair,
        toasts: &mut Toasts,
    ) {
        widgets::page_header(
            ui,
            "Partilhar",
            "Envie sua mira como um código curto ou aplique o código de outra pessoa, inclusive o código de mira do CS2.",
        );

        let code = uc.export(crosshair);
        widgets::group(
            ui,
            "Código da mira atual",
            Some("Dica: com esta seção aberta, Ctrl+C também copia o código."),
            |card| {
                card.full(|ui| {
                    // `&mut &str` é um buffer somente leitura: dá para selecionar.
                    let mut view = code.as_str();
                    ui.add(
                        egui::TextEdit::singleline(&mut view)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .margin(vec2(8.0, 6.0)),
                    )
                    .on_hover_text("Selecione para copiar um trecho, ou use o botão abaixo.");
                    if ui.add(widgets::primary_button("Copiar código")).clicked() {
                        Self::copy_code(ui.ctx(), uc, crosshair, toasts);
                    }
                });
            },
        );

        widgets::group(
            ui,
            "Importar",
            Some("Também pela linha de comando: mirax code  ·  mirax import <CÓDIGO>"),
            |card| {
                card.full(|ui| {
                    ui.label(
                        RichText::new("Cole um código recebido (Mirax ou código de mira do CS2)")
                            .color(theme::TEXT),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_import = !self.import_text.trim().is_empty();
                        let clicked = ui
                            .add_enabled(can_import, widgets::button("Importar"))
                            .clicked();
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.import_text)
                                .hint_text("MRX1-… ou CS…")
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .margin(vec2(8.0, 6.0)),
                        );
                        let enter =
                            field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (clicked || enter) && can_import {
                            match uc.import(&self.import_text) {
                                Ok(c) => {
                                    *crosshair = c;
                                    self.import_text.clear();
                                    toasts.ok("Mira importada. Ctrl+Z desfaz.");
                                }
                                Err(e) => toasts.error(format!("Código inválido: {e}")),
                            }
                        }
                    });
                });
            },
        );
    }
}
