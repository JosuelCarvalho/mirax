//! Lógica de recarga do overlay, independente de Wayland (SRP).
//!
//! Sabe: ler o estado via caso de uso, rasterizar a mira e decidir se é
//! preciso um novo quadro. Não sabe: como o quadro chega à tela.

use std::sync::Arc;
use std::time::Duration;

use mirax_application::{CrosshairRenderer, EditCrosshair, InputActivitySource, InputAvailability};
use mirax_domain::{AppState, DynamicAnimator};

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

/// Intervalo de consulta da entrada com a mira dinâmica ligada e em repouso.
const DYNAMIC_IDLE_INTERVAL: Duration = Duration::from_millis(33);
/// Intervalo enquanto a expansão está decaindo (~60 quadros por segundo).
const DYNAMIC_ACTIVE_INTERVAL: Duration = Duration::from_millis(16);
/// Variação mínima (px) que justifica um novo quadro.
const MIN_EXTRA_STEP: f32 = 0.1;

/// Cria a fonte de entrada sob demanda (só quando a mira dinâmica é ligada).
pub type SourceFactory = Box<dyn Fn() -> Box<dyn InputActivitySource>>;
/// Relógio monotônico injetado (tempo desde o início do overlay).
pub type MonotonicClock = Box<dyn Fn() -> Duration>;

/// Parte da mira dinâmica que existe só se o overlay a suporta.
struct DynamicRuntime {
    factory: SourceFactory,
    clock: MonotonicClock,
    /// `None` enquanto o recurso está desligado: nenhum dispositivo aberto.
    source: Option<Box<dyn InputActivitySource>>,
    animator: DynamicAnimator,
    /// Lado do quadro quando a expansão está no máximo. Os quadros são
    /// centralizados nele para a superfície não mudar de tamanho a cada passo.
    canvas: Option<u32>,
}

pub struct OverlayController {
    edit: EditCrosshair,
    renderer: Arc<dyn CrosshairRenderer>,
    changes: Box<dyn ChangeSource>,
    current: AppState,
    observers: Vec<Box<dyn StateObserver>>,
    dynamic: Option<DynamicRuntime>,
    /// Expansão do gap (px) aplicada ao quadro exibido.
    extra: f32,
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
            dynamic: None,
            extra: 0.0,
        }
    }

    /// Habilita o suporte à mira dinâmica. Sem esta chamada o recurso fica
    /// inerte. A fonte só é criada quando o usuário liga a opção.
    pub fn with_dynamic(mut self, factory: SourceFactory, clock: MonotonicClock) -> Self {
        self.dynamic = Some(DynamicRuntime {
            factory,
            clock,
            source: None,
            animator: DynamicAnimator::new(),
            canvas: None,
        });
        self.refresh_dynamic();
        self
    }

    /// Estado atualmente exibido.
    pub fn state(&self) -> &AppState {
        &self.current
    }

    /// Registra um observador, notificado a cada mudança efetiva de estado.
    pub fn observe(&mut self, observer: Box<dyn StateObserver>) {
        self.observers.push(observer);
    }

    /// Mira dinâmica ligada e com suporte neste overlay.
    fn dynamic_enabled(&self) -> bool {
        self.dynamic.is_some() && self.current.dynamic.enabled
    }

    /// Quadro correspondente ao estado atual (com a expansão vigente).
    pub fn frame(&self) -> Frame {
        let dynamic = self.dynamic_enabled();
        let crosshair = if dynamic {
            self.current
                .dynamic
                .apply(&self.current.crosshair, self.extra)
        } else {
            self.current.crosshair.clone()
        };
        let image = self.renderer.render(&crosshair);
        let frame = if self.current.overlay.visible {
            Frame::from_rgba_premultiplied(image.width, image.height, &image.rgba)
        } else {
            // Mantém o tamanho para não forçar reconfiguração da superfície.
            Frame::transparent(image.width, image.height)
        };
        match self.dynamic.as_ref().and_then(|d| d.canvas) {
            Some(side) if dynamic => frame.centered_in(side, side),
            _ => frame,
        }
    }

    /// Recalcula o que depende do estado: zera a animação, abre/fecha a
    /// fonte de entrada e mede o quadro de expansão máxima.
    fn refresh_dynamic(&mut self) {
        self.extra = 0.0;
        let cfg = self.current.dynamic;
        let Some(rt) = self.dynamic.as_mut() else {
            return;
        };
        rt.animator.reset();
        if !cfg.enabled {
            rt.source = None;
            rt.canvas = None;
            return;
        }
        if rt.source.is_none() {
            let source = (rt.factory)();
            match source.availability() {
                InputAvailability::Ready { devices } => eprintln!(
                    "mirax-overlay: mira dinâmica ligada; lendo {devices} dispositivo(s) de entrada"
                ),
                other => eprintln!(
                    "mirax-overlay: mira dinâmica ligada, mas sem entrada disponível ({other:?}); \
                     a mira não vai se expandir"
                ),
            }
            rt.source = Some(source);
        }
        let widest = cfg.apply(&self.current.crosshair, cfg.intensity);
        let image = self.renderer.render(&widest);
        rt.canvas = (image.width == image.height).then_some(image.width);
    }

    /// Quanto esperar até a próxima verificação: o normal, ou mais curto
    /// enquanto a mira dinâmica está ligada (e mais curto ainda ao animar).
    pub fn next_interval(&self, base: Duration) -> Duration {
        match &self.dynamic {
            Some(rt) if self.current.dynamic.enabled => {
                if rt.animator.is_active() {
                    DYNAMIC_ACTIVE_INTERVAL
                } else {
                    DYNAMIC_IDLE_INTERVAL
                }
            }
            _ => base,
        }
    }

    /// Passo da mira dinâmica: lê a atividade e, se a expansão mudou o
    /// bastante, devolve um novo quadro. Desligada (ou em repouso) não
    /// desenha nada.
    pub fn animate(&mut self) -> Option<Frame> {
        if !self.dynamic_enabled() {
            return None;
        }
        let cfg = self.current.dynamic;
        let rt = self.dynamic.as_mut()?;
        let activity = rt.source.as_mut()?.poll();
        let extra = rt.animator.update((rt.clock)(), activity, &cfg);

        let settled = extra == 0.0 && self.extra != 0.0;
        if !settled && (extra - self.extra).abs() < MIN_EXTRA_STEP {
            return None;
        }
        self.extra = extra;
        // Oculta: nada a desenhar (o quadro transparente já está na tela).
        self.current.overlay.visible.then(|| self.frame())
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
                self.refresh_dynamic();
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

    // --- mira dinâmica ---

    use mirax_domain::{DynamicCrosshair, InputActivity};

    /// Largura = 2 * (10 + gap): cresce com o gap, como a mira de verdade.
    struct GapRenderer;
    impl CrosshairRenderer for GapRenderer {
        fn render(&self, c: &Crosshair) -> RenderedImage {
            let side = (2.0 * (10.0 + c.gap.max(0.0))).ceil() as u32;
            let side = side + side % 2;
            RenderedImage {
                width: side,
                height: side,
                rgba: [255, 0, 0, 255].repeat((side * side) as usize),
            }
        }
    }

    struct FakeSource(Arc<Mutex<InputActivity>>);
    impl InputActivitySource for FakeSource {
        fn availability(&self) -> InputAvailability {
            InputAvailability::Ready { devices: 1 }
        }
        fn poll(&mut self) -> InputActivity {
            *self.0.lock().unwrap()
        }
    }

    struct Dyn {
        repo: Arc<MemRepo>,
        flag: Arc<Mutex<bool>>,
        activity: Arc<Mutex<InputActivity>>,
        now: Arc<Mutex<Duration>>,
        opened: Arc<Mutex<u32>>,
        ctl: OverlayController,
    }

    fn dyn_setup(enabled: bool) -> Dyn {
        let repo = Arc::new(MemRepo::default());
        let s = AppState {
            dynamic: DynamicCrosshair {
                enabled,
                intensity: 10.0,
                return_ms: 400,
            },
            ..AppState::default()
        };
        repo.save(&s).unwrap();
        let flag = Arc::new(Mutex::new(false));
        let activity = Arc::new(Mutex::new(InputActivity::IDLE));
        let now = Arc::new(Mutex::new(Duration::ZERO));
        let opened = Arc::new(Mutex::new(0u32));
        let (a, o, n) = (activity.clone(), opened.clone(), now.clone());
        let ctl = OverlayController::new(
            EditCrosshair::new(repo.clone()),
            Arc::new(GapRenderer),
            Box::new(Flag(flag.clone())),
        )
        .with_dynamic(
            Box::new(move || {
                *o.lock().unwrap() += 1;
                Box::new(FakeSource(a.clone()))
            }),
            Box::new(move || *n.lock().unwrap()),
        );
        Dyn {
            repo,
            flag,
            activity,
            now,
            opened,
            ctl,
        }
    }

    fn advance(d: &Dyn, ms: u64) {
        *d.now.lock().unwrap() += Duration::from_millis(ms);
    }

    const FIRE: InputActivity = InputActivity {
        firing: true,
        moving: false,
    };

    #[test]
    fn disabled_opens_no_source_and_never_animates() {
        let mut d = dyn_setup(false);
        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 100);
        assert!(d.ctl.animate().is_none());
        assert_eq!(*d.opened.lock().unwrap(), 0);
        let base = Duration::from_millis(150);
        assert_eq!(d.ctl.next_interval(base), base);
    }

    #[test]
    fn controller_without_dynamic_support_is_inert() {
        let (_, _, mut ctl) = setup();
        assert!(ctl.animate().is_none());
        let base = Duration::from_millis(150);
        assert_eq!(ctl.next_interval(base), base);
    }

    #[test]
    fn firing_expands_then_settles_and_stops_redrawing() {
        let mut d = dyn_setup(true);
        assert_eq!(*d.opened.lock().unwrap(), 1);
        let rest = d.ctl.frame();
        assert!(d.ctl.animate().is_none()); // repouso: nada a desenhar

        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 16);
        d.ctl.animate(); // primeiro passo estabelece a referência de tempo
        advance(&d, 200);
        let open = d.ctl.animate().expect("deveria redesenhar ao atirar");
        // Mesmo tamanho de superfície do repouso: sem reconfigurar.
        assert_eq!(open.size(), rest.size());
        assert_ne!(open, rest);
        assert_eq!(
            d.ctl.next_interval(Duration::from_millis(150)),
            DYNAMIC_ACTIVE_INTERVAL
        );

        *d.activity.lock().unwrap() = InputActivity::IDLE;
        let mut frames = 0;
        for _ in 0..200 {
            advance(&d, 16);
            if d.ctl.animate().is_some() {
                frames += 1;
            }
        }
        assert!(frames > 5, "decaimento gradual: {frames}");
        // Voltou ao quadro de repouso e parou de pedir redesenho.
        assert_eq!(d.ctl.frame(), rest);
        advance(&d, 16);
        assert!(d.ctl.animate().is_none());
        assert_eq!(
            d.ctl.next_interval(Duration::from_millis(150)),
            DYNAMIC_IDLE_INTERVAL
        );
    }

    #[test]
    fn hidden_crosshair_does_not_redraw() {
        let mut d = dyn_setup(true);
        let mut s = d.repo.load().unwrap();
        s.overlay.visible = false;
        d.repo.save(&s).unwrap();
        *d.flag.lock().unwrap() = true;
        d.ctl.poll();
        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 16);
        d.ctl.animate();
        advance(&d, 200);
        assert!(d.ctl.animate().is_none());
    }

    #[test]
    fn turning_it_off_resets_expansion_and_closes_the_source() {
        let mut d = dyn_setup(true);
        let rest = d.ctl.frame();
        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 16);
        d.ctl.animate();
        advance(&d, 200);
        d.ctl.animate();

        let mut s = d.repo.load().unwrap();
        s.dynamic.enabled = false;
        d.repo.save(&s).unwrap();
        *d.flag.lock().unwrap() = true;
        let frame = d.ctl.poll().expect("mudança de estado redesenha");
        // Sem a mira dinâmica: tamanho do quadro "cru", sem expansão.
        let raw = GapRenderer.render(&Crosshair::default()).width;
        assert_eq!(frame.size(), (raw, raw));
        assert!(frame.size().0 < rest.size().0);
        advance(&d, 16);
        assert!(d.ctl.animate().is_none());
    }
}
