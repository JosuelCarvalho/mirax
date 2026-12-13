//! Tema visual do Mirax, no estilo das diretrizes de interface da Apple:
//! minimalista, muito espaço em branco, cantos arredondados e uma única cor
//! de destaque (o ciano da marca). Existe em claro e escuro; por padrão
//! acompanha o sistema.
//!
//! - [`palette`]: cores semânticas ([`Palette`], [`LIGHT`], [`DARK`]).
//! - [`visuals`]: as `egui::Visuals` de cada tema, geradas da paleta.
//! - [`fonts`]: Inter embutida (Regular, Medium, Semibold).
//!
//! A paleta ativa é lida com [`pal`]. Ela é atualizada uma vez por quadro
//! por [`sync`], a partir do tema que o egui resolveu (preferência do
//! usuário ou tema do sistema).

mod fonts;
mod palette;
mod visuals;

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, vec2, Color32, FontId, Margin, TextStyle};
use mirax_application::ThemeChoice;

pub use fonts::{medium, semibold};
pub use palette::{mix, Palette, DARK, LIGHT};

// ------------------------------------------------------------------ paleta ativa

static DARK_MODE: AtomicBool = AtomicBool::new(true);

/// Paleta do tema em uso neste quadro.
pub fn pal() -> &'static Palette {
    if DARK_MODE.load(Ordering::Relaxed) {
        &DARK
    } else {
        &LIGHT
    }
}

/// Acento com transparência (preenchimentos de seleção).
pub fn accent_alpha(alpha: u8) -> Color32 {
    let a = pal().accent;
    Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), alpha)
}

/// Fundo fixo (sempre escuro) das miniaturas de miras: a mira é desenhada
/// para o jogo, então seus fundos de teste não mudam com o tema.
pub const THUMB_BG: Color32 = Color32::from_rgb(0x1a, 0x1c, 0x20);

// ------------------------------------------------------------------ métricas

/// Unidade da grade de espaçamento.
pub const GRID: f32 = 8.0;
/// Controles (botões, campos, segmentos).
pub const RADIUS_CONTROL: f32 = 8.0;
/// Cartões agrupados.
pub const RADIUS_CARD: f32 = 12.0;
/// Janelas, modais e a moldura da prévia.
pub const RADIUS_LARGE: f32 = 14.0;
/// Alvo mínimo de clique/toque.
pub const MIN_TARGET: f32 = 32.0;
/// Margem lateral do inspetor.
pub const INSPECTOR_MARGIN: f32 = 28.0;

/// Duração padrão das animações, em segundos.
const ANIMATION_TIME: f32 = 0.16;

// ------------------------------------------------------------------ tipografia

/// Escala tipográfica (tamanhos em pontos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    LargeTitle,
    Title,
    Headline,
    Body,
    Callout,
    Footnote,
    Caption,
}

impl Type {
    pub fn size(self) -> f32 {
        match self {
            Self::LargeTitle => 28.0,
            Self::Title => 20.0,
            Self::Headline => 15.0,
            Self::Body => SIZE_BODY,
            Self::Callout => 13.5,
            Self::Footnote => SIZE_SMALL,
            Self::Caption => 11.5,
        }
    }

    pub fn font(self) -> FontId {
        let family = match self {
            Self::LargeTitle | Self::Title | Self::Headline => semibold(),
            Self::Body | Self::Callout | Self::Footnote | Self::Caption => {
                egui::FontFamily::Proportional
            }
        };
        FontId::new(self.size(), family)
    }
}

/// Fonte da escala tipográfica.
pub fn font(kind: Type) -> FontId {
    kind.font()
}

/// Fonte de peso médio no tamanho dado (rótulos de controles).
pub fn medium_font(size: f32) -> FontId {
    FontId::new(size, medium())
}

/// Fonte seminegrito no tamanho dado.
pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, semibold())
}

pub const SIZE_BODY: f32 = 14.5;
/// Menor tamanho para texto informativo (Footnote).
pub const SIZE_SMALL: f32 = 12.5;

// ------------------------------------------------------------------ aparência

/// Preferências de aparência escolhidas pelo usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Appearance {
    pub theme: ThemeChoice,
    pub reduce_motion: bool,
}

/// Configuração inicial do contexto: fontes, estilos dos dois temas e
/// preferências de aparência. Chamar uma vez, na criação do app.
pub fn init(ctx: &egui::Context, appearance: Appearance) {
    fonts::install(ctx);
    visuals::install(ctx);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, Type::Footnote.font()),
            (TextStyle::Body, Type::Body.font()),
            (TextStyle::Button, medium_font(SIZE_BODY)),
            (TextStyle::Heading, Type::Title.font()),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();

        let s = &mut style.spacing;
        s.item_spacing = vec2(GRID, GRID);
        s.button_padding = vec2(14.0, 6.0);
        s.interact_size = vec2(40.0, MIN_TARGET);
        s.window_margin = Margin::same(2.0 * GRID);
        s.menu_margin = Margin::same(GRID);
        s.slider_rail_height = 4.0;
        s.icon_width = 18.0;
        s.icon_width_inner = 10.0;
        s.icon_spacing = 8.0;
        s.combo_width = 180.0;
        s.tooltip_width = 320.0;
    });
    set_appearance(ctx, appearance);
}

/// Aplica tema e "reduzir movimento".
pub fn set_appearance(ctx: &egui::Context, appearance: Appearance) {
    let (preference, system) = match appearance.theme {
        ThemeChoice::System => (
            egui::ThemePreference::System,
            egui::SystemTheme::SystemDefault,
        ),
        ThemeChoice::Light => (egui::ThemePreference::Light, egui::SystemTheme::Light),
        ThemeChoice::Dark => (egui::ThemePreference::Dark, egui::SystemTheme::Dark),
    };
    ctx.set_theme(preference);
    // Decorações da janela (Linux). No Windows, ver `title_bar`.
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(system));
    let time = if appearance.reduce_motion {
        0.0
    } else {
        ANIMATION_TIME
    };
    ctx.all_styles_mut(|style| style.animation_time = time);
    sync(ctx);
}

/// Atualiza a paleta ativa com o tema que o egui está usando. Chamar no
/// início de cada quadro. Devolve `true` se o tema é o escuro.
pub fn sync(ctx: &egui::Context) -> bool {
    let dark = ctx.style().visuals.dark_mode;
    DARK_MODE.store(dark, Ordering::Relaxed);
    dark
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frame(ctx: &egui::Context, system: egui::Theme) -> bool {
        let input = egui::RawInput {
            system_theme: Some(system),
            ..Default::default()
        };
        let _ = ctx.run(input, |_| {});
        sync(ctx)
    }

    /// "Sistema" segue o tema do sistema; "Claro" e "Escuro" o ignoram.
    /// A paleta ativa e as `Visuals` mudam junto.
    #[test]
    fn theme_choice_selects_light_or_dark() {
        let ctx = egui::Context::default();
        init(&ctx, Appearance::default());

        assert!(!run_frame(&ctx, egui::Theme::Light));
        assert_eq!(pal(), &LIGHT);
        assert_eq!(ctx.style().visuals.panel_fill, LIGHT.window);
        assert_eq!(
            ctx.style().visuals.widgets.inactive.weak_bg_fill,
            LIGHT.fill_1
        );

        assert!(run_frame(&ctx, egui::Theme::Dark));
        assert_eq!(pal(), &DARK);
        assert_eq!(ctx.style().visuals.panel_fill, DARK.window);

        set_appearance(
            &ctx,
            Appearance {
                theme: ThemeChoice::Light,
                reduce_motion: false,
            },
        );
        assert!(!run_frame(&ctx, egui::Theme::Dark));
        set_appearance(
            &ctx,
            Appearance {
                theme: ThemeChoice::Dark,
                reduce_motion: false,
            },
        );
        assert!(run_frame(&ctx, egui::Theme::Light));
    }

    #[test]
    fn reduce_motion_zeroes_animation_time() {
        let ctx = egui::Context::default();
        init(&ctx, Appearance::default());
        assert!(ctx.style().animation_time > 0.0);
        set_appearance(
            &ctx,
            Appearance {
                theme: ThemeChoice::System,
                reduce_motion: true,
            },
        );
        assert_eq!(ctx.style().animation_time, 0.0);
    }

    #[test]
    fn type_scale_has_a_readable_floor() {
        assert_eq!(Type::LargeTitle.size(), 28.0);
        assert_eq!(Type::Title.size(), 20.0);
        assert_eq!(Type::Headline.size(), 15.0);
        assert_eq!(Type::Body.size(), 14.5);
        assert_eq!(Type::Callout.size(), 13.5);
        assert_eq!(Type::Footnote.size(), 12.5);
        assert_eq!(Type::Caption.size(), 11.5);
    }
}
