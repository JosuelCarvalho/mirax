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
    ActiveWindowSource, ActiveWindowSupport, AnimationClock, Autostart, Clock, CrosshairRenderer,
    DecodedImage, EditorLauncher, GlobalHotkeys, HotkeyAvailability, HotkeyReport,
    HotkeyReportRepository, ImageLoader, InputActivitySource, InputAvailability, InstallOutcome,
    LinkOpener, MonotonicClock, OverlayProcess, PortError, PresetRepository, ReleaseSource,
    RenderedImage, ScreenshotFinder, ShareCodec, StateRepository, ThemeChoice, UpdateInstaller,
    UpdatePrefs, UpdatePrefsRepository,
};
pub use use_cases::{
    check_for_updates::{CheckForUpdates, CHECK_INTERVAL_SECS},
    configure_updates::ConfigureUpdates,
    control_overlay::ControlOverlay,
    cycle_presets::{CyclePresets, Direction},
    edit_crosshair::EditCrosshair,
    install_update::InstallUpdate,
    manage_presets::ManagePresets,
    manage_profiles::ManageProfiles,
    open_editor::OpenEditor,
    preview_backgrounds::PreviewBackgrounds,
    resolve_game_profile::{ProfileResolution, ResolveGameProfile},
    run_shortcuts::{RunShortcuts, ShortcutOutcome},
    share_crosshair::ShareCrosshair,
    toggle_visibility::{ToggleVisibility, Visibility},
};
