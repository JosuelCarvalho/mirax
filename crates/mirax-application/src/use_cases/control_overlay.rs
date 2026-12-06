use std::sync::Arc;

use crate::{
    error::AppResult,
    ports::{Autostart, OverlayProcess},
};

/// Caso de uso: iniciar/parar o overlay e controlar o início automático.
pub struct ControlOverlay {
    process: Arc<dyn OverlayProcess>,
    autostart: Arc<dyn Autostart>,
}

impl ControlOverlay {
    pub fn new(process: Arc<dyn OverlayProcess>, autostart: Arc<dyn Autostart>) -> Self {
        Self { process, autostart }
    }

    pub fn is_running(&self) -> bool {
        self.process.is_running()
    }

    /// Idempotente: não abre um segundo overlay.
    pub fn start(&self) -> AppResult<()> {
        if !self.process.is_running() {
            self.process.start()?;
        }
        Ok(())
    }

    pub fn stop(&self) -> AppResult<()> {
        if self.process.is_running() {
            self.process.stop()?;
        }
        Ok(())
    }

    pub fn autostart_enabled(&self) -> bool {
        self.autostart.is_enabled()
    }

    pub fn set_autostart(&self, enabled: bool) -> AppResult<()> {
        Ok(self.autostart.set_enabled(enabled)?)
    }
}
