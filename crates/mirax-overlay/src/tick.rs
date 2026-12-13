//! O que o laço de eventos (Wayland ou Win32) faz a cada verificação
//! periódica — a mesma regra nas duas plataformas.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::controller::OverlayController;
use crate::frame::Frame;

/// O que o laço deve fazer após cada verificação periódica.
pub enum Tick {
    /// Nada mudou.
    Idle,
    /// Há um novo quadro para exibir.
    Redraw(Frame),
    /// Encerrar o overlay de forma limpa.
    Quit,
}

/// Uma verificação: "Sair" na bandeja, arquivo de PID removido (pedido de
/// parada do editor) ou mudança no estado.
pub fn next(controller: &mut OverlayController, pid_file: &Path, quit: &AtomicBool) -> Tick {
    if quit.load(Ordering::SeqCst) {
        eprintln!("mirax-overlay: \"Sair\" escolhido na bandeja; encerrando");
        return Tick::Quit;
    }
    if !pid_file.exists() {
        eprintln!("mirax-overlay: arquivo de PID removido; encerrando");
        return Tick::Quit;
    }
    if let Some(frame) = controller.poll() {
        return Tick::Redraw(frame);
    }
    match controller.animate() {
        Some(frame) => Tick::Redraw(frame),
        None => Tick::Idle,
    }
}
