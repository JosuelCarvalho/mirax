//! # Domínio
//!
//! Camada mais interna da arquitetura: entidades, objetos de valor e regras
//! puras. Não conhece arquivos, Wayland, GUI nem formatos de serialização.

pub mod color;
pub mod crosshair;
pub mod cs2_code;
pub mod cs2_pros;
pub mod dynamic;
pub mod geometry;
pub mod preset;
pub mod profile;
pub mod pulse;
pub mod release;
pub mod shape;
pub mod shortcut;
pub mod state;
pub mod style;
pub mod version;

pub use color::Rgb;
pub use crosshair::{limits, Arms, Crosshair, Offset, Outline};
pub use cs2_code::{decode_cs2_share_code, Cs2CodeError, Cs2Crosshair};
pub use cs2_pros::{cs2_pros, Cs2ProCrosshair};
pub use dynamic::{DynamicAnimator, DynamicCrosshair, InputActivity};
pub use geometry::Geometry;
pub use preset::{builtin_presets, Preset};
pub use profile::{ActiveWindow, GameProfiles, ProfileRule};
pub use pulse::Pulse;
pub use release::{ReleaseAsset, ReleaseInfo};
pub use shape::{Point, Shape};
pub use shortcut::{Key, Shortcut, ShortcutAction, ShortcutError, ShortcutParseError, Shortcuts};
pub use state::{AppState, OverlayState};
pub use style::{CrosshairStyle, Param};
pub use version::{Version, VersionParseError};
