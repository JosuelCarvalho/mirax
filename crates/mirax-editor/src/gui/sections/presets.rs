//! Seção "Presets": salvar a mira atual com um nome e aplicar/apagar presets.

use eframe::egui::{self, pos2, vec2, Align, Align2, FontId, Layout, Rect, Rounding, Sense, Ui};
use mirax_application::ManagePresets;
use mirax_domain::{builtin_presets, Crosshair, Preset};

use crate::gui::{theme, thumbnails::Thumbnails, toast::Toasts, widgets};

const ROW_HEIGHT: f32 = 48.0;

enum Action {
    Apply(usize),
    AskDelete(String),
    Delete(String),
    CancelDelete,
}

pub struct PresetsSection {
    presets: Vec<Preset>,
    new_name: String,
    /// Preset aguardando confirmação para ser apagado.
    confirm_delete: Option<String>,
}

impl PresetsSection {
    pub fn new(uc: &ManagePresets, toasts: &mut Toasts) -> Self {
        let mut section = Self {
            presets: Vec::new(),
            new_name: String::new(),
            confirm_delete: None,
        };
        section.reload(uc, toasts);
        section
    }

    fn reload(&mut self, uc: &ManagePresets, toasts: &mut Toasts) {
        match uc.list() {
            Ok(list) => self.presets = list,
            Err(e) => {
                self.presets = builtin_presets();
                toasts.error(format!("Não foi possível ler os presets: {e}"));
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        uc: &ManagePresets,
        crosshair: &mut Crosshair,
        thumbs: &mut Thumbnails,
        toasts: &mut Toasts,
    ) {
        widgets::page_header(
            ui,
            "Presets",
            "Guarde suas miras com um nome e troque entre elas com um clique.",
        );

        let mut action = None;
        let user: Vec<usize> = (0..self.presets.len())
            .filter(|&i| !self.presets[i].builtin)
            .collect();
        let builtin: Vec<usize> = (0..self.presets.len())
            .filter(|&i| self.presets[i].builtin)
            .collect();

        widgets::group(ui, "Meus presets", None, |card| {
            if user.is_empty() {
                card.full(|ui| {
                    widgets::helper(
                        ui,
                        "Nenhum preset salvo ainda. Ajuste a mira e salve-a no cartão abaixo.",
                    );
                });
            }
            for &i in &user {
                card.full(|ui| {
                    if let Some(a) = self.preset_row(ui, i, crosshair, thumbs) {
                        action = Some(a);
                    }
                });
            }
        });

        widgets::group(ui, "Incluídos", None, |card| {
            for &i in &builtin {
                card.full(|ui| {
                    if let Some(a) = self.preset_row(ui, i, crosshair, thumbs) {
                        action = Some(a);
                    }
                });
            }
        });

        self.save_card(ui, uc, crosshair, toasts);

        // Libera miniaturas de presets que não existem mais.
        let names: Vec<String> = self.presets.iter().map(|p| preset_key(&p.name)).collect();
        thumbs.retain(|k| !k.starts_with("preset:") || names.iter().any(|n| n == k));

        match action {
            Some(Action::Apply(i)) => {
                let preset = &self.presets[i];
                *crosshair = preset.crosshair.clone();
                if !preset.builtin {
                    self.new_name = preset.name.clone();
                }
                toasts.ok(format!("Preset “{}” aplicado.", preset.name));
            }
            Some(Action::AskDelete(name)) => self.confirm_delete = Some(name),
            Some(Action::CancelDelete) => self.confirm_delete = None,
            Some(Action::Delete(name)) => {
                self.confirm_delete = None;
                match uc.delete(&name) {
                    Ok(()) => {
                        toasts.ok(format!("Preset “{name}” apagado."));
                        self.reload(uc, toasts);
                    }
                    Err(e) => toasts.error(e.to_string()),
                }
            }
            None => {}
        }
    }

    /// Cartão "Salvar mira atual" (no fim da página). Se o nome já existe,
    /// o botão vira "Substituir" e um aviso explica o que vai acontecer.
    fn save_card(
        &mut self,
        ui: &mut Ui,
        uc: &ManagePresets,
        crosshair: &Crosshair,
        toasts: &mut Toasts,
    ) {
        let name = self.new_name.trim().to_owned();
        let exists = self.presets.iter().any(|p| !p.builtin && p.name == name);
        let footnote =
            exists.then_some("Já existe um preset com esse nome. Salvar vai substituí-lo.");
        widgets::group(ui, "Salvar mira atual", footnote, |card| {
            card.full(|ui| {
                widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                    let can_save = !name.is_empty();
                    let label = if exists { "Substituir" } else { "Salvar" };
                    let clicked = ui
                        .add_enabled(can_save, widgets::primary_button(label))
                        .clicked();
                    let field = widgets::text_field(
                        ui,
                        &mut self.new_name,
                        widgets::Field {
                            hint: "Nome do preset",
                            ..Default::default()
                        },
                    );
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (clicked || enter) && can_save {
                        match uc.save(&self.new_name, crosshair) {
                            Ok(saved) => {
                                toasts.ok(format!("Preset “{}” salvo.", saved.name));
                                self.new_name.clear();
                                self.reload(uc, toasts);
                            }
                            Err(e) => toasts.error(e.to_string()),
                        }
                    }
                });
            });
        });
    }

    fn preset_row(
        &self,
        ui: &mut Ui,
        i: usize,
        crosshair: &Crosshair,
        thumbs: &mut Thumbnails,
    ) -> Option<Action> {
        let preset = &self.presets[i];
        let in_use = preset.crosshair == *crosshair;
        let mut action = None;

        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());

        widgets::describe(&response, eframe::egui::WidgetType::Button, &preset.name);
        widgets::focus_ring(ui, &response, rect, theme::RADIUS_CONTROL);
        // Miniatura sobre fundo escuro.
        let thumb = Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(40.0, 40.0));
        ui.painter().rect_filled(
            thumb,
            Rounding::same(theme::RADIUS_CONTROL),
            theme::THUMB_BG,
        );
        thumbs.paint(
            ui,
            &preset_key(&preset.name),
            &Thumbnails::preset_sample(&preset.crosshair),
            thumb.shrink(4.0),
        );

        ui.painter().text(
            pos2(
                thumb.right() + 12.0,
                rect.center().y - if in_use { 8.0 } else { 0.0 },
            ),
            Align2::LEFT_CENTER,
            &preset.name,
            FontId::proportional(theme::SIZE_BODY),
            if response.hovered() {
                theme::pal().accent_text
            } else {
                theme::pal().label
            },
        );
        if in_use {
            ui.painter().text(
                pos2(thumb.right() + 12.0, rect.center().y + 10.0),
                Align2::LEFT_CENTER,
                "Em uso",
                FontId::proportional(theme::SIZE_SMALL),
                theme::pal().accent_text,
            );
        }

        // Botões à direita.
        let buttons = Rect::from_min_max(pos2(rect.right() - 200.0, rect.top()), rect.max);
        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(buttons)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                if !preset.builtin {
                    if self.confirm_delete.as_deref() == Some(preset.name.as_str()) {
                        if ui.add(widgets::danger_button("Apagar")).clicked() {
                            action = Some(Action::Delete(preset.name.clone()));
                        }
                        if ui.add(widgets::button("Cancelar")).clicked() {
                            action = Some(Action::CancelDelete);
                        }
                    } else if ui
                        .add(widgets::button("Apagar"))
                        .on_hover_text("Apagar este preset (pede confirmação)")
                        .clicked()
                    {
                        action = Some(Action::AskDelete(preset.name.clone()));
                    }
                }
                if preset.builtin {
                    ui.label(
                        egui::RichText::new("Incluído")
                            .size(theme::SIZE_SMALL)
                            .color(theme::pal().label_3),
                    );
                }
            },
        );

        if action.is_none() && response.on_hover_text("Clique para aplicar").clicked() {
            action = Some(Action::Apply(i));
        }
        action
    }
}

fn preset_key(name: &str) -> String {
    format!("preset:{name}")
}
