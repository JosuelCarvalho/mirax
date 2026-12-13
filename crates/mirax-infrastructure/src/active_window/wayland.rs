//! Linux/Wayland: observa as janelas pelo compositor, por eventos (sem
//! polling), numa thread própria com conexão própria.
//!
//! Dois protocolos, na ordem de preferência:
//!
//! 1. `wlr-foreign-toplevel-management` (Sway, Hyprland, river, labwc…):
//!    o handle de cada janela informa `app_id`, título e estado.
//! 2. `ext-foreign-toplevel-list` + `cosmic-toplevel-info` (COSMIC): o `ext`
//!    dá `app_id` e título; o `cosmic` acrescenta o estado (em foco).
//!
//! GNOME (Mutter) e KDE (KWin) não implementam nenhum dos dois; nesses a
//! fonte fica "indisponível" e o resto do Mirax segue normal.

use std::sync::{Arc, Mutex, OnceLock};

use mirax_application::{ActiveWindowSource, ActiveWindowSupport};
use mirax_domain::ActiveWindow;
use smithay_client_toolkit::reexports::client::{
    event_created_child,
    globals::{registry_queue_init, GlobalList, GlobalListContents},
    protocol::wl_registry,
    Connection, Dispatch, Proxy, QueueHandle,
};
use smithay_client_toolkit::reexports::protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};
use smithay_client_toolkit::reexports::protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

use super::cosmic_protocol::{
    zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1},
    zcosmic_toplevel_info_v1::{self, ZcosmicToplevelInfoV1},
};
use super::tracker::{has_activated, Tracker};

const UNSUPPORTED: &str = "Este compositor não expõe a lista de janelas (protocolos \
    wlr-foreign-toplevel-management ou cosmic-toplevel-info). Funciona no COSMIC, \
    Sway e Hyprland; no GNOME e no KDE não há como saber a janela em foco.";

/// Fonte lazy: a conexão e a thread só nascem na primeira leitura.
#[derive(Default)]
pub struct WaylandActiveWindow {
    shared: OnceLock<Result<Arc<Shared>, String>>,
}

impl WaylandActiveWindow {
    fn shared(&self) -> &Result<Arc<Shared>, String> {
        self.shared.get_or_init(start)
    }
}

impl ActiveWindowSource for WaylandActiveWindow {
    fn support(&self) -> ActiveWindowSupport {
        match self.shared() {
            Ok(shared) if shared.lock().alive => ActiveWindowSupport::Available,
            Ok(_) => ActiveWindowSupport::Unavailable(
                "A conexão com o compositor foi perdida.".to_owned(),
            ),
            Err(reason) => ActiveWindowSupport::Unavailable(reason.clone()),
        }
    }

    fn active(&self) -> Option<ActiveWindow> {
        match self.shared() {
            Ok(shared) => shared.lock().active.clone(),
            Err(_) => None,
        }
    }
}

#[derive(Default)]
struct Inner {
    active: Option<ActiveWindow>,
    alive: bool,
}

struct Shared(Mutex<Inner>);

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Estado do laço de eventos (vive só na thread do observador).
struct Wl {
    tracker: Tracker<wayland_backend_id::Id>,
    shared: Arc<Shared>,
    /// Presente só no backend COSMIC.
    cosmic: Option<ZcosmicToplevelInfoV1>,
}

/// Evita citar `wayland_backend` (não é dependência direta).
mod wayland_backend_id {
    pub type Id = smithay_client_toolkit::reexports::client::backend::ObjectId;
}

impl Wl {
    fn publish(&self) {
        self.shared.lock().active = self.tracker.active();
    }
}

fn start() -> Result<Arc<Shared>, String> {
    let conn =
        Connection::connect_to_env().map_err(|e| format!("Sem conexão com o Wayland: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<Wl>(&conn)
        .map_err(|e| format!("Falha ao ler os globais do Wayland: {e}"))?;
    let qh = queue.handle();
    let shared = Arc::new(Shared(Mutex::new(Inner {
        active: None,
        alive: true,
    })));
    let mut state = Wl {
        tracker: Tracker::default(),
        shared: shared.clone(),
        cosmic: None,
    };

    // Os objetos ficam vivos até o fim do processo (a thread não termina
    // antes dele); guardá-los evita que o proxy seja descartado.
    let _wlr: Option<ZwlrForeignToplevelManagerV1> = globals.bind(&qh, 1..=3, ()).ok();
    let (_list, _info);
    if _wlr.is_some() {
        (_list, _info) = (None, None);
    } else {
        // COSMIC: `info` antes de `list`, para já existir quando chegarem
        // os primeiros `toplevel` da lista.
        _info = bind_cosmic_info(&globals, &qh);
        state.cosmic = _info.clone();
        _list = match &_info {
            Some(_) => globals
                .bind::<ExtForeignToplevelListV1, _, _>(&qh, 1..=1, ())
                .ok(),
            None => None,
        };
        if _list.is_none() {
            return Err(UNSUPPORTED.to_owned());
        }
    }

    // Três voltas: as janelas existentes, o pedido do estado de cada uma e a resposta.
    for _ in 0..3 {
        queue
            .roundtrip(&mut state)
            .map_err(|e| format!("Falha ao ler as janelas: {e}"))?;
    }

    std::thread::Builder::new()
        .name("mirax-janela-ativa".into())
        .spawn(move || {
            let _keep = (conn, _wlr, _list, _info);
            while queue.blocking_dispatch(&mut state).is_ok() {}
            state.shared.lock().alive = false;
            state.shared.lock().active = None;
        })
        .map_err(|e| format!("Falha ao iniciar a observação: {e}"))?;
    Ok(shared)
}

fn bind_cosmic_info(globals: &GlobalList, qh: &QueueHandle<Wl>) -> Option<ZcosmicToplevelInfoV1> {
    globals.bind(qh, 2..=3, ()).ok()
}

// ---------------------------------------------------------------- despacho

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Wl {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// wlr ---------------------------------------------------------------------

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for Wl {
    fn event(
        _: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        _: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(Wl, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for Wl {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event;
        let key = handle.id();
        match event {
            Event::Title { title } => state.tracker.set_title(key, title),
            Event::AppId { app_id } => state.tracker.set_app_id(key, app_id),
            Event::State { state: s } => state.tracker.set_focused(key, has_activated(&s)),
            Event::Closed => state.tracker.remove(&key),
            _ => return,
        }
        state.publish();
    }
}

// ext + cosmic ---------------------------------------------------------------

impl Dispatch<ExtForeignToplevelListV1, ()> for Wl {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            // Pede a extensão COSMIC (estado) para esta janela.
            if let Some(info) = &state.cosmic {
                info.get_cosmic_toplevel(&toplevel, qh, CosmicHandleData(toplevel.id()));
            }
        }
    }

    event_created_child!(Wl, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for Wl {
    fn event(
        state: &mut Self,
        handle: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_foreign_toplevel_handle_v1::Event;
        let key = handle.id();
        match event {
            Event::Title { title } => state.tracker.set_title(key, title),
            Event::AppId { app_id } => state.tracker.set_app_id(key, app_id),
            Event::Closed => {
                state.tracker.remove(&key);
                handle.destroy();
            }
            _ => return,
        }
        state.publish();
    }
}

/// Dado de cada handle COSMIC: o id do handle `ext` correspondente (a chave
/// usada no `Tracker`).
struct CosmicHandleData(wayland_backend_id::Id);

impl Dispatch<ZcosmicToplevelInfoV1, ()> for Wl {
    fn event(
        _: &mut Self,
        _: &ZcosmicToplevelInfoV1,
        _: zcosmic_toplevel_info_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    // O evento `toplevel` só existe para clientes da versão 1; ligamos a 2+,
    // então nunca chega. A macro exige a declaração mesmo assim.
    event_created_child!(Wl, ZcosmicToplevelInfoV1, [
        zcosmic_toplevel_info_v1::EVT_TOPLEVEL_OPCODE => (ZcosmicToplevelHandleV1, CosmicHandleData(wayland_backend_id::Id::null())),
    ]);
}

impl Dispatch<ZcosmicToplevelHandleV1, CosmicHandleData> for Wl {
    fn event(
        state: &mut Self,
        _: &ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        data: &CosmicHandleData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zcosmic_toplevel_handle_v1::Event::State { state: s } = event {
            state.tracker.set_focused(data.0.clone(), has_activated(&s));
            state.publish();
        }
    }
}
