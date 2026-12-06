//! # Aplicação
//!
//! Casos de uso que orquestram o domínio. Dependem apenas de **portas**
//! (traits em [`ports`]); as implementações concretas vivem na camada de
//! infraestrutura e são injetadas pela raiz de composição de cada binário.

pub mod error;
pub mod ports;
pub mod use_cases;

pub use error::{AppError, AppResult};
pub use ports::{
    Autostart, CrosshairRenderer, EditorLauncher, OverlayProcess, PortError, PresetRepository,
    RenderedImage, ShareCodec, StateRepository,
};
pub use use_cases::{
    control_overlay::ControlOverlay,
    edit_crosshair::EditCrosshair,
    manage_presets::ManagePresets,
    open_editor::OpenEditor,
    share_crosshair::ShareCrosshair,
    toggle_visibility::{ToggleVisibility, Visibility},
};
