//! Apresentação via Wayland: superfície wlr-layer-shell, buffer wl_shm e
//! laço de eventos calloop. Não sabe de onde vêm os quadros — recebe um
//! callback periódico que decide o que fazer ([`Tick`]).
//!
//! Estrutura baseada no exemplo `simple_layer.rs` do smithay-client-toolkit 0.19.

use std::fmt;
use std::time::Duration;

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

/// Namespace da camada (aparece para o compositor / regras de janela).
const NAMESPACE: &str = "reticula";

/// O que o laço deve fazer após cada verificação periódica.
pub enum Tick {
    /// Nada mudou.
    Idle,
    /// Há um novo quadro para exibir.
    Redraw(Frame),
    /// Encerrar o overlay de forma limpa.
    Quit,
}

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
pub fn run<F>(initial: Frame, poll_interval: Duration, mut tick: F) -> Result<(), WaylandError>
where
    F: FnMut() -> Tick + 'static,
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

    let surface = compositor.create_surface(&qh);
    // Sem output: o compositor escolhe (normalmente a tela em foco).
    let layer =
        layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some(NAMESPACE), None);
    // Sem âncoras → o compositor centraliza a superfície na saída.
    layer.set_anchor(Anchor::empty());
    // -1: ignora zonas exclusivas de painéis, para ficar no centro real da tela.
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(initial.width, initial.height);
    let _ = layer.set_buffer_scale(1);

    // Click-through: região de entrada vazia (nenhum retângulo adicionado).
    // O conteúdo da região é copiado no set_input_region; pode ser destruída depois.
    let region = Region::new(&compositor).map_err(|e| WaylandError::Setup(e.to_string()))?;
    layer.set_input_region(Some(region.wl_region()));
    drop(region);

    // Commit inicial sem buffer: pede o primeiro configure.
    layer.commit();

    let pool_len = (initial.stride() * initial.height).max(4) as usize;
    let pool = SlotPool::new(pool_len, &shm).map_err(|e| WaylandError::Setup(e.to_string()))?;

    let mut app = OverlayApp {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        layer,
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
                match tick() {
                    Tick::Idle => {}
                    Tick::Redraw(frame) => app.present(frame),
                    Tick::Quit => app.exit = true,
                }
                TimeoutAction::ToDuration(poll_interval)
            },
        )
        .map_err(|e| WaylandError::Setup(e.error.to_string()))?;

    while !app.exit {
        if let Err(e) = event_loop.dispatch(None, &mut app) {
            eprintln!("reticula-overlay: erro no laço de eventos: {e}");
            break;
        }
    }
    Ok(())
}

struct OverlayApp {
    registry_state: RegistryState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,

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
    /// Exibe um novo quadro. Se o tamanho mudou, pede o novo tamanho e
    /// aguarda o configure; caso contrário desenha imediatamente.
    fn present(&mut self, frame: Frame) {
        let frame = frame.non_empty();
        let size = frame.size();
        self.frame = frame;
        self.needs_draw = true;

        if !self.configured {
            // Ainda aguardando o primeiro configure: só garante o tamanho pedido.
            self.layer.set_size(size.0, size.1);
            return;
        }

        if self.surface_size != Some(size) {
            self.layer.set_size(size.0, size.1);
            self.layer.commit();
            // O desenho acontece no próximo configure.
            return;
        }

        self.draw();
    }

    fn draw(&mut self) {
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
                eprintln!("reticula-overlay: falha ao criar buffer: {e}");
                return;
            }
        };
        canvas[..self.frame.argb.len()].copy_from_slice(&self.frame.argb);

        let surface = self.layer.wl_surface();
        surface.damage_buffer(0, 0, width as i32, height as i32);
        if let Err(e) = buffer.attach_to(surface) {
            eprintln!("reticula-overlay: falha ao anexar buffer: {e:?}");
            return;
        }
        self.layer.commit();
        self.surface_size = Some((width, height));
        self.needs_draw = false;
        // `buffer` pode ser descartado: o sctk só destrói o wl_buffer
        // depois que o compositor o liberar.
    }
}

impl LayerShellHandler for OverlayApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        eprintln!("reticula-overlay: superfície fechada pelo compositor; encerrando");
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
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
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for OverlayApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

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
