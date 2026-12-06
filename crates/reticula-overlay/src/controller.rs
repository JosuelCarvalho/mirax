//! Lógica de recarga do overlay, independente de Wayland (SRP).
//!
//! Sabe: ler o estado via caso de uso, rasterizar a mira e decidir se é
//! preciso um novo quadro. Não sabe: como o quadro chega à tela.

use std::sync::Arc;

use reticula_application::{CrosshairRenderer, EditCrosshair};
use reticula_domain::AppState;

use crate::frame::Frame;

/// Fonte de "o estado mudou?" — abstrai o detector de alterações em arquivo
/// para que o controlador seja testável.
pub trait ChangeSource {
    fn changed(&mut self) -> bool;
}

/// Interessado em saber quando o estado aplicado muda (ex.: a bandeja, que
/// atualiza o ícone e a marca "Mostrar mira"). Deve retornar rápido: é
/// chamado dentro do laço Wayland.
pub trait StateObserver {
    fn state_changed(&mut self, state: &AppState);
}

pub struct OverlayController {
    edit: EditCrosshair,
    renderer: Arc<dyn CrosshairRenderer>,
    changes: Box<dyn ChangeSource>,
    current: AppState,
    observers: Vec<Box<dyn StateObserver>>,
}

impl OverlayController {
    /// Carrega o estado inicial. Se a leitura falhar, usa o estado padrão
    /// (a mira padrão aparece em vez de o overlay não abrir).
    pub fn new(
        edit: EditCrosshair,
        renderer: Arc<dyn CrosshairRenderer>,
        changes: Box<dyn ChangeSource>,
    ) -> Self {
        let current = edit.current().unwrap_or_else(|e| {
            eprintln!(
                "reticula-overlay: não foi possível ler o estado ({e}); usando a mira padrão"
            );
            AppState::default()
        });
        Self {
            edit,
            renderer,
            changes,
            current,
            observers: Vec::new(),
        }
    }

    /// Estado atualmente exibido.
    pub fn state(&self) -> &AppState {
        &self.current
    }

    /// Registra um observador, notificado a cada mudança efetiva de estado.
    pub fn observe(&mut self, observer: Box<dyn StateObserver>) {
        self.observers.push(observer);
    }

    /// Quadro correspondente ao estado atual.
    pub fn frame(&self) -> Frame {
        let image = self.renderer.render(&self.current.crosshair);
        if self.current.overlay.visible {
            Frame::from_rgba_premultiplied(image.width, image.height, &image.rgba)
        } else {
            // Mantém o tamanho para não forçar reconfiguração da superfície.
            Frame::transparent(image.width, image.height)
        }
    }

    /// Verifica alterações. Devolve um novo quadro apenas se o estado
    /// efetivamente mudou; erros de leitura (ex.: arquivo sendo gravado)
    /// mantêm o estado anterior.
    pub fn poll(&mut self) -> Option<Frame> {
        if !self.changes.changed() {
            return None;
        }
        match self.edit.current() {
            Ok(state) if state != self.current => {
                self.current = state;
                for observer in &mut self.observers {
                    observer.state_changed(&self.current);
                }
                Some(self.frame())
            }
            Ok(_) => None,
            Err(e) => {
                eprintln!(
                    "reticula-overlay: falha ao recarregar o estado ({e}); mantendo o anterior"
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use reticula_application::{PortError, RenderedImage, StateRepository};
    use reticula_domain::Crosshair;

    #[derive(Default)]
    struct MemRepo(Mutex<AppState>);

    impl StateRepository for MemRepo {
        fn load(&self) -> Result<AppState, PortError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, state: &AppState) -> Result<(), PortError> {
            *self.0.lock().unwrap() = state.clone();
            Ok(())
        }
    }

    /// Renderizador falso: imagem 2x2 totalmente opaca (vermelha).
    struct SolidRenderer;
    impl CrosshairRenderer for SolidRenderer {
        fn render(&self, _: &Crosshair) -> RenderedImage {
            RenderedImage {
                width: 2,
                height: 2,
                rgba: [255, 0, 0, 255].repeat(4),
            }
        }
    }

    struct Flag(Arc<Mutex<bool>>);
    impl ChangeSource for Flag {
        fn changed(&mut self) -> bool {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }

    fn setup() -> (Arc<MemRepo>, Arc<Mutex<bool>>, OverlayController) {
        let repo = Arc::new(MemRepo::default());
        let flag = Arc::new(Mutex::new(false));
        let ctl = OverlayController::new(
            EditCrosshair::new(repo.clone()),
            Arc::new(SolidRenderer),
            Box::new(Flag(flag.clone())),
        );
        (repo, flag, ctl)
    }

    #[test]
    fn no_change_means_no_frame() {
        let (_, _, mut ctl) = setup();
        assert!(ctl.poll().is_none());
    }

    #[test]
    fn same_state_after_change_signal_is_ignored() {
        let (_, flag, mut ctl) = setup();
        *flag.lock().unwrap() = true;
        assert!(ctl.poll().is_none());
    }

    struct Recorder(Arc<Mutex<Vec<bool>>>);
    impl StateObserver for Recorder {
        fn state_changed(&mut self, state: &AppState) {
            self.0.lock().unwrap().push(state.overlay.visible);
        }
    }

    #[test]
    fn observers_are_notified_only_on_effective_change() {
        let (repo, flag, mut ctl) = setup();
        let seen = Arc::new(Mutex::new(Vec::new()));
        ctl.observe(Box::new(Recorder(seen.clone())));

        *flag.lock().unwrap() = true;
        ctl.poll();
        assert!(seen.lock().unwrap().is_empty());

        let mut s = repo.load().unwrap();
        s.overlay.visible = false;
        repo.save(&s).unwrap();
        *flag.lock().unwrap() = true;
        ctl.poll();
        assert_eq!(*seen.lock().unwrap(), vec![false]);
        assert!(!ctl.state().overlay.visible);
    }

    #[test]
    fn hidden_state_produces_transparent_frame_of_same_size() {
        let (repo, flag, mut ctl) = setup();
        assert!(ctl.frame().argb.iter().any(|&b| b != 0));

        let mut s = repo.load().unwrap();
        s.overlay.visible = false;
        repo.save(&s).unwrap();
        *flag.lock().unwrap() = true;

        let frame = ctl.poll().expect("deveria gerar novo quadro");
        assert_eq!(frame.size(), (2, 2));
        assert!(frame.argb.iter().all(|&b| b == 0));
    }
}
