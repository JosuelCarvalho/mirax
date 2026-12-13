//! Seção "Compartilhar": exportar a mira como código e importar códigos.

use eframe::egui::{self, Align, Layout, RichText, Ui};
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
            "Compartilhar",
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
                    widgets::text_field(
                        ui,
                        &mut view,
                        widgets::Field {
                            mono: true,
                            ..Default::default()
                        },
                    )
                    .on_hover_text("Selecione para copiar um trecho, ou use o botão abaixo.");
                    if ui.add(widgets::primary_button("Copiar código")).clicked() {
                        Self::copy_code(ui.ctx(), uc, crosshair, toasts);
                    }
                });
            },
        );

        widgets::group_with_help(
            ui,
            "Importar",
            Some(
                "Também funciona pelo terminal: “mirax code” mostra o código da mira atual \
                 e “mirax import <CÓDIGO>” aplica um código.",
            ),
            None,
            |card| {
                card.full(|ui| {
                    ui.label(
                        RichText::new("Cole um código recebido (Mirax ou do CS2)")
                            .color(theme::pal().label),
                    );
                    widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                        let can_import = !self.import_text.trim().is_empty();
                        let clicked = ui
                            .add_enabled(can_import, widgets::button("Importar"))
                            .clicked();
                        let field = widgets::text_field(
                            ui,
                            &mut self.import_text,
                            widgets::Field {
                                hint: "MRX1-… ou CS…",
                                mono: true,
                                ..Default::default()
                            },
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
                                Err(e) => toasts.error(import_error(&e.to_string())),
                            }
                        }
                    });
                });
            },
        );
    }
}

/// Mensagem do codec em frase de toast ("Não foi possível importar: …").
fn import_error(raw: &str) -> String {
    let reason = raw.strip_prefix("formato inválido: ").unwrap_or(raw);
    format!("Não foi possível importar: {reason}.")
}

#[cfg(test)]
mod tests {
    use super::import_error;

    #[test]
    fn import_error_drops_technical_prefix() {
        assert_eq!(
            import_error("formato inválido: código corrompido"),
            "Não foi possível importar: código corrompido."
        );
    }
}
