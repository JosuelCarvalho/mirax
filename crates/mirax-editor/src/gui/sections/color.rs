//! Seção "Cor": cor principal, opacidade e contorno.

use eframe::egui::{self, pos2, vec2, Color32, CursorIcon, Rect, Rounding, Sense, Stroke, Ui};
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
    let (rect, response) =
        ui.allocate_exact_size(vec2(theme::MIN_TARGET, theme::MIN_TARGET), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let center = rect.center();
    widgets::describe(&response, egui::WidgetType::RadioButton, &rgb.to_hex());
    widgets::focus_ring(
        ui,
        &response,
        Rect::from_center_size(center, vec2(26.0, 26.0)),
        13.0,
    );
    let fill = to_color32(rgb);
    let fill = if ui.is_enabled() {
        fill
    } else {
        fill.gamma_multiply(0.4)
    };
    ui.painter().circle_filled(center, 10.0, fill);
    ui.painter()
        .circle_stroke(center, 10.0, Stroke::new(1.0_f32, theme::pal().fill_4));
    if selected {
        ui.painter()
            .circle_stroke(center, 12.5, Stroke::new(2.0_f32, theme::pal().label));
    } else if response.hovered() {
        ui.painter()
            .circle_stroke(center, 12.5, Stroke::new(1.0_f32, theme::pal().label_2));
    }
    response
}

/// Botão de cor com seletor próprio (quadrado de saturação/brilho + faixa
/// de matiz), no mesmo estilo do resto do app.
fn color_button(ui: &mut Ui, color: &mut Rgb) {
    let id = ui.make_persistent_id(("seletor-de-cor", color_slot(ui)));
    let (rect, response) =
        ui.allocate_exact_size(vec2(theme::MIN_TARGET, theme::MIN_TARGET), Sense::click());
    widgets::describe(&response, egui::WidgetType::Button, "Escolher qualquer cor");
    let swatch = Rect::from_center_size(rect.center(), vec2(26.0, 26.0));
    let open = ui.memory(|m| m.is_popup_open(id));
    ui.painter().rect_filled(
        swatch,
        Rounding::same(theme::RADIUS_CONTROL - 1.0),
        to_color32(*color),
    );
    let outline = if open || response.hovered() {
        theme::pal().label_2
    } else {
        theme::pal().fill_4
    };
    ui.painter().rect_stroke(
        swatch,
        Rounding::same(theme::RADIUS_CONTROL - 1.0),
        Stroke::new(1.0_f32, outline),
    );
    widgets::focus_ring(ui, &response, swatch, theme::RADIUS_CONTROL - 1.0);
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Escolher qualquer cor");
    egui::popup::popup_below_widget(
        ui,
        id,
        &response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| picker_ui(ui, id, color),
    );
}

/// Posição do botão dentro do cartão (ids distintos para vários botões).
fn color_slot(ui: &Ui) -> u64 {
    let r = ui.next_widget_position();
    (r.y as i64 as u64) << 20 ^ (r.x as i64 as u64)
}

const PICKER_WIDTH: f32 = 220.0;

fn picker_ui(ui: &mut Ui, id: egui::Id, color: &mut Rgb) {
    let key = id.with("hsv");
    let rgb = [color.r, color.g, color.b];
    // Guarda o matiz/saturação: em cinzas e preto o RGB os perde.
    let mut hsv: [f32; 3] = ui
        .data(|d| d.get_temp::<([f32; 3], [u8; 3])>(key))
        .filter(|(_, last)| *last == rgb)
        .map_or_else(|| rgb_to_hsv(rgb), |(hsv, _)| hsv);
    ui.set_width(PICKER_WIDTH);
    ui.spacing_mut().item_spacing.y = theme::GRID;
    let mut changed = false;

    // Quadrado: saturação (→) e brilho (↑).
    let (sv, sv_resp) = ui.allocate_exact_size(vec2(PICKER_WIDTH, 150.0), Sense::click_and_drag());
    let hue_color = hsv_to_color([hsv[0], 1.0, 1.0]);
    let mut mesh = egui::Mesh::default();
    for (pos, c) in [
        (sv.left_top(), Color32::WHITE),
        (sv.right_top(), hue_color),
        (sv.right_bottom(), Color32::BLACK),
        (sv.left_bottom(), Color32::BLACK),
    ] {
        mesh.colored_vertex(pos, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        sv,
        Rounding::same(theme::RADIUS_CONTROL),
        Stroke::new(1.0_f32, theme::pal().fill_4),
    );
    if sv_resp.is_pointer_button_down_on() {
        if let Some(p) = sv_resp.interact_pointer_pos() {
            hsv[1] = ((p.x - sv.left()) / sv.width()).clamp(0.0, 1.0);
            hsv[2] = 1.0 - ((p.y - sv.top()) / sv.height()).clamp(0.0, 1.0);
            changed = true;
        }
    }
    let knob = pos2(
        sv.left() + hsv[1] * sv.width(),
        sv.top() + (1.0 - hsv[2]) * sv.height(),
    );
    paint_knob(ui, knob, hsv_to_color(hsv));

    // Faixa de matiz.
    let (bar, bar_resp) = ui.allocate_exact_size(vec2(PICKER_WIDTH, 18.0), Sense::click_and_drag());
    let mut mesh = egui::Mesh::default();
    for i in 0..=6 {
        let x = bar.left() + bar.width() * i as f32 / 6.0;
        let c = hsv_to_color([i as f32 / 6.0, 1.0, 1.0]);
        mesh.colored_vertex(pos2(x, bar.top()), c);
        mesh.colored_vertex(pos2(x, bar.bottom()), c);
    }
    for i in 0..6u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    if bar_resp.is_pointer_button_down_on() {
        if let Some(p) = bar_resp.interact_pointer_pos() {
            hsv[0] = ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
            changed = true;
        }
    }
    paint_knob(
        ui,
        pos2(bar.left() + hsv[0] * bar.width(), bar.center().y),
        hsv_to_color([hsv[0], 1.0, 1.0]),
    );

    let new = if changed { hsv_to_rgb(hsv) } else { rgb };
    if changed {
        *color = Rgb::new(new[0], new[1], new[2]);
    }
    ui.data_mut(|d| d.insert_temp(key, (hsv, new)));
}

fn paint_knob(ui: &Ui, center: egui::Pos2, fill: Color32) {
    ui.painter().circle_filled(center, 8.0, fill);
    ui.painter()
        .circle_stroke(center, 8.0, Stroke::new(2.5_f32, Color32::WHITE));
    ui.painter().circle_stroke(
        center,
        9.5,
        Stroke::new(1.0_f32, Color32::from_black_alpha(70)),
    );
}

fn hsv_to_color(hsv: [f32; 3]) -> Color32 {
    let [r, g, b] = hsv_to_rgb(hsv);
    Color32::from_rgb(r, g, b)
}

/// HSV (cada canal de 0 a 1) para RGB de 8 bits.
fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    let h6 = (h.clamp(0.0, 1.0) * 6.0) % 6.0;
    let (i, f) = (h6.floor(), h6 - h6.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as u8 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r, g, b].map(|c| (c * 255.0).round() as u8)
}

fn rgb_to_hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    [h, if max == 0.0 { 0.0 } else { d / max }, max]
}

fn to_color32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip_is_stable() {
        for rgb in [
            [0, 0, 0],
            [255, 255, 255],
            [34, 229, 255],
            [200, 10, 90],
            [128, 128, 128],
        ] {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(rgb)), rgb);
        }
    }
}
