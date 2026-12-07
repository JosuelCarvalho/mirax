//! Atualizador: consulta as GitHub Releases do Mirax, baixa o pacote certo
//! para o tipo de instalação, confere o SHA-256 e instala.
//!
//! Peças (cada uma testável sozinha):
//! - [`assets`] — contrato de nomes dos arquivos da release;
//! - [`checksum`] — leitura do `SHA256SUMS` e conferência dos downloads;
//! - [`github`] — [`GitHubReleaseSource`] e downloads HTTP (ureq + rustls);
//! - [`install_kind`] — de onde o programa está rodando (~/.local, /usr, dev);
//! - [`local`] — instala o `.tar.gz` em `~/.local` (troca atômica dos binários);
//! - [`deb`] — instala o `.deb` com `pkexec apt-get`;
//! - [`windows_setup`] — roda o `setup.exe` silencioso (Windows);
//! - [`installer`] — [`SelfUpdater`], que junta tudo atrás da porta
//!   `UpdateInstaller`;
//! - [`prefs_json`], [`clock`], [`links`] — adaptadores menores.

pub mod assets;
pub mod checksum;
pub mod clock;
pub mod deb;
pub mod github;
pub mod install_kind;
pub mod installer;
pub mod links;
#[cfg(unix)]
pub mod local;
pub mod prefs_json;
pub mod windows_setup;

pub use clock::SystemClock;
pub use github::GitHubReleaseSource;
pub use install_kind::InstallKind;
pub use installer::SelfUpdater;
#[cfg(windows)]
pub use links::ShellLinkOpener;
pub use links::XdgLinkOpener;
pub use prefs_json::JsonUpdatePrefsRepository;

/// Repositório no GitHub de onde vêm as releases.
pub const GITHUB_REPO: &str = "JosuelCarvalho/mirax";

/// User-Agent genérico (a API do GitHub exige um): só nome e versão do app.
pub fn user_agent() -> String {
    format!("mirax-updater/{}", env!("CARGO_PKG_VERSION"))
}
