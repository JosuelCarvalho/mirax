//! Interface gráfica (egui/eframe). Cada módulo tem uma responsabilidade e
//! conversa apenas com casos de uso — nunca com a infraestrutura.
//!
//! Layout: barra superior · navegação lateral · inspetor (seção atual) ·
//! pré-visualização ao vivo ocupando o restante da janela.

mod app;
mod overlay_status;
mod preview;
mod sections;
mod sidebar;
mod theme;
mod thumbnails;
mod toast;
mod toolbar;
mod undo;
mod widgets;

use crate::composition::Services;

pub use app::EditorApp;

/// Abre a janela do editor e bloqueia até ela ser fechada.
pub fn run(services: Services, startup_message: Option<String>) -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Retícula")
            .with_app_id("reticula")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Retícula",
        options,
        Box::new(move |cc| Ok(Box::new(EditorApp::new(cc, services, startup_message)))),
    )
}
