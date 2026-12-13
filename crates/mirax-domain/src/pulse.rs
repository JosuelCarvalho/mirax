//! Pulso: efeito autônomo de "respiração" da mira.
//!
//! A mira expande e contrai suavemente num ciclo fixo. Este módulo só tem
//! funções puras: o tempo vem de fora (relógio injetado em quem anima), e
//! o resultado é uma expansão em pixels que [`crate::Geometry::build_expanded`]
//! aplica. Ponto único de junção para outras fontes de expansão (ex.: mira
//! dinâmica por entrada): basta somar a sua contribuição em pixels.

use crate::{crosshair::Crosshair, style::Param};

/// Parâmetros do pulso (fazem parte do estilo da mira).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub enabled: bool,
    /// Duração de um ciclo completo (expande e volta), em segundos.
    pub period: f32,
    /// Expansão máxima, em pixels da mira (antes da escala).
    pub amplitude: f32,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            enabled: false,
            period: 1.6,
            amplitude: 3.0,
        }
    }
}

/// O pulso está ligado e o estilo da mira o suporta?
pub fn is_active(c: &Crosshair) -> bool {
    c.pulse.enabled
        && c.style.uses(Param::Pulse)
        && c.pulse.period.is_finite()
        && c.pulse.period > 0.0
        && c.pulse.amplitude.is_finite()
        && c.pulse.amplitude > 0.0
}

/// Expansão máxima do pulso em pixels reais (já multiplicada pela escala);
/// 0 com o pulso desligado.
pub fn max_expansion_px(c: &Crosshair) -> f32 {
    if is_active(c) {
        c.pulse.amplitude * c.scale
    } else {
        0.0
    }
}

/// Expansão em pixels reais no instante `t` (segundos desde o início da
/// animação). Cosseno elevado: começa em 0, sobe suavemente até a amplitude
/// na metade do período e volta; sempre em `0..=max_expansion_px`.
pub fn expansion_px(c: &Crosshair, t: f32) -> f32 {
    if !is_active(c) || !t.is_finite() {
        return 0.0;
    }
    let phase = (t / c.pulse.period).rem_euclid(1.0);
    let wave = (1.0 - (std::f32::consts::TAU * phase).cos()) / 2.0;
    max_expansion_px(c) * wave
}

/// Quantiza uma expansão em pixels: com suavização, em 1/8 de pixel; sem
/// ela, em pixels inteiros (a geometria arredonda de qualquer jeito).
/// Quadros com o mesmo valor são idênticos, então quem anima pode pular o
/// redesenho. Vale para a soma de todas as fontes de expansão.
pub fn quantize_px(c: &Crosshair, expansion: f32) -> f32 {
    if !expansion.is_finite() || expansion <= 0.0 {
        return 0.0;
    }
    if c.antialias {
        (expansion * 8.0).round() / 8.0
    } else {
        expansion.round()
    }
}

/// Expansão do pulso no instante `t`, quantizada (ver [`quantize_px`]).
pub fn frame_expansion_px(c: &Crosshair, t: f32) -> f32 {
    quantize_px(c, expansion_px(c, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulsing() -> Crosshair {
        Crosshair {
            pulse: Pulse {
                enabled: true,
                period: 2.0,
                amplitude: 4.0,
            },
            ..Default::default()
        }
    }

    #[test]
    fn disabled_pulse_never_expands() {
        let c = Crosshair::default();
        assert!(!is_active(&c));
        assert_eq!(expansion_px(&c, 0.7), 0.0);
        assert_eq!(max_expansion_px(&c), 0.0);
    }

    #[test]
    fn follows_a_smooth_cycle() {
        let c = pulsing();
        assert!(expansion_px(&c, 0.0).abs() < 1e-6);
        assert!((expansion_px(&c, 1.0) - 4.0).abs() < 1e-5);
        assert!(expansion_px(&c, 2.0).abs() < 1e-5);
        assert!((expansion_px(&c, 0.5) - 2.0).abs() < 1e-5);
        // Periódica.
        assert!((expansion_px(&c, 0.3) - expansion_px(&c, 4.3)).abs() < 1e-4);
    }

    #[test]
    fn frame_expansion_is_quantized() {
        let mut c = pulsing();
        c.antialias = false;
        for i in 0..100 {
            let e = frame_expansion_px(&c, i as f32 * 0.05);
            assert_eq!(e, e.round());
        }
        c.antialias = true;
        let e = frame_expansion_px(&c, 0.37);
        assert_eq!(e * 8.0, (e * 8.0).round());
    }

    #[test]
    fn stays_within_bounds_and_scales() {
        let mut c = pulsing();
        c.scale = 1.5;
        for i in 0..200 {
            let e = expansion_px(&c, i as f32 * 0.037);
            assert!((0.0..=6.0 + 1e-5).contains(&e));
        }
        assert!((max_expansion_px(&c) - 6.0).abs() < 1e-6);
    }

    #[test]
    fn unsupported_styles_and_bad_values_do_not_pulse() {
        let mut c = pulsing();
        c.style = crate::CrosshairStyle::Dot;
        assert_eq!(expansion_px(&c, 1.0), 0.0);
        let mut c = pulsing();
        c.pulse.period = f32::NAN;
        assert_eq!(expansion_px(&c, 1.0), 0.0);
        assert_eq!(expansion_px(&pulsing(), f32::INFINITY), 0.0);
    }
}
