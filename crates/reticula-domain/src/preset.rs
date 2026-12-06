use crate::{color::Rgb, crosshair::Crosshair, style::CrosshairStyle};

/// Mira salva com um nome.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: String,
    pub crosshair: Crosshair,
    /// Presets embutidos não podem ser apagados nem sobrescritos.
    pub builtin: bool,
}

impl Preset {
    pub fn user(name: impl Into<String>, crosshair: Crosshair) -> Self {
        Self {
            name: name.into(),
            crosshair,
            builtin: false,
        }
    }

    fn builtin(name: &str, crosshair: Crosshair) -> Self {
        Self {
            name: name.to_owned(),
            crosshair,
            builtin: true,
        }
    }
}

/// Coleção inicial que vem com o app.
pub fn builtin_presets() -> Vec<Preset> {
    let base = Crosshair::default();
    vec![
        Preset::builtin("Clássica ciano", base.clone()),
        Preset::builtin(
            "Cruz + ponto verde",
            Crosshair {
                color: Rgb::GREEN,
                center_dot: true,
                dot_size: 2.0,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "Ponto",
            Crosshair {
                style: CrosshairStyle::Dot,
                dot_size: 4.0,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "Círculo AWP",
            Crosshair {
                style: CrosshairStyle::Circle,
                radius: 12.0,
                thickness: 1.5,
                center_dot: true,
                dot_size: 2.0,
                antialias: true,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "X vermelho",
            Crosshair {
                style: CrosshairStyle::X,
                color: Rgb::RED,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "T amarelo",
            Crosshair {
                style: CrosshairStyle::T,
                color: Rgb::YELLOW,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "Chevron",
            Crosshair {
                style: CrosshairStyle::Chevron,
                length: 7.0,
                gap: 1.0,
                antialias: true,
                center_dot: true,
                dot_size: 2.0,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "Colchetes",
            Crosshair {
                style: CrosshairStyle::Brackets,
                radius: 12.0,
                length: 5.0,
                center_dot: true,
                dot_size: 2.0,
                ..base.clone()
            },
        ),
        Preset::builtin(
            "Losango magenta",
            Crosshair {
                style: CrosshairStyle::Diamond,
                color: Rgb::MAGENTA,
                radius: 8.0,
                thickness: 1.5,
                antialias: true,
                ..base
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_names_are_unique_and_marked() {
        let presets = builtin_presets();
        let mut names: Vec<_> = presets.iter().map(|p| p.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), presets.len());
        assert!(presets.iter().all(|p| p.builtin));
    }

    #[test]
    fn builtins_are_already_valid() {
        for p in builtin_presets() {
            assert_eq!(p.crosshair.clone().sanitized(), p.crosshair, "{}", p.name);
        }
    }
}
