//! Paleta semântica do Mirax, em duas versões (clara e escura). Os nomes
//! dizem o papel da cor, não o valor: nenhum widget usa cores soltas.
//!
//! Camadas, do fundo para a frente: `window` (área da prévia), `sidebar`,
//! `grouped` (fundo do inspetor), `card` (cartões agrupados) e `field`
//! (campos de texto). Materiais "translúcidos" são simulados com cores
//! opacas, para ficarem iguais em qualquer backend gráfico.
//!
//! Uma única cor de destaque: o ciano da marca. No tema claro ele fica mais
//! escuro para manter contraste mínimo de 3:1 com as superfícies.

use eframe::egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,

    /// Fundo da área da prévia.
    pub window: Color32,
    pub sidebar: Color32,
    /// Fundo do inspetor (sob os cartões).
    pub grouped: Color32,
    pub card: Color32,
    /// Fundo de campos de texto e de miniaturas encaixadas em cartões.
    pub field: Color32,

    /// Preenchimentos de controles: repouso, passar o mouse, pressionado e
    /// ênfase (do mais fraco ao mais forte).
    pub fill_1: Color32,
    pub fill_2: Color32,
    pub fill_3: Color32,
    pub fill_4: Color32,
    pub separator: Color32,
    pub card_stroke: Color32,

    /// Rótulos, do mais forte ao mais discreto. Os três primeiros têm
    /// contraste mínimo de 4,5:1 com todas as superfícies; o quarto serve a
    /// itens desativados e dicas de campo.
    pub label: Color32,
    pub label_2: Color32,
    pub label_3: Color32,
    pub label_4: Color32,

    /// Cor de destaque (preenchimentos, anéis, controles ligados).
    pub accent: Color32,
    /// Destaque para texto pequeno sobre superfícies (contraste ≥ 4,5:1).
    pub accent_text: Color32,
    /// Texto sobre fundo de destaque.
    pub on_accent: Color32,

    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const DARK: Palette = Palette {
    dark: true,
    window: rgb(0x16181b),
    sidebar: rgb(0x1b1d21),
    grouped: rgb(0x1f2226),
    card: rgb(0x282b30),
    field: rgb(0x14161a),
    fill_1: rgb(0x363a41),
    fill_2: rgb(0x40454d),
    fill_3: rgb(0x4a5059),
    fill_4: rgb(0x5a626d),
    separator: rgb(0x34383e),
    card_stroke: rgb(0x32363c),
    label: rgb(0xe8eaed),
    label_2: rgb(0xaab0b8),
    label_3: rgb(0x9298a2),
    label_4: rgb(0x6c727a),
    accent: rgb(0x22e5ff),
    accent_text: rgb(0x22e5ff),
    on_accent: rgb(0x0b1418),
    success: rgb(0x34c759),
    danger: rgb(0xff5f57),
    warning: rgb(0xffb340),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    window: rgb(0xeceef2),
    sidebar: rgb(0xe6e8ed),
    grouped: rgb(0xf4f5f8),
    card: rgb(0xffffff),
    field: rgb(0xf1f2f5),
    fill_1: rgb(0xeceef2),
    fill_2: rgb(0xe1e4ea),
    fill_3: rgb(0xd5d9e0),
    fill_4: rgb(0xc3c8d1),
    separator: rgb(0xdadde4),
    card_stroke: rgb(0xe1e4e9),
    label: rgb(0x14161a),
    label_2: rgb(0x454a53),
    label_3: rgb(0x5a606a),
    label_4: rgb(0x8d939d),
    accent: rgb(0x008fa7),
    accent_text: rgb(0x007a90),
    on_accent: rgb(0x06161a),
    success: rgb(0x1f8a3b),
    danger: rgb(0xd70015),
    warning: rgb(0x9a5800),
};

#[cfg(test)]
impl Palette {
    /// Superfícies sobre as quais o texto aparece.
    pub fn surfaces(&self) -> [Color32; 5] {
        [
            self.window,
            self.sidebar,
            self.grouped,
            self.card,
            self.field,
        ]
    }
}

/// Luminância relativa (WCAG 2.x).
#[cfg(test)]
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// Razão de contraste WCAG entre duas cores opacas (de 1 a 21).
#[cfg(test)]
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Mistura opaca de `a` com `b` (t = 0 → a, t = 1 → b). Previsível em
/// qualquer backend, ao contrário de cores translúcidas.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_differ() {
        assert_ne!(LIGHT, DARK);
        for (l, d) in [
            (LIGHT.window, DARK.window),
            (LIGHT.card, DARK.card),
            (LIGHT.label, DARK.label),
            (LIGHT.accent, DARK.accent),
        ] {
            assert_ne!(l, d);
        }
        // Claro tem fundos mais claros que o texto; escuro, o inverso.
        assert!(luminance(LIGHT.card) > luminance(LIGHT.label));
        assert!(luminance(DARK.card) < luminance(DARK.label));
    }

    #[test]
    fn contrast_known_values() {
        let white = Color32::WHITE;
        let black = Color32::BLACK;
        assert!((contrast(white, black) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.001);
        assert!((contrast(black, white) - contrast(white, black)).abs() < 0.001);
    }

    #[test]
    fn labels_readable_on_every_surface() {
        for p in [LIGHT, DARK] {
            for surface in p.surfaces() {
                for (name, label) in [
                    ("label", p.label),
                    ("label_2", p.label_2),
                    ("label_3", p.label_3),
                ] {
                    let c = contrast(label, surface);
                    assert!(
                        c >= 4.5,
                        "{name} em {surface:?} (tema escuro: {}) tem contraste {c:.2}",
                        p.dark
                    );
                }
            }
        }
    }

    #[test]
    fn accent_has_enough_contrast() {
        for p in [LIGHT, DARK] {
            for surface in [p.card, p.grouped, p.window, p.sidebar] {
                let c = contrast(p.accent, surface);
                assert!(c >= 3.0, "accent {c:.2} (escuro: {})", p.dark);
            }
            assert!(contrast(p.accent_text, p.card) >= 4.5);
            assert!(contrast(p.accent_text, p.grouped) >= 4.5);
            assert!(contrast(p.on_accent, p.accent) >= 4.5);
        }
    }

    #[test]
    fn status_colors_visible_on_cards() {
        for p in [LIGHT, DARK] {
            for color in [p.success, p.danger, p.warning] {
                assert!(
                    contrast(color, p.card) >= 3.0,
                    "{color:?} escuro={}",
                    p.dark
                );
            }
        }
    }
}
