use crate::{color::Rgb, pulse::Pulse, style::CrosshairStyle, Param};

/// Faixas válidas de cada parâmetro. Fonte única da verdade: a interface
/// usa estes limites nos sliders e `Crosshair::sanitized` os aplica.
pub mod limits {
    use std::ops::RangeInclusive;

    pub const THICKNESS: RangeInclusive<f32> = 0.5..=12.0;
    pub const LENGTH: RangeInclusive<f32> = 0.0..=50.0;
    pub const GAP: RangeInclusive<f32> = -10.0..=40.0;
    pub const DOT_SIZE: RangeInclusive<f32> = 1.0..=16.0;
    pub const RADIUS: RangeInclusive<f32> = 2.0..=80.0;
    pub const OPACITY: RangeInclusive<f32> = 0.05..=1.0;
    pub const OUTLINE: RangeInclusive<f32> = 0.5..=4.0;
    pub const ROTATION: RangeInclusive<f32> = 0.0..=359.0;
    pub const SCALE: RangeInclusive<f32> = 0.25..=4.0;
    pub const OFFSET: RangeInclusive<i32> = -300..=300;
    /// Quantidade de arcos / pontos.
    pub const COUNT: RangeInclusive<u32> = 2..=12;
    /// Espaço angular entre os arcos, em graus.
    pub const SEGMENT_GAP: RangeInclusive<f32> = 0.0..=60.0;
    /// Período do pulso, em segundos.
    pub const PULSE_PERIOD: RangeInclusive<f32> = 0.4..=6.0;
    /// Amplitude do pulso, em pixels.
    pub const PULSE_AMPLITUDE: RangeInclusive<f32> = 0.5..=20.0;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub enabled: bool,
    pub thickness: f32,
    pub color: Rgb,
}

/// Quais braços da cruz são desenhados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arms {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Arms {
    pub const ALL: Self = Self {
        top: true,
        bottom: true,
        left: true,
        right: true,
    };
}

/// Deslocamento da mira em relação ao centro da tela, em pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Offset {
    pub x: i32,
    pub y: i32,
}

/// Entidade central: a descrição completa de uma mira.
#[derive(Debug, Clone, PartialEq)]
pub struct Crosshair {
    pub style: CrosshairStyle,
    pub color: Rgb,
    pub opacity: f32,
    pub thickness: f32,
    pub length: f32,
    pub gap: f32,
    pub dot_size: f32,
    pub radius: f32,
    /// Quantidade de arcos (`Segmented`) ou de pontos (`Scatter`).
    pub count: u32,
    /// Espaço angular entre os arcos, em graus (`Segmented`).
    pub segment_gap: f32,
    /// Efeito de pulso (respiração).
    pub pulse: Pulse,
    pub center_dot: bool,
    pub outline: Outline,
    /// Graus, sentido horário.
    pub rotation: f32,
    pub scale: f32,
    pub offset: Offset,
    pub arms: Arms,
    pub antialias: bool,
    /// Caminho de um PNG (estilo `Image`).
    pub image_path: Option<String>,
}

impl Default for Crosshair {
    fn default() -> Self {
        Self {
            style: CrosshairStyle::Cross,
            color: Rgb::CYAN,
            opacity: 1.0,
            thickness: 2.0,
            length: 6.0,
            gap: 3.0,
            dot_size: 3.0,
            radius: 10.0,
            count: 4,
            segment_gap: 20.0,
            pulse: Pulse::default(),
            center_dot: false,
            outline: Outline {
                enabled: true,
                thickness: 1.0,
                color: Rgb::BLACK,
            },
            rotation: 0.0,
            scale: 1.0,
            offset: Offset::default(),
            arms: Arms::ALL,
            antialias: false,
            image_path: None,
        }
    }
}

fn clamp_count(v: u32) -> u32 {
    v.clamp(*limits::COUNT.start(), *limits::COUNT.end())
}

fn clamp(v: f32, r: &std::ops::RangeInclusive<f32>) -> f32 {
    if v.is_finite() {
        v.clamp(*r.start(), *r.end())
    } else {
        *r.start()
    }
}

impl Crosshair {
    /// Garante a invariante: todos os valores dentro de `limits`.
    /// Toda mira que entra no sistema (arquivo, código, UI) passa por aqui.
    pub fn sanitized(mut self) -> Self {
        use limits::*;
        self.opacity = clamp(self.opacity, &OPACITY);
        self.thickness = clamp(self.thickness, &THICKNESS);
        self.length = clamp(self.length, &LENGTH);
        self.gap = clamp(self.gap, &GAP);
        self.dot_size = clamp(self.dot_size, &DOT_SIZE);
        self.radius = clamp(self.radius, &RADIUS);
        self.count = clamp_count(self.count);
        self.segment_gap = clamp(self.segment_gap, &SEGMENT_GAP);
        self.pulse.period = clamp(self.pulse.period, &PULSE_PERIOD);
        self.pulse.amplitude = clamp(self.pulse.amplitude, &PULSE_AMPLITUDE);
        self.outline.thickness = clamp(self.outline.thickness, &OUTLINE);
        self.rotation = if self.rotation.is_finite() {
            self.rotation.rem_euclid(360.0)
        } else {
            0.0
        };
        self.scale = clamp(self.scale, &SCALE);
        self.offset.x = self.offset.x.clamp(*OFFSET.start(), *OFFSET.end());
        self.offset.y = self.offset.y.clamp(*OFFSET.start(), *OFFSET.end());
        self.image_path = self.image_path.filter(|p| !p.trim().is_empty());
        self
    }

    /// O parâmetro é relevante para a configuração atual?
    pub fn uses(&self, param: Param) -> bool {
        match param {
            Param::DotSize => {
                self.style.uses(Param::DotSize)
                    || (self.center_dot && self.style.uses(Param::CenterDot))
            }
            other => self.style.uses(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitized_clamps_out_of_range_values() {
        let c = Crosshair {
            thickness: 999.0,
            opacity: -1.0,
            rotation: -90.0,
            scale: f32::NAN,
            offset: Offset {
                x: 10_000,
                y: -10_000,
            },
            ..Crosshair::default()
        }
        .sanitized();
        assert_eq!(c.thickness, *limits::THICKNESS.end());
        assert_eq!(c.opacity, *limits::OPACITY.start());
        assert_eq!(c.rotation, 270.0);
        assert_eq!(c.scale, *limits::SCALE.start());
        assert_eq!(c.offset, Offset { x: 300, y: -300 });
    }

    #[test]
    fn sanitized_clamps_new_fields() {
        let c = Crosshair {
            count: 99,
            segment_gap: f32::INFINITY,
            pulse: Pulse {
                enabled: true,
                period: f32::NAN,
                amplitude: -3.0,
            },
            ..Crosshair::default()
        }
        .sanitized();
        assert_eq!(c.count, *limits::COUNT.end());
        assert_eq!(c.segment_gap, *limits::SEGMENT_GAP.start());
        assert_eq!(c.pulse.period, *limits::PULSE_PERIOD.start());
        assert_eq!(c.pulse.amplitude, *limits::PULSE_AMPLITUDE.start());
        assert!(c.pulse.enabled);
        let c = Crosshair {
            count: 0,
            ..Crosshair::default()
        }
        .sanitized();
        assert_eq!(c.count, 2);
    }

    #[test]
    fn dot_size_is_relevant_when_center_dot_enabled() {
        let mut c = Crosshair::default();
        assert!(!c.uses(Param::DotSize));
        c.center_dot = true;
        assert!(c.uses(Param::DotSize));
    }
}
