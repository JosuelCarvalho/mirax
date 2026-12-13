//! # Infraestrutura
//!
//! Implementações concretas das portas definidas em `mirax-application`.
//! Nada aqui é conhecido pelo domínio nem pelos casos de uso.

pub mod active_window;
mod atomic;
pub mod autostart;
mod dto;
pub mod editor_launcher;
pub mod hotkeys;
pub mod images;
pub mod input;
pub mod legacy;
mod os_process;
pub mod paths;
pub mod pid_file;
/// Atalhos globais no Linux (portal GlobalShortcuts).
#[cfg(unix)]
pub mod portal_hotkeys;
pub mod presets_json;
pub mod process;
#[cfg(unix)]
mod procfs;
pub mod renderer;
pub mod screenshots;
/// Recuperação de `WAYLAND_DISPLAY` (só Linux; no Windows não há o que fazer).
#[cfg(unix)]
pub mod session_env;
pub mod share_codec;
pub mod state_json;
pub mod update;
pub mod watcher;
#[cfg(windows)]
mod win_registry;

pub use autostart::DesktopFileAutostart;
#[cfg(windows)]
pub use autostart::RegistryRunAutostart;
pub use editor_launcher::ProcessEditorLauncher;
pub use hotkeys::{JsonHotkeyReportRepository, UnavailableHotkeys};
pub use images::ImageCrateLoader;
#[cfg(target_os = "linux")]
pub use input::EvdevActivitySource;
pub use input::{open_input_source, probe_input_access, UnavailableActivitySource};
pub use paths::{AppPaths, Platform};
pub use pid_file::PidFile;
#[cfg(unix)]
pub use portal_hotkeys::PortalHotkeys;
pub use presets_json::JsonPresetRepository;
pub use process::PidFileOverlayProcess;
pub use renderer::TinySkiaRenderer;
pub use screenshots::SteamScreenshotFinder;
pub use share_codec::Base64ShareCodec;
pub use state_json::JsonStateRepository;
#[cfg(windows)]
pub use update::ShellLinkOpener;
pub use update::{
    GitHubReleaseSource, JsonUpdatePrefsRepository, SelfUpdater, SystemClock, XdgLinkOpener,
};
pub use watcher::FileChangeDetector;
