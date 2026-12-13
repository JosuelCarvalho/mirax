//! Miras de jogadores profissionais de CS2, no formato novo do jogo
//! (valores em pixels inteiros numa resolução de referência), e a
//! conversão para a `Crosshair` do Mirax.

mod data;

use crate::{crosshair::Crosshair, cs2_code::Cs2Crosshair};

/// Altura de tela em que a mira convertida tem o tamanho exato do jogo.
pub const REFERENCE_HEIGHT: f32 = 1080.0;

/// Mira de um pro como o CS2 a guarda (dados crus do jogo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cs2ProCrosshair {
    pub nick: &'static str,
    pub team: &'static str,
    /// Comprimento de cada braço, em pixels.
    pub length: u8,
    /// Largura dos braços, em pixels.
    pub thickness: u8,
    /// Espaço vazio entre o braço e a borda do braço perpendicular.
    pub gap: i8,
    /// 0 = sem contorno, 1 = contorno, 2 = meio contorno.
    pub outline: u8,
    pub outline_rgba: [u8; 4],
    pub dot: bool,
    pub t_style: bool,
    pub rgba: [u8; 4],
    /// Altura da tela em que o jogador usa a mira (o CS2 escala por ela).
    pub screen_height: u16,
    /// Código de compartilhamento do CS2 ("CS…"), colável no jogo.
    pub share_code: &'static str,
}

/// Time usado na tabela para jogadores sem equipe.
pub const FREE_AGENT: &str = "Free Agent";

/// Todos os pros conhecidos, ordenados por nickname.
pub fn cs2_pros() -> &'static [Cs2ProCrosshair] {
    data::PROS
}

impl Cs2ProCrosshair {
    /// Dados do jogo equivalentes, para reaproveitar a conversão do código
    /// de partilha. Estilos estáticos e dinâmicos viram cruz (ou T).
    pub fn to_cs2(&self) -> Cs2Crosshair {
        Cs2Crosshair {
            length: self.length,
            thickness: self.thickness,
            gap: i16::from(self.gap),
            outline: self.outline,
            outline_rgba: self.outline_rgba,
            dot: self.dot,
            t_style: self.t_style,
            dot_only: false,
            rgba: self.rgba,
            screen_height: self.screen_height,
        }
    }

    /// Converte para a mira do Mirax, com tamanho de referência 1080p
    /// (regras em [`Cs2Crosshair::to_crosshair`]).
    pub fn to_crosshair(&self) -> Crosshair {
        self.to_cs2().to_crosshair()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{color::Rgb, style::CrosshairStyle};

    fn pro(nick: &str) -> &'static Cs2ProCrosshair {
        cs2_pros().iter().find(|p| p.nick == nick).unwrap()
    }

    #[test]
    fn table_has_all_new_system_pros() {
        assert_eq!(cs2_pros().len(), 99);
        assert!(cs2_pros()
            .iter()
            .all(|p| p.share_code.starts_with("CS") && p.share_code.len() == 46));
        assert!(cs2_pros().iter().all(|p| p.screen_height > 0));
    }

    #[test]
    fn nicks_are_unique() {
        let mut nicks: Vec<_> = cs2_pros().iter().map(|p| p.nick).collect();
        nicks.sort_unstable();
        nicks.dedup();
        assert_eq!(nicks.len(), cs2_pros().len());
    }

    #[test]
    fn conversions_are_already_valid() {
        for p in cs2_pros() {
            let c = p.to_crosshair();
            // A conversão não pode depender do clamp para ficar válida.
            let thickness = f32::from(p.thickness);
            assert_eq!(c.thickness, thickness, "{}", p.nick);
            assert_eq!(c.length, f32::from(p.length), "{}", p.nick);
            assert_eq!(c.gap, f32::from(p.gap) + thickness / 2.0, "{}", p.nick);
            assert_eq!(c.clone().sanitized(), c, "{}", p.nick);
        }
    }

    #[test]
    fn converts_aleksib() {
        // 1080p, cruz verde sem contorno: tamanho idêntico ao do jogo.
        let c = pro("Aleksib").to_crosshair();
        assert_eq!(c.style, CrosshairStyle::Cross);
        assert_eq!(c.color, Rgb::new(50, 250, 50));
        assert_eq!(c.opacity, 1.0);
        assert_eq!((c.length, c.thickness, c.gap), (2.0, 2.0, 2.0));
        assert_eq!(c.scale, 1.0);
        assert!(!c.outline.enabled);
        assert!(!c.center_dot);
    }

    #[test]
    fn converts_matys_with_dot_outline_and_scale() {
        // gap -1 com espessura 5, ponto central, contorno, tela de 864 px.
        let c = pro("matys").to_crosshair();
        assert_eq!(c.gap, 1.5);
        assert!(c.center_dot);
        assert_eq!(c.dot_size, 5.0);
        assert!(c.outline.enabled);
        assert_eq!(c.outline.thickness, 1.0);
        assert_eq!(c.outline.color, Rgb::BLACK);
        assert_eq!(c.scale, 1.25);
    }

    #[test]
    fn half_outline_keeps_its_color() {
        let c = pro("karrigan").to_crosshair();
        assert!(c.outline.enabled);
        assert_eq!(c.outline.color, Rgb::new(0, 255, 40));
    }
}
