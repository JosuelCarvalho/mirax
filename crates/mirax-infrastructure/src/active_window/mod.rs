//! Janela em foco (porta `ActiveWindowSource`), uma implementação por
//! plataforma:
//!
//! - Windows: `GetForegroundWindow` + nome do executável (`windows`);
//! - Linux/Wayland: protocolos de lista de janelas do compositor
//!   (`wayland`), quando o compositor os tem.
//!
//! [`open`] devolve a fonte certa para esta plataforma. As fontes são
//! "preguiçosas": só abrem conexão/thread (Wayland) ou só consultam o
//! sistema (Windows) quando alguém pergunta pela janela em foco — com o
//! recurso desligado não há custo nenhum.

#[cfg(target_os = "linux")]
mod cosmic_protocol;
#[cfg(target_os = "linux")]
mod tracker;
#[cfg_attr(not(windows), allow(dead_code))]
mod uwp;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

use mirax_application::ActiveWindowSource;
#[cfg(not(any(target_os = "linux", windows)))]
use mirax_application::ActiveWindowSupport;

/// Fonte da janela em foco desta plataforma.
pub fn open() -> Arc<dyn ActiveWindowSource> {
    #[cfg(target_os = "linux")]
    return Arc::new(wayland::WaylandActiveWindow::default());
    #[cfg(windows)]
    return Arc::new(windows::WindowsActiveWindow::default());
    #[cfg(not(any(target_os = "linux", windows)))]
    return Arc::new(Unsupported);
}

/// Plataformas sem implementação.
#[cfg(not(any(target_os = "linux", windows)))]
struct Unsupported;

#[cfg(not(any(target_os = "linux", windows)))]
impl ActiveWindowSource for Unsupported {
    fn support(&self) -> ActiveWindowSupport {
        ActiveWindowSupport::Unavailable("Sistema sem suporte.".into())
    }
    fn active(&self) -> Option<mirax_domain::ActiveWindow> {
        None
    }
}
