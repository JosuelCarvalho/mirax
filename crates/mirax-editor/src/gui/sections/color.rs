//! Seção "Cor": cor principal, opacidade e contorno.

use eframe::egui::{self, vec2, Color32, CursorIcon, Sense, Stroke, Ui};
use mirax_domain::{limits, Crosshair, Param, Rgb};

use crate::gui::{
    theme,
    widgets::{self, SliderSpec},
};

const SWATCHES: [(Rgb, &str); 6] = [
    (Rgb::CYAN, "Ciano"),
    (Rgb::GREEN, "Verde"),
    (Rgb::RED, "Vermelho"),
    (Rgb::YELLOW, "Amarelo"),
    (Rgb::MAGENTA, "Magenta"),
    (Rgb::WHITE, "Branco"),
];

const OUTLINE_SWATCHES: [(Rgb, &str); 2] = [(Rgb::BLACK, "Preto"), (Rgb::WHITE, "Branco")];

/// Guarda o texto do campo hexadecimal enquanto o usuário digita.
#[derive(Default)]
pub struct ColorSection {
    hex: String,
    hex_editing: bool,
}

impl ColorSection {
    pub fn ui(&mut self, ui: &mut Ui, c: &mut Crosshair) {
        widgets::page_header(
            ui,
            "Cor",
            "Cores vivas com contorno escuro se destacam em qualquer cenário.",
        );
        let d = Crosshair::default();

        if c.uses(Param::Color) {
            widgets::group(ui, "Cor da mira", None, |card| {
                card.row("Predefinidas", |ui| {
                    for (rgb, name) in SWATCHES {
                        if swatch(ui, rgb, c.color == rgb)
                            .on_hover_text(name)
                            .clicked()
                        {
                            c.color = rgb;
                        }
                    }
                });
                card.row("Personalizada", |ui| {
                    color_button(ui, &mut c.color);
                    self.hex_field(ui, &mut c.color);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::reset_button(ui, c.color != d.color) {
                            c.color = d.color;
                        }
                    });
                });
                card.slider(
                    "Opacidade",
                    &mut c.opacity,
                    SliderSpec::percent(limits::OPACITY, d.opacity),
                );
            });
        } else {
            widgets::group(
                ui,
                "Imagem",
                Some("O estilo Imagem usa as cores do próprio PNG."),
                |card| {
                    card.slider(
                        "Opacidade",
                        &mut c.opacity,
                        SliderSpec::percent(limits::OPACITY, d.opacity),
                    );
                },
            );
        }

        if c.uses(Param::Outline) {
            widgets::group(
                ui,
                "Contorno",
                Some("Um contorno fino mantém a mira legível sobre fundos claros e escuros."),
                |card| {
                    card.toggle("Contorno", &mut c.outline.enabled);
                    let enabled = c.outline.enabled;
                    card.slider_if(
                        enabled,
                        "Espessura",
                        &mut c.outline.thickness,
                        SliderSpec::px(limits::OUTLINE, d.outline.thickness),
                    );
                    card.row("Cor", |ui| {
                        ui.add_enabled_ui(enabled, |ui| {
                            for (rgb, name) in OUTLINE_SWATCHES {
                                if swatch(ui, rgb, c.outline.color == rgb)
                                    .on_hover_text(name)
                                    .clicked()
                                {
                                    c.outline.color = rgb;
                                }
                            }
                            color_button(ui, &mut c.outline.color);
                            ui.label(
                                egui::RichText::new(c.outline.color.to_hex())
                                    .monospace()
                                    .color(theme::pal().label_2),
                            );
                        });
                    });
                },
            );
        }
    }

    fn hex_field(&mut self, ui: &mut Ui, color: &mut Rgb) {
        if !self.hex_editing {
            self.hex = color.to_hex();
        }
        let invalid = Rgb::from_hex(&self.hex).is_none();
        let response = widgets::text_field(
            ui,
            &mut self.hex,
            widgets::Field {
                mono: true,
                width: Some(92.0),
                invalid,
                char_limit: Some(7),
                ..Default::default()
            },
        );
        self.hex_editing = response.has_focus();
        if response.changed() {
            if let Some(rgb) = Rgb::from_hex(&self.hex) {
                *color = rgb;
            }
        }
        if Rgb::from_hex(&self.hex).is_none() {
            response.on_hover_text("Use o formato #rrggbb, por exemplo #22e5ff.");
        }
    }
}

/// Amostra de cor redonda; anel quando selecionada.
fn swatch(ui: &mut Ui, rgb: Rgb, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let center = rect.center();
    let fill = to_color32(rgb);
    let fill = if ui.is_enabled() {
        fill
    } else {
        fill.gamma_multiply(0.4)
    };
    ui.painter().circle_filled(center, 10.0, fill);
    ui.painter().circle_stroke(
        center,
        10.0,
        Stroke::new(1.0_f32, Color32::from_white_alpha(40)),
    );
    if selected {
        ui.painter()
            .circle_stroke(center, 12.5, Stroke::new(2.0_f32, theme::pal().label));
    } else if response.hovered() {
        ui.painter()
            .circle_stroke(center, 12.5, Stroke::new(1.0_f32, theme::pal().label_2));
    }
    response
}

fn color_button(ui: &mut Ui, color: &mut Rgb) {
    let mut rgb = [color.r, color.g, color.b];
    if ui
        .color_edit_button_srgb(&mut rgb)
        .on_hover_text("Escolher qualquer cor")
        .changed()
    {
        *color = Rgb::new(rgb[0], rgb[1], rgb[2]);
    }
}

fn to_color32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}
