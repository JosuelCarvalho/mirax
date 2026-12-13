//! `egui::Visuals` geradas a partir da paleta (uma para cada tema).

use eframe::egui::{self, style::HandleShape, vec2, Color32, Rounding, Shadow, Stroke, Visuals};

use super::{Palette, RADIUS_CARD, RADIUS_CONTROL, RADIUS_LARGE};

pub fn visuals(p: &Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = p.dark;
    v.override_text_color = None;
    v.panel_fill = p.window;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.card_stroke);
    v.window_rounding = Rounding::same(RADIUS_LARGE);
    v.menu_rounding = Rounding::same(RADIUS_CARD);
    let shadow = |dy: f32, blur: f32, alpha_dark: u8, alpha_light: u8| Shadow {
        offset: vec2(0.0, dy),
        blur,
        spread: 0.0,
        color: Color32::from_black_alpha(if p.dark { alpha_dark } else { alpha_light }),
    };
    v.window_shadow = shadow(8.0, 24.0, 110, 38);
    v.popup_shadow = shadow(4.0, 16.0, 90, 30);
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.card;
    v.code_bg_color = p.field;
    v.hyperlink_color = p.accent_text;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.selection.bg_fill = super::mix(p.card, p.accent, if p.dark { 0.45 } else { 0.30 });
    v.selection.stroke = Stroke::new(1.5_f32, p.accent);
    v.slider_trailing_fill = true;
    v.handle_shape = HandleShape::Circle;
    v.striped = false;
    v.indent_has_left_vline = false;
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent);

    let rounding = Rounding::same(RADIUS_CONTROL);
    let w = &mut v.widgets;

    w.noninteractive.bg_fill = p.card;
    w.noninteractive.weak_bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.separator);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.label);
    w.noninteractive.rounding = rounding;

    w.inactive.bg_fill = p.fill_1;
    w.inactive.weak_bg_fill = p.fill_1;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.label);
    w.inactive.rounding = rounding;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = p.fill_2;
    w.hovered.weak_bg_fill = p.fill_2;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, p.fill_4);
    w.hovered.fg_stroke = Stroke::new(1.5_f32, p.label);
    w.hovered.rounding = rounding;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.fill_3;
    w.active.weak_bg_fill = p.fill_3;
    w.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    w.active.fg_stroke = Stroke::new(2.0_f32, p.label);
    w.active.rounding = rounding;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.fill_2;
    w.open.weak_bg_fill = p.fill_2;
    w.open.bg_stroke = Stroke::new(1.0_f32, p.fill_4);
    w.open.fg_stroke = Stroke::new(1.0_f32, p.label);
    w.open.rounding = rounding;

    v
}

/// Aplica as duas `Visuals` (uma por tema) ao contexto.
pub fn install(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(&super::DARK));
    ctx.set_visuals_of(egui::Theme::Light, visuals(&super::LIGHT));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::theme::{DARK, LIGHT};

    #[test]
    fn visuals_follow_the_palette() {
        let (l, d) = (visuals(&LIGHT), visuals(&DARK));
        assert!(!l.dark_mode && d.dark_mode);
        assert_eq!(l.panel_fill, LIGHT.window);
        assert_eq!(d.panel_fill, DARK.window);
        assert_ne!(
            l.widgets.inactive.weak_bg_fill,
            d.widgets.inactive.weak_bg_fill
        );
        assert_eq!(l.extreme_bg_color, LIGHT.field);
    }
}
