//! # Infraestrutura
//!
//! Implementações concretas das portas definidas em `mirax-application`.
//! Nada aqui é conhecido pelo domínio nem pelos casos de uso.

mod atomic;
pub mod autostart;
mod dto;
pub mod editor_launcher;
pub mod images;
pub mod legacy;
pub mod paths;
pub mod pid_file;
pub mod presets_json;
pub mod process;
mod procfs;
pub mod renderer;
pub mod screenshots;
pub mod session_env;
pub mod share_codec;
pub mod state_json;
pub mod update;
pub mod watcher;

pub use autostart::DesktopFileAutostart;
pub use editor_launcher::ProcessEditorLauncher;
pub use images::ImageCrateLoader;
pub use paths::AppPaths;
pub use pid_file::PidFile;
pub use presets_json::JsonPresetRepository;
pub use process::PidFileOverlayProcess;
pub use renderer::TinySkiaRenderer;
pub use screenshots::SteamScreenshotFinder;
pub use share_codec::Base64ShareCodec;
pub use state_json::JsonStateRepository;
pub use update::{
    GitHubReleaseSource, JsonUpdatePrefsRepository, SelfUpdater, SystemClock, XdgLinkOpener,
};
pub use watcher::FileChangeDetector;
