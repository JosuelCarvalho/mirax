//! Interface gráfica (egui/eframe). Cada módulo tem uma responsabilidade e
//! conversa apenas com casos de uso — nunca com a infraestrutura.
//!
//! Layout: barra superior · navegação lateral · inspetor (seção atual) ·
//! pré-visualização ao vivo ocupando o restante da janela.

mod app;
mod brand;
mod icons;
mod overlay_status;
mod platform;
mod preview;
mod scene_view;
mod sections;
mod sidebar;
mod theme;
mod thumbnails;
#[cfg(windows)]
mod title_bar;
mod toast;
mod toolbar;
mod undo;
mod widgets;

use crate::composition::Services;

pub use app::EditorApp;

/// Abre a janela do editor e bloqueia até ela ser fechada.
///
/// Renderizador: no Linux, o padrão do eframe (glow/OpenGL). No Windows,
/// primeiro o wgpu (Direct3D 12 — inclusive o WARP, renderizador em software
/// do Windows, quando não há GPU, como em muitas VMs, onde só existe o
/// OpenGL 1.1 genérico e o glow não abre); se falhar, tenta o glow.
///
/// O erro devolvido é só para exibir (no Windows ele junta as duas falhas).
pub fn run(services: Services, startup_message: Option<String>) -> Result<(), String> {
    #[cfg(windows)]
    {
        let Err(d3d) = run_with(
            services.clone(),
            startup_message.clone(),
            eframe::Renderer::Wgpu,
        ) else {
            return Ok(());
        };
        eprintln!("mirax: Direct3D indisponível ({d3d}); tentando OpenGL");
        eprintln!("mirax: adaptadores wgpu: {}", describe_wgpu_adapters());
        run_with(services, startup_message, eframe::Renderer::Glow).map_err(|gl| {
            eprintln!("mirax: OpenGL indisponível ({gl})");
            format!("Direct3D: {d3d}\nOpenGL: {gl}")
        })
    }
    #[cfg(not(windows))]
    run_with(services, startup_message, eframe::Renderer::default()).map_err(|e| e.to_string())
}

/// Lista os adaptadores que o wgpu enxerga (para o diagnóstico no stderr
/// quando o Direct3D falha).
#[cfg(windows)]
fn describe_wgpu_adapters() -> String {
    let instance = wgpu::Instance::default();
    let list: Vec<String> = instance
        .enumerate_adapters(wgpu::Backends::all())
        .iter()
        .map(|a| {
            let i = a.get_info();
            format!("{} ({:?}, {:?})", i.name, i.backend, i.device_type)
        })
        .collect();
    if list.is_empty() {
        "nenhum".to_owned()
    } else {
        list.join("; ")
    }
}

fn run_with(
    services: Services,
    startup_message: Option<String>,
    renderer: eframe::Renderer,
) -> eframe::Result<()> {
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Mirax")
        .with_app_id("mirax")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([960.0, 600.0]);
    if let Some(icon) = brand::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    eframe::run_native(
        "Mirax",
        options,
        Box::new(move |cc| Ok(Box::new(EditorApp::new(cc, services, startup_message)))),
    )
}
