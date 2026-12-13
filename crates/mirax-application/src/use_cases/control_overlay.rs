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
        } else {
            self.process.cleanup_stale();
        }
        Ok(())
    }

    /// Encerra o overlay (se estiver rodando) e inicia de novo — por
    /// exemplo, para carregar uma versão recém-instalada.
    pub fn restart(&self) -> AppResult<()> {
        self.stop()?;
        self.process.start()?;
        Ok(())
    }

    pub fn autostart_enabled(&self) -> bool {
        self.autostart.is_enabled()
    }

    pub fn set_autostart(&self, enabled: bool) -> AppResult<()> {
        Ok(self.autostart.set_enabled(enabled)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::PortError;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeProcess {
        running: Mutex<bool>,
        log: Mutex<Vec<&'static str>>,
    }

    impl OverlayProcess for FakeProcess {
        fn is_running(&self) -> bool {
            *self.running.lock().unwrap()
        }
        fn start(&self) -> Result<(), PortError> {
            self.log.lock().unwrap().push("start");
            *self.running.lock().unwrap() = true;
            Ok(())
        }
        fn stop(&self) -> Result<(), PortError> {
            self.log.lock().unwrap().push("stop");
            *self.running.lock().unwrap() = false;
            Ok(())
        }
        fn cleanup_stale(&self) {
            self.log.lock().unwrap().push("cleanup");
        }
    }

    struct NoAutostart;

    impl Autostart for NoAutostart {
        fn is_enabled(&self) -> bool {
            false
        }
        fn set_enabled(&self, _: bool) -> Result<(), PortError> {
            Ok(())
        }
    }

    #[test]
    fn restart_stops_running_overlay_and_starts_again() {
        let p = Arc::new(FakeProcess::default());
        let uc = ControlOverlay::new(p.clone(), Arc::new(NoAutostart));
        uc.restart().unwrap();
        assert_eq!(*p.log.lock().unwrap(), ["cleanup", "start"]);
        uc.restart().unwrap();
        assert_eq!(
            *p.log.lock().unwrap(),
            ["cleanup", "start", "stop", "start"]
        );
        assert!(uc.is_running());
    }

    #[test]
    fn stop_without_overlay_cleans_stale_files() {
        let p = Arc::new(FakeProcess::default());
        let uc = ControlOverlay::new(p.clone(), Arc::new(NoAutostart));
        uc.stop().unwrap();
        assert_eq!(*p.log.lock().unwrap(), ["cleanup"]);
    }
}
