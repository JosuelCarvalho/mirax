//! Ícone na bandeja do sistema (StatusNotifierItem via D-Bus, crate `ksni`).
//!
//! Driver independente de Wayland e do controlador: conhece apenas casos de
//! uso da aplicação ([`TrayServices`]) e recebe o estado mais recente por um
//! canal ([`TrayNotifier`]). Roda em threads próprias (a do `ksni` e uma de
//! atualização), então nunca bloqueia o laço Wayland.
//!
//! - clique esquerdo: abrir o editor;
//! - clique do meio: mostrar/esconder a mira;
//! - clique direito: menu (ver [`menu::build`]).

mod icon;
mod menu;

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use ksni::blocking::{Handle, TrayMethods};
use mirax_application::{
    CrosshairRenderer, EditCrosshair, ManagePresets, OpenEditor, ToggleVisibility, Visibility,
};
use mirax_domain::{AppState, Preset};

use menu::{Action, Entry};

/// Identificador estável do item.
const ID: &str = "mirax";
/// Ícone do tema usado quando a mira atual não tem pixels visíveis
/// (instalado em `hicolor/symbolic/apps/mirax-symbolic.svg`).
const FALLBACK_ICON: &str = "mirax-symbolic";
const TITLE: &str = "Mirax";
/// Lados dos pixmaps oferecidos ao host (ele escolhe o mais adequado).
const ICON_SIZES: [u32; 2] = [32, 64];

/// Casos de uso que a bandeja aciona.
pub struct TrayServices {
    pub edit: EditCrosshair,
    pub visibility: ToggleVisibility,
    pub presets: ManagePresets,
    pub open_editor: OpenEditor,
    pub renderer: Arc<dyn CrosshairRenderer>,
}

/// Falha ao registrar o ícone (sem barramento de sessão, sem watcher SNI…).
#[derive(Debug)]
pub struct TrayError(String);

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Bandeja em execução.
pub struct TrayHandle {
    handle: Handle<MiraxTray>,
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

/// Envia o estado mais recente para a bandeja, sem bloquear.
#[derive(Clone)]
pub struct TrayNotifier(Sender<AppState>);

impl TrayNotifier {
    pub fn notify(&self, state: &AppState) {
        // Erro só se a bandeja já terminou: nada a fazer.
        let _ = self.0.send(state.clone());
    }
}

/// Registra o ícone na bandeja. `quit` é ligado quando o usuário escolhe "Sair".
pub fn spawn(
    services: TrayServices,
    initial: AppState,
    quit: Arc<AtomicBool>,
) -> Result<TrayHandle, TrayError> {
    let mut tray = MiraxTray {
        services,
        quit,
        state: initial,
        presets: Vec::new(),
        icons: Vec::new(),
    };
    tray.reload_presets();
    tray.render_icons();

    let handle = tray.spawn().map_err(|e| TrayError(e.to_string()))?;
    let (tx, rx) = mpsc::channel();
    let updater = handle.clone();
    thread::Builder::new()
        .name("mirax-tray".into())
        .spawn(move || forward_updates(rx, updater))
        .map_err(|e| TrayError(e.to_string()))?;
    Ok(TrayHandle {
        handle,
        notifier: TrayNotifier(tx),
    })
}

/// Aplica na bandeja os estados recebidos (só o mais recente de cada rajada).
/// Termina quando todos os [`TrayNotifier`] são descartados ou o serviço fecha.
fn forward_updates(rx: Receiver<AppState>, handle: Handle<MiraxTray>) {
    while let Ok(mut state) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            state = newer;
        }
        if handle.update(|tray| tray.refresh(state)).is_none() {
            break;
        }
    }
}

struct MiraxTray {
    services: TrayServices,
    quit: Arc<AtomicBool>,
    state: AppState,
    presets: Vec<Preset>,
    icons: Vec<ksni::Icon>,
}

impl MiraxTray {
    fn refresh(&mut self, state: AppState) {
        self.state = state;
        self.reload_presets();
        self.render_icons();
    }

    fn reload_presets(&mut self) {
        match self.services.presets.list() {
            Ok(list) => self.presets = list,
            Err(e) => eprintln!("mirax-overlay: bandeja: falha ao ler os presets ({e})"),
        }
    }

    fn render_icons(&mut self) {
        let image = self.services.renderer.render(&self.state.crosshair);
        let faded = !self.state.overlay.visible;
        self.icons = ICON_SIZES
            .iter()
            .map(|&size| icon::crosshair_icon(&image, size, faded))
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
        let result = match action {
            Action::OpenEditor => self.services.open_editor.execute(),
            Action::SetVisible(visible) => {
                let v = if visible {
                    Visibility::Show
                } else {
                    Visibility::Hide
                };
                self.services.visibility.execute(v).map(|visible| {
                    // Reflete já; o overlay confirmará ao recarregar o estado.
                    self.state.overlay.visible = visible;
                    self.render_icons();
                })
            }
            Action::ApplyPreset(i) => match self.presets.get(i) {
                Some(preset) => self
                    .services
                    .edit
                    .apply(preset.crosshair.clone())
                    .map(|state| {
                        self.state = state;
                        self.render_icons();
                    }),
                None => Ok(()),
            },
            Action::Quit => {
                self.quit.store(true, Ordering::SeqCst);
                Ok(())
            }
        };
        if let Err(e) = result {
            eprintln!("mirax-overlay: bandeja: {e}");
        }
    }
}

/// Traduz o modelo puro do menu para itens do `ksni`.
fn to_ksni(entries: Vec<Entry>) -> Vec<ksni::MenuItem<MiraxTray>> {
    use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
    entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Item { label, action } => StandardItem {
                label,
                activate: Box::new(move |t: &mut MiraxTray| t.perform(action.clone())),
                ..Default::default()
            }
            .into(),
            Entry::Check {
                label,
                checked,
                action,
            } => CheckmarkItem {
                label,
                checked,
                activate: Box::new(move |t: &mut MiraxTray| t.perform(action.clone())),
                ..Default::default()
            }
            .into(),
            Entry::Submenu { label, entries } => SubMenu {
                label,
                submenu: to_ksni(entries),
                ..Default::default()
            }
            .into(),
            Entry::Separator => ksni::MenuItem::Separator,
        })
        .collect()
}

impl ksni::Tray for MiraxTray {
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
            description: if self.state.overlay.visible {
                "Mira visível".into()
            } else {
                "Mira oculta".into()
            },
            ..Default::default()
        }
    }

    /// Clique esquerdo.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.perform(Action::OpenEditor);
    }

    /// Clique do meio.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.perform(Action::SetVisible(!self.state.overlay.visible));
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        to_ksni(menu::build(
            self.state.overlay.visible,
            &self.presets,
            &self.state.crosshair,
        ))
    }

    /// Presets podem ter sido criados no editor desde a última abertura.
    fn menu_about_to_show(&mut self) {
        self.reload_presets();
    }
}
