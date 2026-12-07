//! Tema visual: paleta neutra escura com um único acento (ciano do ícone),
//! tipografia legível e espaçamento numa grade de 8 pt.

use eframe::egui::{
    self, vec2, Color32, FontData, FontDefinitions, FontFamily, FontId, Margin, Rounding, Shadow,
    Stroke, TextStyle,
};

// ------------------------------------------------------------------ paleta

/// Acento único (mesmo ciano do ícone do app).
pub const ACCENT: Color32 = Color32::from_rgb(0x22, 0xe5, 0xff);
/// Texto sobre fundo de acento.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0b, 0x14, 0x18);

pub const BG_WINDOW: Color32 = Color32::from_rgb(0x16, 0x18, 0x1b);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x21);
pub const BG_INSPECTOR: Color32 = Color32::from_rgb(0x1f, 0x22, 0x26);
pub const CARD: Color32 = Color32::from_rgb(0x28, 0x2b, 0x30);
pub const CARD_STROKE: Color32 = Color32::from_rgb(0x32, 0x36, 0x3c);
pub const DIVIDER: Color32 = Color32::from_rgb(0x34, 0x38, 0x3e);
pub const CONTROL: Color32 = Color32::from_rgb(0x36, 0x3a, 0x41);
pub const CONTROL_HOVER: Color32 = Color32::from_rgb(0x40, 0x45, 0x4d);
pub const CONTROL_ACTIVE: Color32 = Color32::from_rgb(0x4a, 0x50, 0x59);
pub const FIELD: Color32 = Color32::from_rgb(0x14, 0x16, 0x19);

pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xea, 0xed);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9b, 0xa1, 0xa9);
pub const TEXT_TERTIARY: Color32 = Color32::from_rgb(0x6c, 0x72, 0x7a);

pub const SUCCESS: Color32 = Color32::from_rgb(0x34, 0xc7, 0x59);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x5f, 0x57);
pub const WARNING: Color32 = Color32::from_rgb(0xff, 0xb3, 0x40);

// ------------------------------------------------------------------ métricas

/// Unidade da grade de espaçamento.
pub const GRID: f32 = 8.0;
pub const RADIUS_CARD: f32 = 10.0;
pub const RADIUS_CONTROL: f32 = 7.0;

pub const SIZE_BODY: f32 = 14.5;
pub const SIZE_SMALL: f32 = 12.5;
pub const SIZE_TITLE: f32 = 20.0;

/// Família seminegrito (fonte do sistema quando disponível).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Acento com transparência (preenchimentos de seleção).
pub fn accent_alpha(alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), alpha)
}

/// Mistura opaca de `a` com `b` (t = 0 → a, t = 1 → b). Previsível em
/// qualquer backend, ao contrário de cores translúcidas.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Aplica o tema do Mirax. O app é sempre escuro: o egui 0.29 segue o tema
/// do sistema por padrão e guarda um estilo para cada tema, então fixamos a
/// preferência em escuro e aplicamos o mesmo estilo aos dois (com o sistema
/// claro, o estilo claro padrão vazava nos botões e campos).
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);
    // Pede o tema escuro à janela (decorações no Linux). No Windows isso não
    // basta para a barra de título: ver `title_bar`.
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Dark));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(SIZE_SMALL)),
            (TextStyle::Body, FontId::proportional(SIZE_BODY)),
            (TextStyle::Button, FontId::proportional(SIZE_BODY)),
            (TextStyle::Heading, FontId::new(SIZE_TITLE, semibold())),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = vec2(GRID, GRID);
        s.button_padding = vec2(12.0, 5.0);
        s.interact_size = vec2(40.0, 28.0);
        s.window_margin = Margin::same(2.0 * GRID);
        s.menu_margin = Margin::same(GRID);
        s.slider_rail_height = 4.0;
        s.icon_width = 18.0;
        s.icon_width_inner = 10.0;
        s.icon_spacing = 8.0;
        s.combo_width = 180.0;
        s.tooltip_width = 320.0;

        style.visuals = visuals();
    });
}

fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.override_text_color = None;
    v.panel_fill = BG_WINDOW;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0_f32, CARD_STROKE);
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(RADIUS_CARD);
    v.window_shadow = Shadow {
        offset: vec2(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = Shadow {
        offset: vec2(0.0, 4.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(90),
    };
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = CARD;
    v.code_bg_color = FIELD;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = accent_alpha(150);
    v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.striped = false;
    v.indent_has_left_vline = false;

    let rounding = Rounding::same(RADIUS_CONTROL);
    let w = &mut v.widgets;

    w.noninteractive.bg_fill = CARD;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, DIVIDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.rounding = rounding;

    w.inactive.bg_fill = CONTROL;
    w.inactive.weak_bg_fill = CONTROL;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.inactive.rounding = rounding;
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = CONTROL_HOVER;
    w.hovered.weak_bg_fill = CONTROL_HOVER;
    w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(90));
    w.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT);
    w.hovered.rounding = rounding;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = CONTROL_ACTIVE;
    w.active.weak_bg_fill = CONTROL_ACTIVE;
    w.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    w.active.fg_stroke = Stroke::new(2.0_f32, TEXT);
    w.active.rounding = rounding;
    w.active.expansion = 0.0;

    w.open.bg_fill = CONTROL_HOVER;
    w.open.weak_bg_fill = CONTROL_HOVER;
    w.open.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(90));
    w.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.open.rounding = rounding;

    v
}

/// Usa uma fonte sem serifa do sistema, se houver (só leitura; nada é
/// embutido). Sem ela, cai nas fontes padrão do egui.
fn install_fonts(ctx: &egui::Context) {
    // (regular, seminegrito) — em ordem de preferência. No Windows, a
    // Segoe UI (fonte do sistema) e o fallback do egui para o resto.
    #[cfg(windows)]
    const CANDIDATES: [(&str, &str); 1] = [(
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\seguisb.ttf",
    )];
    #[cfg(not(windows))]
    const CANDIDATES: [(&str, &str); 5] = [
        (
            "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
            "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf",
        ),
        (
            "/usr/share/fonts/opentype/fira/FiraSans-Regular.otf",
            "/usr/share/fonts/opentype/fira/FiraSans-SemiBold.otf",
        ),
        (
            "/usr/share/fonts/truetype/open-sans/OpenSans-Regular.ttf",
            "/usr/share/fonts/truetype/open-sans/OpenSans-Semibold.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ),
    ];

    let mut fonts = FontDefinitions::default();
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let found = CANDIDATES.iter().find_map(|(regular, bold)| {
        let regular = std::fs::read(regular).ok()?;
        let bold = std::fs::read(bold).ok()?;
        Some((regular, bold))
    });

    let mut semibold_family = defaults.clone();
    if let Some((regular, bold)) = found {
        fonts
            .font_data
            .insert("sistema".into(), FontData::from_owned(regular));
        fonts
            .font_data
            .insert("sistema-semibold".into(), FontData::from_owned(bold));
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.insert(0, "sistema".into());
        }
        semibold_family.insert(0, "sistema-semibold".into());
    }
    fonts.families.insert(semibold(), semibold_family);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Com o sistema em tema claro, os widgets continuam com o estilo escuro
    /// do Mirax (antes, o egui trocava para o estilo claro padrão).
    #[test]
    fn system_light_theme_keeps_mirax_style() {
        let ctx = egui::Context::default();
        apply(&ctx);
        for system in [egui::Theme::Light, egui::Theme::Dark] {
            let input = egui::RawInput {
                system_theme: Some(system),
                ..Default::default()
            };
            let _ = ctx.run(input, |_| {});
            let style = ctx.style();
            assert!(style.visuals.dark_mode);
            assert_eq!(style.visuals.widgets.inactive.weak_bg_fill, CONTROL);
            assert_eq!(style.visuals.extreme_bg_color, FIELD);
            assert_eq!(style.spacing.interact_size, vec2(40.0, 28.0));
        }
    }
}
