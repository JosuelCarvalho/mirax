//! Lógica de recarga do overlay, independente de Wayland (SRP).
//!
//! Sabe: ler o estado via caso de uso, rasterizar a mira e decidir se é
//! preciso um novo quadro. Não sabe: como o quadro chega à tela.

use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

use mirax_application::{AnimationClock, CrosshairRenderer, EditCrosshair, MonotonicClock};
use mirax_domain::{pulse, AppState};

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

/// Intervalo entre quadros enquanto o pulso está ativo (~30 quadros/s).
/// Sem pulso o overlay não redesenha nada além das mudanças de estado.
pub const ANIMATION_INTERVAL: Duration = Duration::from_millis(33);

pub struct OverlayController {
    edit: EditCrosshair,
    renderer: Arc<dyn CrosshairRenderer>,
    changes: Box<dyn ChangeSource>,
    current: AppState,
    observers: Vec<Box<dyn StateObserver>>,
    clock: Arc<dyn AnimationClock>,
    /// Expansão (já quantizada) do último quadro entregue.
    last_expansion: Cell<f32>,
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
            edit,
            renderer,
            changes,
            current,
            observers: Vec::new(),
            clock: Arc::new(MonotonicClock::new()),
            last_expansion: Cell::new(0.0),
        }
    }

    /// Troca o relógio das animações (testes).
    #[cfg(test)]
    pub fn with_clock(mut self, clock: Arc<dyn AnimationClock>) -> Self {
        self.clock = clock;
        self
    }

    /// Expansão do pulso agora, em pixels reais (0 se oculto ou desligado).
    fn expansion(&self) -> f32 {
        let c = &self.current.crosshair;
        if !self.current.overlay.visible || !pulse::is_active(c) {
            return 0.0;
        }
        pulse::frame_expansion_px(c, self.clock.elapsed().as_secs_f32())
    }

    /// Intervalo até o próximo quadro: o da animação com o pulso visível;
    /// senão, o de verificação de estado (`poll`), sem redesenho contínuo.
    pub fn next_delay(&self, poll: Duration) -> Duration {
        if self.current.overlay.visible && pulse::is_active(&self.current.crosshair) {
            ANIMATION_INTERVAL
        } else {
            poll
        }
    }

    /// Próximo quadro da animação, se o pulso está ativo e a imagem mudou
    /// desde o último quadro. `None` quando não há o que redesenhar.
    pub fn animate(&mut self) -> Option<Frame> {
        let c = &self.current.crosshair;
        if !self.current.overlay.visible || !pulse::is_active(c) {
            return None;
        }
        if self.expansion() == self.last_expansion.get() {
            return None;
        }
        Some(self.frame())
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
        let expansion = self.expansion();
        self.last_expansion.set(expansion);
        let image = self
            .renderer
            .render_expanded(&self.current.crosshair, expansion);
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
                eprintln!("mirax-overlay: falha ao recarregar o estado ({e}); mantendo o anterior");
                None
            }
        }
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

    /// Relógio manual: o tempo só anda quando o teste manda.
    struct ManualClock(Mutex<Duration>);
    impl AnimationClock for ManualClock {
        fn elapsed(&self) -> Duration {
            *self.0.lock().unwrap()
        }
    }

    /// Renderizador que registra a expansão pedida.
    struct SpyRenderer(Arc<Mutex<Vec<f32>>>);
    impl CrosshairRenderer for SpyRenderer {
        fn render(&self, c: &Crosshair) -> RenderedImage {
            self.render_expanded(c, 0.0)
        }
        fn render_expanded(&self, _: &Crosshair, e: f32) -> RenderedImage {
            self.0.lock().unwrap().push(e);
            RenderedImage {
                width: 2,
                height: 2,
                rgba: [255, 0, 0, 255].repeat(4),
            }
        }
    }

    fn pulsing_setup(
        pulse_on: bool,
    ) -> (Arc<ManualClock>, Arc<Mutex<Vec<f32>>>, OverlayController) {
        let repo = Arc::new(MemRepo::default());
        let mut state = AppState::default();
        state.crosshair.antialias = true;
        state.crosshair.pulse = mirax_domain::Pulse {
            enabled: pulse_on,
            period: 2.0,
            amplitude: 4.0,
        };
        repo.save(&state).unwrap();
        let clock = Arc::new(ManualClock(Mutex::new(Duration::ZERO)));
        let calls = Arc::new(Mutex::new(Vec::new()));
        let ctl = OverlayController::new(
            EditCrosshair::new(repo),
            Arc::new(SpyRenderer(calls.clone())),
            Box::new(Flag(Arc::new(Mutex::new(false)))),
        )
        .with_clock(clock.clone());
        (clock, calls, ctl)
    }

    #[test]
    fn pulse_off_never_animates_nor_speeds_up_the_loop() {
        let (clock, calls, mut ctl) = pulsing_setup(false);
        let poll = Duration::from_millis(150);
        assert_eq!(ctl.next_delay(poll), poll);
        *clock.0.lock().unwrap() = Duration::from_secs(1);
        assert!(ctl.animate().is_none());
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn pulse_on_redraws_only_when_the_image_changes() {
        let (clock, calls, mut ctl) = pulsing_setup(true);
        assert_eq!(
            ctl.next_delay(Duration::from_millis(150)),
            ANIMATION_INTERVAL
        );

        // Quadro inicial no instante 0 (expansão 0).
        ctl.frame();
        // Mesmo instante: nada novo.
        assert!(ctl.animate().is_none());
        // Meio ciclo: expansão máxima.
        *clock.0.lock().unwrap() = Duration::from_secs(1);
        assert!(ctl.animate().is_some());
        assert!(ctl.animate().is_none());
        // Ciclo completo: volta a 0.
        *clock.0.lock().unwrap() = Duration::from_secs(2);
        assert!(ctl.animate().is_some());
        assert_eq!(*calls.lock().unwrap(), vec![0.0, 4.0, 0.0]);
    }

    #[test]
    fn hidden_overlay_does_not_animate() {
        let (clock, _, mut ctl) = pulsing_setup(true);
        ctl.current.overlay.visible = false;
        *clock.0.lock().unwrap() = Duration::from_secs(1);
        assert!(ctl.animate().is_none());
        let poll = Duration::from_millis(150);
        assert_eq!(ctl.next_delay(poll), poll);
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
