//! Estado do processo de overlay visto pela interface (consultado
//! periodicamente pelo caso de uso; compartilhado entre barra e seção).

use std::time::{Duration, Instant};

use reticula_application::ControlOverlay;

use super::toast::Toasts;

const POLL_EVERY: Duration = Duration::from_secs(1);

pub struct OverlayStatus {
    pub running: bool,
    pub autostart: bool,
    last_poll: Instant,
}

impl OverlayStatus {
    pub fn new(uc: &ControlOverlay) -> Self {
        Self {
            running: uc.is_running(),
            autostart: uc.autostart_enabled(),
            last_poll: Instant::now(),
        }
    }

    /// Atualiza o status a cada segundo; agenda o próximo quadro.
    pub fn poll_if_due(&mut self, ctx: &eframe::egui::Context, uc: &ControlOverlay) {
        if self.last_poll.elapsed() >= POLL_EVERY {
            self.refresh(uc);
        }
        ctx.request_repaint_after(POLL_EVERY);
    }

    fn refresh(&mut self, uc: &ControlOverlay) {
        self.running = uc.is_running();
        self.last_poll = Instant::now();
    }

    pub fn start(&mut self, uc: &ControlOverlay, toasts: &mut Toasts) {
        match uc.start() {
            Ok(()) => toasts.ok("Overlay iniciado."),
            Err(e) => toasts.error(format!("Falha ao iniciar o overlay: {e}")),
        }
        self.refresh(uc);
    }

    pub fn stop(&mut self, uc: &ControlOverlay, toasts: &mut Toasts) {
        match uc.stop() {
            Ok(()) => toasts.ok("Overlay encerrado."),
            Err(e) => toasts.error(format!("Falha ao parar o overlay: {e}")),
        }
        self.refresh(uc);
    }

    pub fn set_autostart(&mut self, uc: &ControlOverlay, enabled: bool, toasts: &mut Toasts) {
        match uc.set_autostart(enabled) {
            Ok(()) => {
                self.autostart = enabled;
                toasts.ok(if enabled {
                    "O overlay será iniciado com a sessão."
                } else {
                    "Início automático desativado."
                });
            }
            Err(e) => toasts.error(format!("Não foi possível alterar o início automático: {e}")),
        }
    }
}
