//! Lógica de recarga do overlay, independente de Wayland (SRP).
//!
//! Sabe: ler o estado via caso de uso, rasterizar a mira e decidir se é
//! preciso um novo quadro. Não sabe: como o quadro chega à tela.
//!
//! Duas animações coexistem e se **somam** numa única expansão em pixels,
//! passada a [`CrosshairRenderer::render_expanded`]:
//!
//! - o *pulso* (periódico, autônomo, parte do estilo da mira);
//! - a *mira dinâmica* (reage a tiro e movimento, lida da entrada).
//!
//! Um único relógio ([`AnimationClock`]), um único cálculo ([`expansion`])
//! e uma única regra de agendamento ([`next_delay`]) servem às duas.
//!
//! Os *perfis por jogo* escolhem a **mira efetiva** (preset da regra que
//! casa com a janela em foco, ou a mira padrão do estado), só em memória.
//! Toda a cadeia abaixo (expansão do pulso, tamanho da superfície, gap da
//! mira dinâmica e renderização) usa a mira efetiva, nunca `state.crosshair`
//! diretamente.
//!
//! [`expansion`]: OverlayController::expansion
//! [`next_delay`]: OverlayController::next_delay

use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

use mirax_application::{
    ActiveWindowSupport, AnimationClock, CrosshairRenderer, EditCrosshair, InputActivitySource,
    InputAvailability, MonotonicClock, ResolveGameProfile,
};
use mirax_domain::{
    pulse, ActiveWindow, AppState, Crosshair, DynamicAnimator, DynamicCrosshair, InputActivity,
};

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

/// Intervalo entre quadros com alguma animação ligada e visível (~30
/// quadros/s): pulso, ou consulta da entrada com a mira dinâmica em repouso.
pub const ANIMATION_INTERVAL: Duration = Duration::from_millis(33);
/// Intervalo enquanto a mira dinâmica está se movendo (~60 quadros/s).
pub const ANIMATION_ACTIVE_INTERVAL: Duration = Duration::from_millis(16);

/// Cria a fonte de entrada sob demanda (só quando a mira dinâmica é ligada).
pub type SourceFactory = Box<dyn Fn() -> Box<dyn InputActivitySource>>;

/// Parte da mira dinâmica que existe só se o overlay a suporta.
struct DynamicRuntime {
    factory: SourceFactory,
    /// `None` enquanto o recurso está desligado: nenhum dispositivo aberto.
    source: Option<Box<dyn InputActivitySource>>,
    animator: DynamicAnimator,
    /// Portão de foco: a entrada só alimenta o animador com ele aberto.
    gate_open: bool,
}

pub struct OverlayController {
    edit: EditCrosshair,
    renderer: Arc<dyn CrosshairRenderer>,
    changes: Box<dyn ChangeSource>,
    current: AppState,
    observers: Vec<Box<dyn StateObserver>>,
    /// Relógio único das animações (pulso e mira dinâmica).
    clock: Arc<dyn AnimationClock>,
    dynamic: Option<DynamicRuntime>,
    /// Contribuição atual da mira dinâmica, em pixels reais.
    dynamic_px: f32,
    /// Lado fixo do quadro quando alguma animação pode alargá-lo além do que
    /// o renderizador cobre sozinho (mira dinâmica). Os quadros são
    /// centralizados nele para a superfície não mudar de tamanho a cada passo.
    canvas: Option<u32>,
    /// Expansão total (já quantizada) do último quadro entregue.
    last_expansion: Cell<f32>,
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
            clock: Arc::new(MonotonicClock::new()),
            dynamic: None,
            dynamic_px: 0.0,
            canvas: None,
            last_expansion: Cell::new(0.0),
            profiles: None,
            last_window: None,
        }
    }

    /// Liga os perfis por jogo: a mira exibida passa a seguir a janela em foco.
    pub fn with_profiles(mut self, profiles: ResolveGameProfile) -> Self {
        self.profiles = Some(profiles);
        self.refresh_effective();
        self.refresh_dynamic();
        self
    }

    /// Recalcula a mira efetiva; `true` se ela mudou. Só consulta o preset
    /// (arquivo) quando o estado ou a janela em foco mudaram.
    fn refresh_effective(&mut self) -> bool {
        let resolved = match &self.profiles {
            Some(profiles) => {
                // Recurso desligado: nem pergunta pela janela (zero custo).
                self.last_window = if self.current.profiles.enabled {
                    profiles.active_window()
                } else {
                    None
                };
                profiles
                    .resolve(&self.current, self.last_window.as_ref())
                    .crosshair
            }
            None => self.current.crosshair.clone(),
        };
        let changed = resolved != self.effective;
        self.effective = resolved;
        changed
    }

    /// Só a janela em foco mudou? (leitura barata, a cada tique)
    fn window_changed(&self) -> bool {
        match &self.profiles {
            Some(p) if self.current.profiles.enabled => p.active_window() != self.last_window,
            _ => false,
        }
    }

    /// Mira efetivamente exibida (perfil do jogo em foco ou a padrão).
    pub fn effective_crosshair(&self) -> &Crosshair {
        &self.effective
    }

    /// Troca o relógio das animações (testes).
    #[cfg(test)]
    pub fn with_clock(mut self, clock: Arc<dyn AnimationClock>) -> Self {
        self.clock = clock;
        self
    }

    /// Habilita o suporte à mira dinâmica. Sem esta chamada o recurso fica
    /// inerte. A fonte só é criada quando o usuário liga a opção.
    pub fn with_dynamic(mut self, factory: SourceFactory) -> Self {
        self.dynamic = Some(DynamicRuntime {
            factory,
            source: None,
            animator: DynamicAnimator::new(),
            gate_open: true,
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

    /// Pulso ligado e com efeito na mira atual.
    fn pulse_active(&self) -> bool {
        pulse::is_active(&self.effective)
    }

    /// Mira dinâmica ligada, com suporte neste overlay e efeito no estilo
    /// atual (reagem estilos com gap ou raio; Ponto e Imagem não).
    fn dynamic_active(&self) -> bool {
        self.dynamic.is_some()
            && self.current.dynamic.enabled
            && DynamicCrosshair::affects(self.effective.style)
    }

    /// Expansão máxima que as animações ligadas podem somar, em pixels.
    fn dynamic_max_px(&self) -> f32 {
        if self.dynamic_active() {
            self.current.dynamic.intensity.max(0.0)
        } else {
            0.0
        }
    }

    /// Expansão total agora, em pixels reais: pulso + mira dinâmica,
    /// quantizada (quadros com o mesmo valor são idênticos). 0 se oculta.
    fn expansion(&self) -> f32 {
        if !self.current.overlay.visible {
            return 0.0;
        }
        let c = &self.effective;
        let t = self.clock.elapsed().as_secs_f32();
        pulse::quantize_px(c, pulse::expansion_px(c, t) + self.dynamic_px)
    }

    /// Quadro correspondente ao estado atual (com a expansão vigente).
    pub fn frame(&self) -> Frame {
        let expansion = self.expansion();
        self.last_expansion.set(expansion);
        let image = self.renderer.render_expanded(&self.effective, expansion);
        let frame = if self.current.overlay.visible {
            Frame::from_rgba_premultiplied(image.width, image.height, &image.rgba)
        } else {
            // Mantém o tamanho para não forçar reconfiguração da superfície.
            Frame::transparent(image.width, image.height)
        };
        match self.canvas {
            Some(side) => frame.centered_in(side, side),
            None => frame,
        }
    }

    /// Recalcula o que depende do estado: zera a mira dinâmica, abre/fecha a
    /// fonte de entrada e mede o quadro de expansão máxima (soma do pulso
    /// com a mira dinâmica) para fixar o tamanho da superfície.
    fn refresh_dynamic(&mut self) {
        self.dynamic_px = 0.0;
        self.canvas = None;
        let Some(rt) = self.dynamic.as_mut() else {
            return;
        };
        rt.animator.reset();
        rt.gate_open = true;
        if !self.current.dynamic.enabled {
            rt.source = None;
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
        let dynamic_max = self.dynamic_max_px();
        if dynamic_max > 0.0 {
            let c = &self.effective;
            let widest = pulse::max_expansion_px(c) + dynamic_max;
            let image = self.renderer.render_expanded(c, widest);
            self.canvas = (image.width == image.height).then_some(image.width);
        }
    }

    /// Quanto esperar até a próxima chamada de [`Self::animate`]/`poll`:
    /// o intervalo normal (`poll`) quando nada anima ou a mira está oculta
    /// (sem redesenho contínuo); o da animação quando o pulso ou a mira
    /// dinâmica estão ativos, mais curto enquanto a dinâmica se move.
    pub fn next_delay(&self, poll: Duration) -> Duration {
        if !self.current.overlay.visible {
            return poll;
        }
        let dynamic_moving = self
            .dynamic
            .as_ref()
            .is_some_and(|rt| rt.animator.is_active());
        let gate_open = self.dynamic.as_ref().is_some_and(|rt| rt.gate_open);
        // Portão fechado e parada: a dinâmica não pede quadros (ritmo ocioso).
        let dynamic_live = self.dynamic_active() && (gate_open || dynamic_moving);
        if self.dynamic_active() && dynamic_moving {
            ANIMATION_ACTIVE_INTERVAL
        } else if self.pulse_active() || dynamic_live {
            ANIMATION_INTERVAL
        } else {
            poll
        }
    }

    /// Reavalia o portão de foco (leitura barata da janela em foco). Sem
    /// perfis montados não há como saber a janela: reage sempre.
    fn gate_is_open(&self) -> bool {
        let cfg = &self.current.dynamic;
        if !cfg.only_in_game {
            return true;
        }
        let Some(profiles) = &self.profiles else {
            return true;
        };
        let known = profiles.window_support() == ActiveWindowSupport::Available;
        let window = if known {
            profiles.active_window()
        } else {
            None
        };
        cfg.reacts_to(known, window.as_ref(), &self.current.profiles)
    }

    /// Lê a entrada e avança a mira dinâmica (se ligada e visível). Com o
    /// portão de foco fechado a atividade é descartada (o animador decai até
    /// parar), mas a fonte ainda é lida para manter o estado das teclas
    /// sincronizado.
    fn step_dynamic(&mut self) {
        if !self.current.overlay.visible || !self.dynamic_active() {
            self.dynamic_px = 0.0;
            return;
        }
        let cfg = self.current.dynamic;
        let now = self.clock.elapsed();
        let open = self.gate_is_open();
        let Some(rt) = self.dynamic.as_mut() else {
            return;
        };
        let Some(source) = rt.source.as_mut() else {
            return;
        };
        rt.gate_open = open;
        let polled = source.poll();
        let activity = if open { polled } else { InputActivity::IDLE };
        self.dynamic_px = rt.animator.update(now, activity, &cfg);
    }

    /// Próximo quadro das animações, se a expansão total mudou desde o
    /// último quadro entregue. `None` com tudo desligado, a mira oculta ou
    /// nada novo a desenhar.
    pub fn animate(&mut self) -> Option<Frame> {
        self.step_dynamic();
        if !self.current.overlay.visible || !(self.pulse_active() || self.dynamic_active()) {
            return None;
        }
        if self.expansion() == self.last_expansion.get() {
            return None;
        }
        Some(self.frame())
    }

    /// Verifica alterações no arquivo de estado e na janela em foco. Devolve
    /// um novo quadro apenas se algo visível mudou; erros de leitura (ex.:
    /// arquivo sendo gravado) mantêm o estado anterior. Quando a mira
    /// efetiva muda, o tamanho da superfície e a mira dinâmica são
    /// recalculados em cima da nova mira.
    pub fn poll(&mut self) -> Option<Frame> {
        let mut state_changed = false;
        if self.changes.changed() {
            match self.edit.current() {
                Ok(state) if state != self.current => {
                    self.current = state;
                    state_changed = true;
                    for observer in &mut self.observers {
                        observer.state_changed(&self.current);
                    }
                }
                Ok(_) => {}
                Err(e) => eprintln!(
                    "mirax-overlay: falha ao recarregar o estado ({e}); mantendo o anterior"
                ),
            }
        }
        let effective_changed =
            (state_changed || self.window_changed()) && self.refresh_effective();
        if state_changed || effective_changed {
            self.refresh_dynamic();
            return Some(self.frame());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use mirax_application::{PortError, RenderedImage, StateRepository};
    use mirax_domain::{Crosshair, CrosshairStyle};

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

    // --- mira dinâmica ---

    use mirax_domain::{DynamicCrosshair, InputActivity, Pulse};

    /// Largura = 2 * (10 + max(expansão pedida, `floor`)): cresce com a
    /// expansão, como a mira de verdade. `floor` imita o piso do pulso
    /// (o renderizador cobre sempre a expansão máxima do pulso).
    struct GapRenderer;
    impl CrosshairRenderer for GapRenderer {
        fn render(&self, c: &Crosshair) -> RenderedImage {
            self.render_expanded(c, 0.0)
        }
        fn render_expanded(&self, c: &Crosshair, e: f32) -> RenderedImage {
            let reach = e.max(pulse::max_expansion_px(c)).max(0.0);
            let side = (2.0 * (10.0 + reach)).ceil() as u32;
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
        clock: Arc<ManualClock>,
        opened: Arc<Mutex<u32>>,
        ctl: OverlayController,
    }

    /// Controlador com mira dinâmica (`dynamic`) e pulso (`pulse_on`)
    /// independentes, relógio manual e renderizador de tamanho variável.
    fn both_setup(dynamic: bool, pulse_on: bool) -> Dyn {
        let repo = Arc::new(MemRepo::default());
        let mut s = AppState {
            dynamic: DynamicCrosshair {
                enabled: dynamic,
                intensity: 10.0,
                return_ms: 400,
                ..DynamicCrosshair::default()
            },
            ..AppState::default()
        };
        s.crosshair.antialias = true;
        s.crosshair.pulse = Pulse {
            enabled: pulse_on,
            period: 2.0,
            amplitude: 4.0,
        };
        repo.save(&s).unwrap();
        let flag = Arc::new(Mutex::new(false));
        let activity = Arc::new(Mutex::new(InputActivity::IDLE));
        let clock = Arc::new(ManualClock(Mutex::new(Duration::ZERO)));
        let opened = Arc::new(Mutex::new(0u32));
        let (a, o) = (activity.clone(), opened.clone());
        let ctl = OverlayController::new(
            EditCrosshair::new(repo.clone()),
            Arc::new(GapRenderer),
            Box::new(Flag(flag.clone())),
        )
        .with_clock(clock.clone())
        .with_dynamic(Box::new(move || {
            *o.lock().unwrap() += 1;
            Box::new(FakeSource(a.clone()))
        }));
        Dyn {
            repo,
            flag,
            activity,
            clock,
            opened,
            ctl,
        }
    }

    fn dyn_setup(enabled: bool) -> Dyn {
        both_setup(enabled, false)
    }

    fn advance(d: &Dyn, ms: u64) {
        *d.clock.0.lock().unwrap() += Duration::from_millis(ms);
    }

    fn set_clock(d: &Dyn, ms: u64) {
        *d.clock.0.lock().unwrap() = Duration::from_millis(ms);
    }

    const FIRE: InputActivity = InputActivity {
        firing: true,
        moving: false,
    };

    const POLL: Duration = Duration::from_millis(150);

    #[test]
    fn disabled_opens_no_source_and_never_animates() {
        let mut d = dyn_setup(false);
        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 100);
        assert!(d.ctl.animate().is_none());
        assert_eq!(*d.opened.lock().unwrap(), 0);
        assert_eq!(d.ctl.next_delay(POLL), POLL);
    }

    #[test]
    fn controller_without_dynamic_support_is_inert() {
        let (_, _, mut ctl) = setup();
        assert!(ctl.animate().is_none());
        assert_eq!(ctl.next_delay(POLL), POLL);
    }

    #[test]
    fn firing_expands_then_settles_and_stops_redrawing() {
        let mut d = dyn_setup(true);
        assert_eq!(*d.opened.lock().unwrap(), 1);
        let rest = d.ctl.frame();
        assert!(d.ctl.animate().is_none()); // repouso: nada a desenhar
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL);

        *d.activity.lock().unwrap() = FIRE;
        advance(&d, 16);
        d.ctl.animate(); // primeiro passo estabelece a referência de tempo
        advance(&d, 200);
        let open = d.ctl.animate().expect("deveria redesenhar ao atirar");
        // Mesmo tamanho de superfície do repouso: sem reconfigurar.
        assert_eq!(open.size(), rest.size());
        assert_ne!(open, rest);
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_ACTIVE_INTERVAL);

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
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL);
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
        assert_eq!(d.ctl.next_delay(POLL), POLL);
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

    // --- pulso + mira dinâmica juntos ---

    /// Dispara a mira dinâmica até o máximo e devolve o quadro no instante
    /// `at_ms` (relógio absoluto).
    fn fire_until(d: &mut Dyn, at_ms: u64) -> Frame {
        *d.activity.lock().unwrap() = FIRE;
        set_clock(d, at_ms.saturating_sub(300));
        d.ctl.animate();
        set_clock(d, at_ms);
        d.ctl.animate();
        d.ctl.frame()
    }

    #[test]
    fn expansion_is_the_sum_of_pulse_and_dynamic() {
        // Pulso a meio ciclo (t = 1 s): 4 px; mira dinâmica a plena: 10 px.
        let mut d = both_setup(true, true);
        let both = fire_until(&mut d, 1000);
        assert_eq!(d.ctl.expansion(), 14.0);

        let only_pulse = both_setup(false, true);
        set_clock(&only_pulse, 1000);
        assert_eq!(only_pulse.ctl.expansion(), 4.0);

        let mut only_dyn = both_setup(true, false);
        fire_until(&mut only_dyn, 1000);
        assert_eq!(only_dyn.ctl.expansion(), 10.0);

        let none = both_setup(false, false);
        set_clock(&none, 1000);
        assert_eq!(none.ctl.expansion(), 0.0);

        // A imagem de quem soma é a maior (a renderização usou a soma).
        assert!(both.size().0 >= 2 * (10 + 14));
    }

    #[test]
    fn render_receives_the_summed_expansion_through_one_path() {
        let repo = Arc::new(MemRepo::default());
        let mut s = AppState {
            dynamic: DynamicCrosshair {
                enabled: true,
                intensity: 10.0,
                return_ms: 400,
                ..DynamicCrosshair::default()
            },
            ..AppState::default()
        };
        s.crosshair.antialias = true;
        s.crosshair.pulse = Pulse {
            enabled: true,
            period: 2.0,
            amplitude: 4.0,
        };
        repo.save(&s).unwrap();
        let clock = Arc::new(ManualClock(Mutex::new(Duration::from_secs(1))));
        let calls = Arc::new(Mutex::new(Vec::new()));
        let activity = Arc::new(Mutex::new(FIRE));
        let a = activity.clone();
        let mut ctl = OverlayController::new(
            EditCrosshair::new(repo),
            Arc::new(SpyRenderer(calls.clone())),
            Box::new(Flag(Arc::new(Mutex::new(false)))),
        )
        .with_clock(clock.clone())
        .with_dynamic(Box::new(move || Box::new(FakeSource(a.clone()))));
        calls.lock().unwrap().clear();

        ctl.animate(); // referência de tempo da dinâmica
        *clock.0.lock().unwrap() = Duration::from_millis(1400);
        assert!(ctl.animate().is_some());
        let last = *calls.lock().unwrap().last().unwrap();
        // 4 px do pulso (t = 1,4 s: cos) + quase 10 px da dinâmica.
        let pulse_part = pulse::frame_expansion_px(&ctl.state().crosshair, 1.4);
        assert!(
            last > pulse_part + 9.0 && last <= pulse_part + 10.1,
            "{last}"
        );
    }

    #[test]
    fn canvas_size_is_constant_across_every_combination() {
        let mut d = both_setup(true, true);
        let size = d.ctl.frame().size();
        // Varre pulso (relógio) e dinâmica (disparo, soltura).
        for (i, ms) in (0..4000u64).step_by(100).enumerate() {
            *d.activity.lock().unwrap() = if i % 13 < 6 {
                FIRE
            } else {
                InputActivity::IDLE
            };
            set_clock(&d, ms);
            if let Some(f) = d.ctl.animate() {
                assert_eq!(f.size(), size, "em t = {ms} ms");
            }
            assert_eq!(d.ctl.frame().size(), size, "em t = {ms} ms");
        }
    }

    #[test]
    fn schedule_is_idle_unless_something_animates() {
        // Nada ligado: ocioso.
        assert_eq!(both_setup(false, false).ctl.next_delay(POLL), POLL);
        // Só pulso, só dinâmica ou ambos: intervalo de animação.
        assert_eq!(
            both_setup(false, true).ctl.next_delay(POLL),
            ANIMATION_INTERVAL
        );
        assert_eq!(
            both_setup(true, false).ctl.next_delay(POLL),
            ANIMATION_INTERVAL
        );
        let mut d = both_setup(true, true);
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL);
        // Dinâmica em movimento: o intervalo mais curto.
        *d.activity.lock().unwrap() = FIRE;
        set_clock(&d, 16);
        d.ctl.animate();
        set_clock(&d, 100);
        d.ctl.animate();
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_ACTIVE_INTERVAL);
    }

    #[test]
    fn nothing_redraws_when_idle() {
        // Dinâmica em repouso, pulso desligado: nenhum redesenho no tempo.
        let mut d = both_setup(true, false);
        d.ctl.frame();
        for ms in (0..2000u64).step_by(33) {
            set_clock(&d, ms);
            assert!(d.ctl.animate().is_none(), "em t = {ms} ms");
        }
        // Tudo desligado, idem; e nenhuma fonte aberta.
        let mut off = both_setup(false, false);
        for ms in (0..2000u64).step_by(33) {
            set_clock(&off, ms);
            assert!(off.ctl.animate().is_none());
        }
        assert_eq!(*off.opened.lock().unwrap(), 0);
    }

    #[test]
    fn pulse_keeps_animating_while_dynamic_rests_and_hidden_stops_both() {
        let mut d = both_setup(true, true);
        d.ctl.frame();
        set_clock(&d, 1000);
        assert!(d.ctl.animate().is_some(), "o pulso anima sozinho");

        let mut s = d.repo.load().unwrap();
        s.overlay.visible = false;
        d.repo.save(&s).unwrap();
        *d.flag.lock().unwrap() = true;
        d.ctl.poll();
        *d.activity.lock().unwrap() = FIRE;
        set_clock(&d, 1500);
        assert!(d.ctl.animate().is_none());
        assert_eq!(d.ctl.next_delay(POLL), POLL);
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

    // --- perfis por jogo + pulso + mira dinâmica (mesmo pipeline) ---

    fn pulsing(amplitude: f32) -> Crosshair {
        Crosshair {
            antialias: true,
            pulse: Pulse {
                enabled: true,
                period: 2.0,
                amplitude,
            },
            ..Crosshair::default()
        }
    }

    struct ProfDyn {
        window: Arc<FakeWindow>,
        clock: Arc<ManualClock>,
        ctl: OverlayController,
    }

    /// Mira padrão SEM pulso; a regra `cs2.exe` troca para uma mira COM pulso
    /// (4 px). Renderizador de tamanho variável (`GapRenderer`).
    fn profile_pulse_setup(dynamic: bool) -> ProfDyn {
        let repo = Arc::new(MemRepo::default());
        let mut s = AppState {
            dynamic: DynamicCrosshair {
                enabled: dynamic,
                intensity: 10.0,
                return_ms: 400,
                ..DynamicCrosshair::default()
            },
            ..AppState::default()
        };
        s.crosshair.antialias = true;
        s.profiles.enabled = true;
        s.profiles.add_rule("cs2.exe", "Pulsante").unwrap();
        repo.save(&s).unwrap();
        let window = Arc::new(FakeWindow::default());
        let clock = Arc::new(ManualClock(Mutex::new(Duration::from_secs(1))));
        let ctl = OverlayController::new(
            EditCrosshair::new(repo),
            Arc::new(GapRenderer),
            Box::new(Flag(Arc::new(Mutex::new(false)))),
        )
        .with_clock(clock.clone())
        .with_profiles(ResolveGameProfile::new(
            Arc::new(UserPresets(vec![Preset::user("Pulsante", pulsing(4.0))])),
            window.clone(),
        ))
        .with_dynamic(Box::new(|| {
            Box::new(FakeSource(Arc::new(Mutex::new(InputActivity::IDLE))))
        }));
        ProfDyn { window, clock, ctl }
    }

    #[test]
    fn profile_crosshair_goes_through_the_pulse_pipeline() {
        let mut d = profile_pulse_setup(false);
        // Fora do jogo: sem pulso, sem animação, agenda ociosa.
        assert_eq!(d.ctl.expansion(), 0.0);
        assert_eq!(d.ctl.next_delay(POLL), POLL);
        assert!(d.ctl.animate().is_none());
        let rest = d.ctl.frame().size();

        // Entra no jogo: a mira do perfil tem pulso; a expansão (t = 1 s, meio
        // ciclo) e o agendamento passam a segui-la, e o quadro cresce.
        d.window.focus(Some("CS2.exe"));
        let frame = d.ctl.poll().expect("perfil troca a mira");
        assert!(d.ctl.effective_crosshair().pulse.enabled);
        assert_eq!(d.ctl.expansion(), 4.0);
        assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL);
        assert!(frame.size().0 > rest.0);

        // Sai do jogo: volta a mira sem pulso, expansão zero e agenda ociosa.
        d.window.focus(Some("firefox"));
        let back = d.ctl.poll().expect("volta ao padrão");
        assert_eq!(back.size(), rest);
        assert_eq!(d.ctl.expansion(), 0.0);
        assert_eq!(d.ctl.next_delay(POLL), POLL);
        assert!(d.ctl.animate().is_none());
    }

    #[test]
    fn profile_crosshair_sets_canvas_and_dynamic_gap() {
        let mut d = profile_pulse_setup(true);
        // Padrão sem pulso + dinâmica 10 px: superfície 2 * (10 + 10).
        let rest = d.ctl.frame().size();
        assert_eq!(rest, (40, 40));

        // Perfil com pulso de 4 px: a superfície fixa passa a cobrir 4 + 10.
        d.window.focus(Some("cs2.exe"));
        let in_game = d.ctl.poll().expect("troca de mira").size();
        assert_eq!(in_game, (48, 48));
        assert_eq!(d.ctl.expansion(), 4.0); // pulso (t = 1 s), dinâmica em repouso
                                            // O tamanho segue constante a cada quadro de animação.
        for ms in (0..3000u64).step_by(100) {
            set_clock_ms(&d.clock, ms);
            assert_eq!(d.ctl.frame().size(), in_game, "em t = {ms} ms");
        }

        // Volta: superfície encolhe de novo ao tamanho do padrão.
        d.window.focus(None);
        assert_eq!(d.ctl.poll().expect("volta").size(), rest);
    }

    #[test]
    fn cycling_presets_in_game_keeps_the_profile_crosshair_on_screen() {
        // Limite conhecido: trocar de preset (atalho/bandeja) grava a mira
        // salva, mas a tela segue com a do perfil até sair do jogo.
        let (repo, flag, window, mut ctl) = profile_setup();
        window.focus(Some("cs2.exe"));
        ctl.poll();
        assert_eq!(ctl.frame().size(), (5, 1));

        let mut s = repo.load().unwrap();
        s.crosshair.thickness = 3.0; // o que um "próximo preset" gravaria
        repo.save(&s).unwrap();
        *flag.lock().unwrap() = true;
        ctl.poll();
        assert_eq!(ctl.frame().size(), (5, 1), "segue a mira do perfil");

        window.focus(Some("firefox"));
        assert_eq!(ctl.poll().expect("sai do jogo").size(), (3, 1));
    }

    // --- portão de foco da mira dinâmica ---

    struct GateWindow {
        window: Mutex<Option<ActiveWindow>>,
        supported: bool,
    }
    impl ActiveWindowSource for GateWindow {
        fn support(&self) -> ActiveWindowSupport {
            if self.supported {
                ActiveWindowSupport::Available
            } else {
                ActiveWindowSupport::Unavailable("sem suporte".into())
            }
        }
        fn active(&self) -> Option<ActiveWindow> {
            self.window.lock().unwrap().clone()
        }
    }

    struct Gate {
        d: Dyn,
        window: Arc<GateWindow>,
    }

    impl Gate {
        fn focus(&self, id: Option<&str>) {
            *self.window.window.lock().unwrap() = id.map(|id| ActiveWindow::new(id, ""));
        }
        /// Avança 16 ms e anima; devolve a expansão atual.
        fn tick(&mut self, ms: u64) -> f32 {
            advance(&self.d, ms);
            self.d.ctl.animate();
            self.d.ctl.expansion()
        }
    }

    fn gate_setup(only_in_game: bool, supported: bool, focus: Option<&str>) -> Gate {
        gate_setup_styled(CrosshairStyle::Cross, only_in_game, supported, focus)
    }

    fn gate_setup_styled(
        style: CrosshairStyle,
        only_in_game: bool,
        supported: bool,
        focus: Option<&str>,
    ) -> Gate {
        let mut d = both_setup(true, false);
        let mut s = d.repo.load().unwrap();
        s.crosshair.style = style;
        s.dynamic.only_in_game = only_in_game;
        d.repo.save(&s).unwrap();
        let window = Arc::new(GateWindow {
            window: Mutex::new(focus.map(|id| ActiveWindow::new(id, ""))),
            supported,
        });
        let activity = d.activity.clone();
        d.ctl = OverlayController::new(
            EditCrosshair::new(d.repo.clone()),
            Arc::new(GapRenderer),
            Box::new(Flag(d.flag.clone())),
        )
        .with_clock(d.clock.clone())
        .with_profiles(ResolveGameProfile::new(
            Arc::new(UserPresets(vec![])),
            window.clone(),
        ))
        .with_dynamic(Box::new(move || Box::new(FakeSource(activity.clone()))));
        Gate { d, window }
    }

    fn fire_for(g: &mut Gate, steps: u32) -> f32 {
        *g.d.activity.lock().unwrap() = FIRE;
        let mut e = 0.0;
        for _ in 0..steps {
            e = g.tick(16);
        }
        e
    }

    #[test]
    fn focused_editor_ignores_shots() {
        let mut g = gate_setup(true, true, Some("mirax"));
        g.tick(16);
        assert_eq!(fire_for(&mut g, 20), 0.0);
        assert_eq!(
            g.d.ctl.next_delay(POLL),
            POLL,
            "ocioso com o portão fechado"
        );
    }

    #[test]
    fn focused_game_reacts_to_shots() {
        let mut g = gate_setup(true, true, Some("cs2.exe"));
        g.tick(16);
        assert!(fire_for(&mut g, 20) > 5.0);
        assert_eq!(g.d.ctl.next_delay(POLL), ANIMATION_ACTIVE_INTERVAL);
    }

    #[test]
    fn switching_from_game_to_editor_decays_and_stops() {
        let mut g = gate_setup(true, true, Some("cs2.exe"));
        g.tick(16);
        assert!(fire_for(&mut g, 20) > 5.0);
        g.focus(Some("mirax"));
        // Segue "atirando" na entrada, mas o portão está fechado.
        let mut last = f32::MAX;
        for _ in 0..100 {
            last = g.tick(16);
        }
        assert_eq!(last, 0.0);
        assert_eq!(g.d.ctl.next_delay(POLL), POLL);
    }

    #[test]
    fn unavailable_detection_or_unknown_window_reacts_always() {
        let mut g = gate_setup(true, false, Some("mirax"));
        g.tick(16);
        assert!(fire_for(&mut g, 20) > 5.0);
        let mut g = gate_setup(true, true, None);
        g.tick(16);
        assert!(fire_for(&mut g, 20) > 5.0);
    }

    #[test]
    fn only_in_game_off_reacts_always() {
        let mut g = gate_setup(false, true, Some("mirax"));
        g.tick(16);
        assert!(fire_for(&mut g, 20) > 5.0);
    }

    #[test]
    fn with_rules_only_matching_windows_count() {
        let mut g = gate_setup(true, true, Some("firefox"));
        let mut s = g.d.repo.load().unwrap();
        s.profiles.enabled = true;
        s.profiles.add_rule("cs2", "X").unwrap();
        g.d.repo.save(&s).unwrap();
        *g.d.flag.lock().unwrap() = true;
        g.d.ctl.poll();
        g.tick(16);
        assert_eq!(fire_for(&mut g, 20), 0.0);
        g.focus(Some("cs2.exe"));
        assert!(fire_for(&mut g, 20) > 5.0);
    }

    #[test]
    fn round_shape_respects_the_in_game_gate() {
        let mut g = gate_setup_styled(CrosshairStyle::Circle, true, true, Some("mirax"));
        g.tick(16);
        assert_eq!(fire_for(&mut g, 20), 0.0);
        g.focus(Some("cs2.exe"));
        assert!(fire_for(&mut g, 20) > 5.0);
    }

    // --- mira dinâmica em estilos sem gap (raio) ---

    /// `dyn_setup(true)` com outro estilo de mira.
    fn styled_dyn(style: CrosshairStyle) -> Dyn {
        let mut d = dyn_setup(true);
        let mut s = d.repo.load().unwrap();
        s.crosshair.style = style;
        d.repo.save(&s).unwrap();
        *d.flag.lock().unwrap() = true;
        d.ctl.poll();
        d
    }

    #[test]
    fn circle_expands_when_firing_then_decays_and_stops() {
        for style in [
            CrosshairStyle::Circle,
            CrosshairStyle::Segmented,
            CrosshairStyle::Scatter,
            CrosshairStyle::Triangle,
        ] {
            let mut d = styled_dyn(style);
            let rest = d.ctl.frame();
            assert_eq!(d.ctl.expansion(), 0.0);
            assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL, "{style:?}");

            let open = fire_until(&mut d, 1000);
            assert_eq!(d.ctl.expansion(), 10.0, "{style:?}");
            // Superfície constante: o canvas cobre a expansão máxima.
            assert_eq!(open.size(), rest.size(), "{style:?}");
            assert_ne!(open, rest, "{style:?}");

            *d.activity.lock().unwrap() = InputActivity::IDLE;
            for _ in 0..300 {
                advance(&d, 16);
                d.ctl.animate();
            }
            assert_eq!(d.ctl.expansion(), 0.0, "{style:?}");
            assert_eq!(d.ctl.frame(), rest, "{style:?}");
            assert!(d.ctl.animate().is_none());
            assert_eq!(d.ctl.next_delay(POLL), ANIMATION_INTERVAL);
        }
    }

    #[test]
    fn dot_and_image_do_not_react() {
        for style in [CrosshairStyle::Dot, CrosshairStyle::Image] {
            let mut d = styled_dyn(style);
            *d.activity.lock().unwrap() = FIRE;
            advance(&d, 16);
            d.ctl.animate();
            advance(&d, 200);
            assert!(d.ctl.animate().is_none(), "{style:?}");
            assert_eq!(d.ctl.expansion(), 0.0, "{style:?}");
            assert_eq!(d.ctl.next_delay(POLL), POLL, "{style:?}");
        }
    }

    #[test]
    fn gap_styles_keep_the_same_behavior() {
        for style in [
            CrosshairStyle::Cross,
            CrosshairStyle::T,
            CrosshairStyle::X,
            CrosshairStyle::Chevron,
        ] {
            let mut d = styled_dyn(style);
            fire_until(&mut d, 1000);
            assert_eq!(d.ctl.expansion(), 10.0, "{style:?}");
        }
    }

    fn set_clock_ms(clock: &ManualClock, ms: u64) {
        *clock.0.lock().unwrap() = Duration::from_millis(ms);
    }
}
