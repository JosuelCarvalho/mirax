//! Apresentação via Wayland: superfície wlr-layer-shell, buffer wl_shm e
//! laço de eventos calloop. Não sabe de onde vêm os quadros — recebe um
//! callback periódico que decide o que fazer ([`Tick`]).
//!
//! Estrutura baseada no exemplo `simple_layer.rs` do smithay-client-toolkit 0.19.

use std::fmt;
use std::time::{Duration, Instant};

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        calloop_wayland_source::WaylandSource,
        client::{
            globals::registry_queue_init,
            protocol::{wl_output, wl_shm, wl_surface},
            Connection, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};

use crate::frame::Frame;
use crate::tick::Tick;

/// Namespace da camada (aparece para o compositor / regras de janela).
const NAMESPACE: &str = "mirax";

#[derive(Debug)]
pub enum WaylandError {
    /// Não foi possível conectar ao servidor Wayland.
    Connect(String),
    /// O compositor não anuncia `zwlr_layer_shell_v1`.
    MissingLayerShell,
    /// Outro global obrigatório ausente ou falha de inicialização.
    Setup(String),
}

impl fmt::Display for WaylandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connect(e) => write!(f, "não foi possível conectar ao Wayland: {e}"),
            Self::MissingLayerShell => write!(
                f,
                "compositor sem suporte a wlr-layer-shell (zwlr_layer_shell_v1); \
                 use um compositor compatível (COSMIC, Sway, Hyprland, KDE...)"
            ),
            Self::Setup(e) => write!(f, "falha ao inicializar o Wayland: {e}"),
        }
    }
}

impl std::error::Error for WaylandError {}

/// Abre a superfície de overlay e roda o laço até ser fechado ou até
/// `tick` devolver [`Tick::Quit`].
///
/// `tick` devolve também quanto esperar até a próxima chamada: o intervalo
/// de verificação normal, ou o da animação enquanto há pulso ou mira
/// dinâmica ativos.
pub fn run<F>(initial: Frame, poll_interval: Duration, mut tick: F) -> Result<(), WaylandError>
where
    F: FnMut() -> (Tick, Duration) + 'static,
{
    let initial = initial.non_empty();
    let conn = Connection::connect_to_env().map_err(|e| WaylandError::Connect(e.to_string()))?;
    let (globals, event_queue) =
        registry_queue_init::<OverlayApp>(&conn).map_err(|e| WaylandError::Setup(e.to_string()))?;
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<OverlayApp> =
        EventLoop::try_new().map_err(|e| WaylandError::Setup(e.to_string()))?;
    let loop_handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue)
        .insert(loop_handle.clone())
        .map_err(|e| WaylandError::Setup(e.error.to_string()))?;

    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|_| WaylandError::Setup("wl_compositor indisponível".into()))?;
    let layer_shell =
        LayerShell::bind(&globals, &qh).map_err(|_| WaylandError::MissingLayerShell)?;
    let shm =
        Shm::bind(&globals, &qh).map_err(|_| WaylandError::Setup("wl_shm indisponível".into()))?;

    let pool_len = (initial.stride() * initial.height).max(4) as usize;
    let pool = SlotPool::new(pool_len, &shm).map_err(|e| WaylandError::Setup(e.to_string()))?;

    // A superfície só é criada quando o compositor anunciar uma saída
    // (`new_output`): iniciado junto com a sessão, o overlay pode chegar
    // antes dos monitores estarem configurados.
    let mut app = OverlayApp {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        qh: qh.clone(),
        shm,
        pool,
        layer: None,
        off_output_since: Instant::now(),
        entered: 0,
        recreations: 0,
        frame: initial,
        surface_size: None,
        configured: false,
        needs_draw: true,
        exit: false,
    };

    loop_handle
        .insert_source(
            Timer::from_duration(poll_interval),
            move |_deadline, _, app| {
                let (action, next) = tick();
                match action {
                    Tick::Idle => {}
                    Tick::Redraw(frame) => app.present(frame),
                    Tick::Quit => app.exit = true,
                }
                app.ensure_on_output();
                TimeoutAction::ToDuration(next)
            },
        )
        .map_err(|e| WaylandError::Setup(e.error.to_string()))?;

    while !app.exit {
        if let Err(e) = event_loop.dispatch(None, &mut app) {
            eprintln!("mirax-overlay: erro no laço de eventos: {e}");
            break;
        }
    }
    Ok(())
}

/// Tempo que a superfície pode ficar fora de qualquer saída antes de ser
/// recriada. O COSMIC envia `wl_surface.enter` já no commit inicial, antes
/// do primeiro configure; o prazo cobre compositores mais lentos.
const NO_OUTPUT_GRACE: Duration = Duration::from_secs(2);
/// Limite de recriações seguidas pelo vigia (zerado quando a mira entra
/// numa saída): um compositor que nunca envie `wl_surface.enter`, ou que
/// feche a superfície logo após criá-la, não deve fazer a mira piscar
/// para sempre.
const MAX_RECREATIONS: u32 = 10;

/// Decisão do vigia, chamada só quando há saídas: recriar a superfície se
/// ela não existe (fechada pelo compositor) ou se está fora de qualquer
/// saída há `NO_OUTPUT_GRACE` — configurada ou não, já que uma superfície
/// criada antes dos monitores pode nem receber configure.
fn should_recreate(
    has_layer: bool,
    entered: usize,
    off_output_for: Duration,
    recreations: u32,
) -> bool {
    if recreations >= MAX_RECREATIONS {
        return false;
    }
    !has_layer || (entered == 0 && off_output_for >= NO_OUTPUT_GRACE)
}

struct OverlayApp {
    registry_state: RegistryState,
    output_state: OutputState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    qh: QueueHandle<OverlayApp>,
    shm: Shm,
    pool: SlotPool,
    /// Superfície da mira; `None` até existir uma saída (ou depois de o
    /// compositor fechá-la).
    layer: Option<LayerSurface>,
    /// Desde quando a superfície está fora de qualquer saída (criação ou
    /// último `leave`); só vale com `entered == 0`.
    off_output_since: Instant,
    /// Em quantas saídas a superfície está (`wl_surface.enter`/`leave`).
    entered: usize,
    /// Recriações seguidas feitas pelo vigia (sem contar as de
    /// `new_output`); zerado no `wl_surface.enter`.
    recreations: u32,

    /// Último quadro desejado.
    frame: Frame,
    /// Tamanho pedido ao compositor via `set_size` (None até o primeiro configure).
    surface_size: Option<(u32, u32)>,
    /// Já recebemos ao menos um configure (pode anexar buffers).
    configured: bool,
    /// Há um quadro pendente aguardando configure.
    needs_draw: bool,
    exit: bool,
}

impl OverlayApp {
    fn has_outputs(&self) -> bool {
        self.output_state.outputs().next().is_some()
    }

    /// `surface` é a da superfície de camada atual (não uma já descartada)?
    fn is_current(&self, surface: &wl_surface::WlSurface) -> bool {
        self.layer
            .as_ref()
            .is_some_and(|l| l.wl_surface() == surface)
    }

    /// (Re)cria a superfície de camada e pede o primeiro configure.
    fn create_layer(&mut self) {
        // Descarta a anterior (se houver) antes de criar a nova.
        self.layer = None;
        let surface = self.compositor.create_surface(&self.qh);
        // Sem output: o compositor escolhe (normalmente a tela em foco).
        let layer = self.layer_shell.create_layer_surface(
            &self.qh,
            surface,
            Layer::Overlay,
            Some(NAMESPACE),
            None,
        );
        // Sem âncoras → o compositor centraliza a superfície na saída.
        layer.set_anchor(Anchor::empty());
        // -1: ignora zonas exclusivas de painéis, para ficar no centro real da tela.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        let (w, h) = self.frame.size();
        layer.set_size(w, h);
        let _ = layer.set_buffer_scale(1);

        // Click-through: região de entrada vazia (nenhum retângulo adicionado).
        // O conteúdo da região é copiado no set_input_region; pode ser destruída depois.
        match Region::new(&self.compositor) {
            Ok(region) => layer.set_input_region(Some(region.wl_region())),
            Err(e) => eprintln!("mirax-overlay: aviso: região de entrada indisponível ({e})"),
        }

        // Commit inicial sem buffer: pede o primeiro configure.
        layer.commit();

        self.layer = Some(layer);
        self.off_output_since = Instant::now();
        self.entered = 0;
        self.surface_size = None;
        self.configured = false;
        self.needs_draw = true;
    }

    /// Vigia: com saídas disponíveis, a mira tem que estar em alguma.
    /// Cobre a superfície fechada pelo compositor e a que ficou "perdida"
    /// (criada enquanto os monitores ainda eram configurados).
    fn ensure_on_output(&mut self) {
        if !self.has_outputs() {
            return;
        }
        if !should_recreate(
            self.layer.is_some(),
            self.entered,
            self.off_output_since.elapsed(),
            self.recreations,
        ) {
            return;
        }
        self.recreations += 1;
        if self.layer.is_some() {
            eprintln!("mirax-overlay: a mira não está em nenhuma tela; recriando a superfície");
        }
        if self.recreations == MAX_RECREATIONS {
            eprintln!(
                "mirax-overlay: aviso: limite de {MAX_RECREATIONS} recriações seguidas atingido; \
                 o vigia para até a mira voltar a uma tela"
            );
        }
        self.create_layer();
    }

    /// Exibe um novo quadro. Se o tamanho mudou, pede o novo tamanho e
    /// aguarda o configure; caso contrário desenha imediatamente.
    fn present(&mut self, frame: Frame) {
        let frame = frame.non_empty();
        let size = frame.size();
        self.frame = frame;
        self.needs_draw = true;

        let Some(layer) = &self.layer else {
            // Sem superfície ainda: o quadro é usado quando ela for criada.
            return;
        };

        if !self.configured {
            // Ainda aguardando o primeiro configure: só garante o tamanho pedido.
            layer.set_size(size.0, size.1);
            return;
        }

        if self.surface_size != Some(size) {
            layer.set_size(size.0, size.1);
            layer.commit();
            // O desenho acontece no próximo configure.
            return;
        }

        self.draw();
    }

    fn draw(&mut self) {
        let Some(layer) = &self.layer else {
            return;
        };
        let (width, height) = self.frame.size();
        let stride = self.frame.stride() as i32;

        let (buffer, canvas) = match self.pool.create_buffer(
            width as i32,
            height as i32,
            stride,
            wl_shm::Format::Argb8888,
        ) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("mirax-overlay: falha ao criar buffer: {e}");
                return;
            }
        };
        canvas[..self.frame.argb.len()].copy_from_slice(&self.frame.argb);

        let surface = layer.wl_surface();
        surface.damage_buffer(0, 0, width as i32, height as i32);
        if let Err(e) = buffer.attach_to(surface) {
            eprintln!("mirax-overlay: falha ao anexar buffer: {e:?}");
            return;
        }
        layer.commit();
        self.surface_size = Some((width, height));
        self.needs_draw = false;
        // `buffer` pode ser descartado: o sctk só destrói o wl_buffer
        // depois que o compositor o liberar.
    }
}

impl LayerShellHandler for OverlayApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        // Ex.: a saída em que estava sumiu. Recriada pelo vigia assim que
        // houver uma saída.
        if self.layer.as_ref() == Some(layer) {
            eprintln!("mirax-overlay: superfície fechada pelo compositor; será recriada");
            self.layer = None;
            self.entered = 0;
            self.configured = false;
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if self.layer.as_ref() != Some(layer) {
            return; // configure atrasado de uma superfície já descartada
        }
        // Ignoramos `new_size`: sem âncoras o tamanho é sempre o que pedimos
        // (o do quadro). O sctk já envia o ack_configure.
        self.configured = true;
        if self.needs_draw || self.surface_size != Some(self.frame.size()) {
            self.draw();
        }
    }
}

impl CompositorHandler for OverlayApp {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
        // Escala fixa em 1: a mira é desenhada em pixels físicos.
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        // Conteúdo estático: não pedimos frame callbacks.
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
        if self.is_current(surface) {
            self.entered += 1;
            // A mira está numa tela: o limite do vigia volta a valer inteiro.
            self.recreations = 0;
        }
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
        if self.is_current(surface) {
            self.entered = self.entered.saturating_sub(1);
            if self.entered == 0 {
                // Dá ao compositor o prazo do vigia para movê-la a outra saída.
                self.off_output_since = Instant::now();
            }
        }
    }
}

impl OutputHandler for OverlayApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        // Primeira saída (ou uma nova enquanto a mira não está em nenhuma):
        // cria/recria já, sem esperar o vigia.
        if self.layer.is_none() || (self.configured && self.entered == 0) {
            self.create_layer();
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for OverlayApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for OverlayApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}

delegate_compositor!(OverlayApp);
delegate_output!(OverlayApp);
delegate_shm!(OverlayApp);
delegate_layer!(OverlayApp);
delegate_registry!(OverlayApp);

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = NO_OUTPUT_GRACE;
    const SHORT: Duration = Duration::from_millis(500);

    #[test]
    fn surface_on_an_output_is_kept() {
        assert!(!should_recreate(true, 1, LONG * 10, 0));
    }

    #[test]
    fn surface_off_output_waits_for_the_grace_period() {
        assert!(!should_recreate(true, 0, SHORT, 0));
        assert!(should_recreate(true, 0, LONG, 0));
    }

    #[test]
    fn closed_surface_is_recreated_right_away() {
        assert!(should_recreate(false, 0, Duration::ZERO, 0));
    }

    #[test]
    fn recreation_limit_stops_the_watchdog() {
        assert!(should_recreate(true, 0, LONG, MAX_RECREATIONS - 1));
        assert!(!should_recreate(true, 0, LONG, MAX_RECREATIONS));
        assert!(!should_recreate(false, 0, LONG, MAX_RECREATIONS));
    }
}
