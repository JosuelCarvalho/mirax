//! # Domínio
//!
//! Camada mais interna da arquitetura: entidades, objetos de valor e regras
//! puras. Não conhece arquivos, Wayland, GUI nem formatos de serialização.

pub mod color;
pub mod crosshair;
pub mod geometry;
pub mod preset;
pub mod shape;
pub mod state;
pub mod style;

pub use color::Rgb;
pub use crosshair::{limits, Arms, Crosshair, Offset, Outline};
pub use geometry::Geometry;
pub use preset::{builtin_presets, Preset};
pub use shape::{Point, Shape};
pub use state::{AppState, OverlayState};
pub use style::{CrosshairStyle, Param};
