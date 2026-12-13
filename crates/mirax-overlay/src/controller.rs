//! Lógica de recarga do overlay, independente de Wayland (SRP).
//!
//! Sabe: ler o estado via caso de uso, rasterizar a mira e decidir se é
//! preciso um novo quadro. Não sabe: como o quadro chega à tela.

use std::sync::Arc;

use mirax_application::{CrosshairRenderer, EditCrosshair, ResolveGameProfile};
use mirax_domain::{ActiveWindow, AppState, Crosshair};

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
    /// Perfis por jogo; `None` = recurso não montado neste processo.
    profiles: Option<ResolveGameProfile>,
    /// Mira realmente exibida: a do preset da regra que casa com a janela em
    /// foco, ou a mira padrão de `current`. Nunca é gravada em disco.
    effective: Crosshair,
    last_window: Option<ActiveWindow>,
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
            eprintln!("mirax-overlay: não foi possível ler o estado ({e}); usando a mira padrão");
            AppState::default()
        });
        Self {
            effective: current.crosshair.clone(),
            edit,
            renderer,
            changes,
            current,
            observers: Vec::new(),
            profiles: None,
            last_window: None,
        }
    }

    /// Liga os perfis por jogo: a mira exibida passa a seguir a janela em foco.
    pub fn with_profiles(mut self, profiles: ResolveGameProfile) -> Self {
        self.profiles = Some(profiles);
        self.refresh_effective();
        self
    }

    /// Recalcula a mira efetiva; `true` se ela mudou. Só consulta o preset
    /// (arquivo) quando o estado ou a janela em foco mudaram.
    fn refresh_effective(&mut self) -> bool {
        let Some(profiles) = &self.profiles else {
            return false;
        };
        // Recurso desligado: nem pergunta pela janela (zero custo).
        self.last_window = if self.current.profiles.enabled {
            profiles.active_window()
        } else {
            None
        };
        let resolved = profiles.resolve(&self.current, self.last_window.as_ref());
        let changed = resolved.crosshair != self.effective;
        self.effective = resolved.crosshair;
        changed
    }

    /// Só a janela em foco mudou? (leitura barata, a cada tique)
    fn window_changed(&self) -> bool {
        match &self.profiles {
            Some(p) if self.current.profiles.enabled => p.active_window() != self.last_window,
            _ => false,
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
        let image = self.renderer.render(&self.effective);
        if self.current.overlay.visible {
            Frame::from_rgba_premultiplied(image.width, image.height, &image.rgba)
        } else {
            // Mantém o tamanho para não forçar reconfiguração da superfície.
            Frame::transparent(image.width, image.height)
        }
    }

    /// Verifica alterações no arquivo de estado e na janela em foco. Devolve
    /// um novo quadro apenas se algo visível mudou; erros de leitura (ex.:
    /// arquivo sendo gravado) mantêm o estado anterior.
    pub fn poll(&mut self) -> Option<Frame> {
        let mut redraw = false;
        let mut recompute = false;
        if self.changes.changed() {
            match self.edit.current() {
                Ok(state) if state != self.current => {
                    self.current = state;
                    for observer in &mut self.observers {
                        observer.state_changed(&self.current);
                    }
                    redraw = true;
                    recompute = true;
                }
                Ok(_) => {}
                Err(e) => eprintln!(
                    "mirax-overlay: falha ao recarregar o estado ({e}); mantendo o anterior"
                ),
            }
        }
        if recompute || self.window_changed() {
            redraw |= self.refresh_effective();
        }
        redraw.then(|| self.frame())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use mirax_application::{PortError, RenderedImage, StateRepository};
    use mirax_domain::Crosshair;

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

    // --- perfis por jogo ---

    use mirax_application::{ActiveWindowSource, ActiveWindowSupport, PresetRepository};
    use mirax_domain::{ActiveWindow, Preset};

    /// Janela em foco controlada pelo teste.
    #[derive(Default)]
    struct FakeWindow(Mutex<Option<ActiveWindow>>);
    impl FakeWindow {
        fn focus(&self, id: Option<&str>) {
            *self.0.lock().unwrap() = id.map(|id| ActiveWindow::new(id, ""));
        }
    }
    impl ActiveWindowSource for FakeWindow {
        fn support(&self) -> ActiveWindowSupport {
            ActiveWindowSupport::Available
        }
        fn active(&self) -> Option<ActiveWindow> {
            self.0.lock().unwrap().clone()
        }
    }

    struct UserPresets(Vec<Preset>);
    impl PresetRepository for UserPresets {
        fn list(&self) -> Result<Vec<Preset>, PortError> {
            Ok(self.0.clone())
        }
        fn save(&self, _: &Preset) -> Result<(), PortError> {
            Ok(())
        }
        fn delete(&self, _: &str) -> Result<(), PortError> {
            Ok(())
        }
    }

    /// Renderizador que expõe a espessura da mira no tamanho da imagem.
    struct WidthRenderer;
    impl CrosshairRenderer for WidthRenderer {
        fn render(&self, c: &Crosshair) -> RenderedImage {
            let n = c.thickness as u32;
            RenderedImage {
                width: n,
                height: 1,
                rgba: vec![255; (n * 4) as usize],
            }
        }
    }

    fn profile_setup() -> (
        Arc<MemRepo>,
        Arc<Mutex<bool>>,
        Arc<FakeWindow>,
        OverlayController,
    ) {
        let repo = Arc::new(MemRepo::default());
        let mut state = AppState::default();
        state.crosshair.thickness = 2.0;
        state.profiles.enabled = true;
        state.profiles.add_rule("cs2.exe", "Grossa").unwrap();
        repo.save(&state).unwrap();

        let thick = Crosshair {
            thickness: 5.0,
            ..Crosshair::default()
        };
        let window = Arc::new(FakeWindow::default());
        let flag = Arc::new(Mutex::new(false));
        let ctl = OverlayController::new(
            EditCrosshair::new(repo.clone()),
            Arc::new(WidthRenderer),
            Box::new(Flag(flag.clone())),
        )
        .with_profiles(ResolveGameProfile::new(
            Arc::new(UserPresets(vec![Preset::user("Grossa", thick)])),
            window.clone(),
        ));
        (repo, flag, window, ctl)
    }

    #[test]
    fn focus_change_switches_crosshair_and_back() {
        let (repo, _, window, mut ctl) = profile_setup();
        assert_eq!(ctl.frame().size(), (2, 1));
        assert!(ctl.poll().is_none());

        window.focus(Some("CS2.exe"));
        assert_eq!(ctl.poll().expect("troca de mira").size(), (5, 1));
        assert!(ctl.poll().is_none(), "sem mudança, sem novo quadro");

        window.focus(Some("firefox"));
        assert_eq!(ctl.poll().expect("volta ao padrão").size(), (2, 1));
        // Nada foi gravado: a mira padrão do usuário segue intacta.
        assert_eq!(repo.load().unwrap().crosshair.thickness, 2.0);
    }

    #[test]
    fn disabling_the_feature_restores_default_crosshair() {
        let (repo, flag, window, mut ctl) = profile_setup();
        window.focus(Some("cs2.exe"));
        ctl.poll();
        assert_eq!(ctl.frame().size(), (5, 1));

        let mut s = repo.load().unwrap();
        s.profiles.enabled = false;
        repo.save(&s).unwrap();
        *flag.lock().unwrap() = true;
        assert_eq!(ctl.poll().unwrap().size(), (2, 1));
    }

    #[test]
    fn editing_the_state_while_in_game_keeps_the_profile() {
        let (repo, flag, window, mut ctl) = profile_setup();
        window.focus(Some("cs2.exe"));
        ctl.poll();

        let mut s = repo.load().unwrap();
        s.overlay.visible = false;
        repo.save(&s).unwrap();
        *flag.lock().unwrap() = true;
        let frame = ctl.poll().expect("visibilidade mudou");
        assert_eq!(frame.size(), (5, 1));
    }
}
