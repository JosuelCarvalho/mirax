//! Objetos de transferência (formato em disco / código de partilha).
//! Mantêm o domínio livre de `serde` e permitem evoluir o formato:
//! campos ausentes recebem o valor padrão (`#[serde(default)]`).

use mirax_domain::{
    AppState, Arms, Crosshair, CrosshairStyle, GameProfiles, Offset, Outline, OverlayState, Preset,
    ProfileRule, Rgb,
};
use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OutlineDto {
    pub enabled: bool,
    pub thickness: f32,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArmsDto {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CrosshairDto {
    pub style: String,
    pub color: String,
    pub opacity: f32,
    pub thickness: f32,
    pub length: f32,
    pub gap: f32,
    pub dot_size: f32,
    pub radius: f32,
    pub center_dot: bool,
    pub outline: OutlineDto,
    pub rotation: f32,
    pub scale: f32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub arms: ArmsDto,
    pub antialias: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_path: Option<String>,
}

impl Default for OutlineDto {
    fn default() -> Self {
        CrosshairDto::default().outline
    }
}

impl Default for ArmsDto {
    fn default() -> Self {
        CrosshairDto::default().arms
    }
}

impl Default for CrosshairDto {
    fn default() -> Self {
        (&Crosshair::default()).into()
    }
}

impl From<&Crosshair> for CrosshairDto {
    fn from(c: &Crosshair) -> Self {
        Self {
            style: c.style.id().to_owned(),
            color: c.color.to_hex(),
            opacity: c.opacity,
            thickness: c.thickness,
            length: c.length,
            gap: c.gap,
            dot_size: c.dot_size,
            radius: c.radius,
            center_dot: c.center_dot,
            outline: OutlineDto {
                enabled: c.outline.enabled,
                thickness: c.outline.thickness,
                color: c.outline.color.to_hex(),
            },
            rotation: c.rotation,
            scale: c.scale,
            offset_x: c.offset.x,
            offset_y: c.offset.y,
            arms: ArmsDto {
                top: c.arms.top,
                bottom: c.arms.bottom,
                left: c.arms.left,
                right: c.arms.right,
            },
            antialias: c.antialias,
            image_path: c.image_path.clone(),
        }
    }
}

impl From<CrosshairDto> for Crosshair {
    fn from(d: CrosshairDto) -> Self {
        let def = Crosshair::default();
        Crosshair {
            style: CrosshairStyle::from_id(&d.style).unwrap_or(def.style),
            color: Rgb::from_hex(&d.color).unwrap_or(def.color),
            opacity: d.opacity,
            thickness: d.thickness,
            length: d.length,
            gap: d.gap,
            dot_size: d.dot_size,
            radius: d.radius,
            center_dot: d.center_dot,
            outline: Outline {
                enabled: d.outline.enabled,
                thickness: d.outline.thickness,
                color: Rgb::from_hex(&d.outline.color).unwrap_or(def.outline.color),
            },
            rotation: d.rotation,
            scale: d.scale,
            offset: Offset {
                x: d.offset_x,
                y: d.offset_y,
            },
            arms: Arms {
                top: d.arms.top,
                bottom: d.arms.bottom,
                left: d.arms.left,
                right: d.arms.right,
            },
            antialias: d.antialias,
            image_path: d.image_path,
        }
        .sanitized()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayDto {
    pub visible: bool,
}

impl Default for OverlayDto {
    fn default() -> Self {
        Self {
            visible: OverlayState::default().visible,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRuleDto {
    pub pattern: String,
    pub preset: String,
}

/// Perfis por jogo. Ausente em `state.json` antigos (anteriores à 0.2):
/// `#[serde(default)]` no campo de `StateDto` cai no padrão (desligado, sem regras).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilesDto {
    pub enabled: bool,
    pub rules: Vec<ProfileRuleDto>,
}

impl From<&GameProfiles> for ProfilesDto {
    fn from(p: &GameProfiles) -> Self {
        Self {
            enabled: p.enabled,
            rules: p
                .rules
                .iter()
                .map(|r| ProfileRuleDto {
                    pattern: r.pattern.clone(),
                    preset: r.preset.clone(),
                })
                .collect(),
        }
    }
}

impl From<ProfilesDto> for GameProfiles {
    fn from(d: ProfilesDto) -> Self {
        GameProfiles {
            enabled: d.enabled,
            rules: d
                .rules
                .into_iter()
                .map(|r| ProfileRule::new(r.pattern, r.preset))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StateDto {
    pub version: u32,
    pub crosshair: CrosshairDto,
    pub overlay: OverlayDto,
    pub profiles: ProfilesDto,
}

impl From<&AppState> for StateDto {
    fn from(s: &AppState) -> Self {
        Self {
            version: FORMAT_VERSION,
            crosshair: (&s.crosshair).into(),
            overlay: OverlayDto {
                visible: s.overlay.visible,
            },
            profiles: (&s.profiles).into(),
        }
    }
}

impl From<StateDto> for AppState {
    fn from(d: StateDto) -> Self {
        AppState {
            crosshair: d.crosshair.into(),
            overlay: OverlayState {
                visible: d.overlay.visible,
            },
            profiles: d.profiles.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetDto {
    pub name: String,
    pub crosshair: CrosshairDto,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetsDto {
    pub version: u32,
    pub presets: Vec<PresetDto>,
}

impl From<PresetDto> for Preset {
    fn from(d: PresetDto) -> Self {
        Preset::user(d.name, d.crosshair.into())
    }
}

impl From<&Preset> for PresetDto {
    fn from(p: &Preset) -> Self {
        Self {
            name: p.name.clone(),
            crosshair: (&p.crosshair).into(),
        }
    }
}
