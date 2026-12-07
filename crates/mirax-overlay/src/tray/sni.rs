//! Backend Linux da bandeja: StatusNotifierItem via D-Bus (crate `ksni`,
//! API bloqueante + executor `async-io`). Roda em threads próprias.

use std::sync::Arc;

use ksni::blocking::{Handle, TrayMethods};
use mirax_domain::AppState;

use super::{
    icon, start_threads, Dispatch, Job, TrayCore, TrayError, TrayFlags, TrayNotifier, TrayServices,
    TITLE,
};
use crate::tray::menu::{escape_dbus_mnemonic, Action, Entry};

/// Identificador estável do item.
const ID: &str = "mirax";
/// Ícone do tema usado quando a mira atual não tem pixels visíveis
/// (instalado em `hicolor/symbolic/apps/mirax-symbolic.svg`).
const FALLBACK_ICON: &str = "mirax-symbolic";
/// Lados dos pixmaps oferecidos ao host (ele escolhe o mais adequado).
const ICON_SIZES: [u32; 2] = [32, 64];

/// Bandeja em execução.
pub struct TrayHandle {
    handle: Handle<SniTray>,
    notifier: TrayNotifier,
}

impl TrayHandle {
    /// Canal para avisar a bandeja de mudanças de estado.
    pub fn notifier(&self) -> TrayNotifier {
        self.notifier.clone()
    }

    /// Remove o ícone do barramento e aguarda o término do serviço.
    pub fn shutdown(self) {
        self.handle.shutdown().wait();
    }
}

/// Entrega alterações ao serviço `ksni` (que atualiza ícone e menu depois).
struct SniDispatch(Handle<SniTray>);

impl Dispatch for SniDispatch {
    fn dispatch(&self, job: Job) -> bool {
        self.0
            .update(move |t| {
                job(&mut t.core);
                t.render_icons();
            })
            .is_some()
    }
}

/// Registra o ícone na bandeja. `flags.quit` é ligado quando o usuário
/// escolhe "Sair"; `flags.restart`, depois de instalar uma atualização.
pub fn spawn(
    services: TrayServices,
    initial: AppState,
    flags: TrayFlags,
) -> Result<TrayHandle, TrayError> {
    let mut tray = SniTray {
        core: TrayCore::new(services, initial, flags),
        icons: Vec::new(),
    };
    tray.render_icons();
    let check_updates = tray.core.check_updates();

    // Iniciado junto com a sessão, o overlay pode chegar antes do painel
    // (StatusNotifierWatcher): o ícone é registrado quando ele aparecer.
    let handle = tray
        .assume_sni_available(true)
        .spawn()
        .map_err(|e| TrayError(e.to_string()))?;
    let dispatcher: Arc<dyn Dispatch> = Arc::new(SniDispatch(handle.clone()));
    let own = dispatcher.clone();
    handle.update(move |t| t.core.set_dispatcher(own));

    let notifier = start_threads(check_updates, dispatcher)?;
    Ok(TrayHandle { handle, notifier })
}

struct SniTray {
    core: TrayCore,
    /// Pixmaps da mira atual (recalculados a cada mudança).
    icons: Vec<ksni::Icon>,
}

impl SniTray {
    fn render_icons(&mut self) {
        let (image, faded) = self.core.icon_source();
        self.icons = ICON_SIZES
            .iter()
            .map(|&size| icon::crosshair_icon(image, size, faded))
            // Mira sem pixels visíveis (ex.: imagem ausente): usa o ícone do tema.
            .filter(|i| i.data.as_chunks::<4>().0.iter().any(|px| px[0] > 0))
            .map(|i| ksni::Icon {
                width: i.width,
                height: i.height,
                data: i.data,
            })
            .collect();
    }

    fn perform(&mut self, action: Action) {
        self.core.perform(action);
        self.render_icons();
    }
}

/// Traduz o modelo puro do menu para itens do `ksni`.
fn to_ksni(entries: Vec<Entry>) -> Vec<ksni::MenuItem<SniTray>> {
    use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
    entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Item { label, action } => StandardItem {
                label: escape_dbus_mnemonic(&label),
                activate: Box::new(move |t: &mut SniTray| t.perform(action.clone())),
                ..Default::default()
            }
            .into(),
            Entry::Check {
                label,
                checked,
                action,
            } => CheckmarkItem {
                label: escape_dbus_mnemonic(&label),
                checked,
                activate: Box::new(move |t: &mut SniTray| t.perform(action.clone())),
                ..Default::default()
            }
            .into(),
            Entry::Disabled { label } => StandardItem {
                label: escape_dbus_mnemonic(&label),
                enabled: false,
                ..Default::default()
            }
            .into(),
            Entry::Submenu { label, entries } => SubMenu {
                label: escape_dbus_mnemonic(&label),
                submenu: to_ksni(entries),
                ..Default::default()
            }
            .into(),
            Entry::Separator => ksni::MenuItem::Separator,
        })
        .collect()
}

impl ksni::Tray for SniTray {
    fn id(&self) -> String {
        ID.into()
    }

    fn title(&self) -> String {
        TITLE.into()
    }

    fn icon_name(&self) -> String {
        // Hosts costumam preferir o nome ao pixmap: só o usamos como fallback.
        if self.icons.is_empty() {
            FALLBACK_ICON.into()
        } else {
            String::new()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icons.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: TITLE.into(),
            description: self.core.tooltip(),
            ..Default::default()
        }
    }

    /// Clique esquerdo.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.perform(Action::OpenEditor);
    }

    /// Clique do meio.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.perform(Action::SetVisible(!self.core.visible()));
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        to_ksni(self.core.menu())
    }

    /// Presets podem ter sido criados no editor desde a última abertura.
    fn menu_about_to_show(&mut self) {
        self.core.reload_presets();
    }
}
