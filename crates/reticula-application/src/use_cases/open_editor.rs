use std::sync::Arc;

use crate::{error::AppResult, ports::EditorLauncher};

/// Caso de uso: abrir o editor gráfico (ex.: "Abrir editor" na bandeja).
/// A garantia de instância única fica com a porta [`EditorLauncher`].
pub struct OpenEditor {
    launcher: Arc<dyn EditorLauncher>,
}

impl OpenEditor {
    pub fn new(launcher: Arc<dyn EditorLauncher>) -> Self {
        Self { launcher }
    }

    pub fn execute(&self) -> AppResult<()> {
        Ok(self.launcher.open()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::PortError;
    use crate::AppError;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct CountingLauncher {
        calls: AtomicUsize,
        fail: bool,
    }

    impl EditorLauncher for CountingLauncher {
        fn open(&self) -> Result<(), PortError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                Err(PortError::Io("sem binário".into()))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn delegates_to_launcher() {
        let launcher = Arc::new(CountingLauncher::default());
        let uc = OpenEditor::new(launcher.clone());
        uc.execute().unwrap();
        uc.execute().unwrap();
        assert_eq!(launcher.calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn propagates_port_errors() {
        let uc = OpenEditor::new(Arc::new(CountingLauncher {
            fail: true,
            ..Default::default()
        }));
        assert!(matches!(
            uc.execute(),
            Err(AppError::Port(PortError::Io(_)))
        ));
    }
}
