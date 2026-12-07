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
//!
//! Atualizações: uma thread de fundo pergunta ao caso de uso
//! [`CheckForUpdates`] a cada hora (ele mesmo limita as consultas à rede a
//! uma por dia e respeita a opção "verificar automaticamente"). Havendo
//! versão nova, o menu ganha "⬆ Atualizar para vX.Y.Z"; ao clicar, a
//! instalação roda em outra thread e, se der certo, o overlay pede para ser
//! reiniciado com a versão nova (flag `restart`).

mod icon;
mod menu;

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use ksni::blocking::{Handle, TrayMethods};
use mirax_application::{
    CheckForUpdates, CrosshairRenderer, EditCrosshair, InstallOutcome, InstallUpdate,
    ManagePresets, OpenEditor, ToggleVisibility, Visibility,
};
use mirax_domain::{AppState, Preset, ReleaseInfo};

use menu::{Action, Entry, UpdateItem};

/// Frequência com que a thread de fundo pergunta por atualizações (a ida
/// à rede em si acontece no máximo uma vez por dia).
const UPDATE_POLL: Duration = Duration::from_secs(60 * 60);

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
    pub check_updates: Arc<CheckForUpdates>,
    pub install_update: Arc<InstallUpdate>,
}

/// Sinais da bandeja para o laço principal do overlay.
#[derive(Clone, Default)]
pub struct TrayFlags {
    /// "Sair" escolhido.
    pub quit: Arc<AtomicBool>,
    /// Atualização instalada: sair e iniciar o overlay novo.
    pub restart: Arc<AtomicBool>,
}

/// Situação da atualização dentro da bandeja.
#[derive(Debug, Clone, Default)]
enum UpdateState {
    #[default]
    None,
    Available(ReleaseInfo),
    Installing(ReleaseInfo),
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

/// Registra o ícone na bandeja. `flags.quit` é ligado quando o usuário
/// escolhe "Sair"; `flags.restart`, depois de instalar uma atualização.
pub fn spawn(
    services: TrayServices,
    initial: AppState,
    flags: TrayFlags,
) -> Result<TrayHandle, TrayError> {
    let check_updates = services.check_updates.clone();
    let mut tray = MiraxTray {
        services,
        flags,
        state: initial,
        presets: Vec::new(),
        icons: Vec::new(),
        update: UpdateState::None,
        status: None,
        handle: None,
    };
    tray.reload_presets();
    tray.render_icons();

    let handle = tray.spawn().map_err(|e| TrayError(e.to_string()))?;
    let own = handle.clone();
    handle.update(move |t| t.handle = Some(own));

    let checker = handle.clone();
    thread::Builder::new()
        .name("mirax-updates".into())
        .spawn(move || check_updates_periodically(check_updates, checker))
        .map_err(|e| TrayError(e.to_string()))?;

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

/// Pergunta por atualizações agora e depois a cada [`UPDATE_POLL`].
/// Erros (sem rede etc.) só vão para o log: nunca derrubam o overlay.
fn check_updates_periodically(uc: Arc<CheckForUpdates>, handle: Handle<MiraxTray>) {
    loop {
        match uc.execute(false) {
            Ok(Some(release)) => {
                if handle.update(|t| t.offer_update(release)).is_none() {
                    break;
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("mirax-overlay: não foi possível verificar atualizações ({e})"),
        }
        thread::sleep(UPDATE_POLL);
    }
}

struct MiraxTray {
    services: TrayServices,
    flags: TrayFlags,
    state: AppState,
    presets: Vec<Preset>,
    icons: Vec<ksni::Icon>,
    update: UpdateState,
    /// Mensagem curta mostrada na dica do ícone (resultado da atualização).
    status: Option<String>,
    /// O próprio serviço, para as threads de instalação avisarem o fim.
    handle: Option<Handle<MiraxTray>>,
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

    fn offer_update(&mut self, release: ReleaseInfo) {
        if !matches!(self.update, UpdateState::Installing(_)) {
            self.update = UpdateState::Available(release);
        }
    }

    fn update_item(&self) -> Option<UpdateItem> {
        match &self.update {
            UpdateState::None => None,
            UpdateState::Available(r) => Some(UpdateItem::Available(r.version)),
            UpdateState::Installing(r) => Some(UpdateItem::Busy(format!(
                "Atualizando para v{}…",
                r.version
            ))),
        }
    }

    /// Instala em outra thread (o download e a senha do administrador podem
    /// demorar); o resultado volta por [`Self::install_finished`].
    fn start_install(&mut self) {
        let UpdateState::Available(release) = &self.update else {
            return;
        };
        let (Some(handle), release) = (self.handle.clone(), release.clone()) else {
            return;
        };
        self.update = UpdateState::Installing(release.clone());
        self.status = Some(format!("Baixando a versão {}…", release.version));
        let uc = self.services.install_update.clone();
        let spawned = thread::Builder::new()
            .name("mirax-instalar".into())
            .spawn(move || {
                let result = uc.execute(&release).map_err(|e| e.to_string());
                handle.update(move |t| t.install_finished(release, result));
            });
        if let Err(e) = spawned {
            self.install_finished_err(format!("não foi possível iniciar a atualização ({e})"));
        }
    }

    fn install_finished(&mut self, release: ReleaseInfo, result: Result<InstallOutcome, String>) {
        match result {
            Ok(InstallOutcome::Installed(v)) => {
                self.update = UpdateState::None;
                self.status = Some(format!("Mirax atualizado para a versão {v}. Reiniciando…"));
                eprintln!("mirax-overlay: atualizado para {v}; reiniciando");
                self.flags.restart.store(true, Ordering::SeqCst);
                self.flags.quit.store(true, Ordering::SeqCst);
            }
            Ok(InstallOutcome::Handoff(v)) => {
                // O instalador troca os arquivos e reabre o overlay: só sair.
                self.update = UpdateState::None;
                self.status = Some(format!("Instalando a versão {v}…"));
                eprintln!("mirax-overlay: instalador da versão {v} iniciado; encerrando");
                self.flags.quit.store(true, Ordering::SeqCst);
            }
            Ok(InstallOutcome::Manual { .. }) => {
                self.status = Some(
                    "Esta instalação não se atualiza sozinha. Baixe a versão nova na página que abrimos."
                        .into(),
                );
                if let Err(e) = self.services.install_update.open_page(&release) {
                    eprintln!("mirax-overlay: não foi possível abrir a página ({e})");
                }
                self.update = UpdateState::Available(release);
            }
            Err(e) => {
                self.update = UpdateState::Available(release);
                self.install_finished_err(e);
            }
        }
    }

    fn install_finished_err(&mut self, error: String) {
        eprintln!("mirax-overlay: falha ao atualizar ({error})");
        self.status = Some(format!("Não foi possível atualizar: {error}"));
        if let UpdateState::Installing(r) = &self.update {
            self.update = UpdateState::Available(r.clone());
        }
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
            Action::InstallUpdate => {
                self.start_install();
                Ok(())
            }
            Action::Quit => {
                self.flags.quit.store(true, Ordering::SeqCst);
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
            Entry::Disabled { label } => StandardItem {
                label,
                enabled: false,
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
            description: {
                let visibility = if self.state.overlay.visible {
                    "Mira visível"
                } else {
                    "Mira oculta"
                };
                match (&self.status, &self.update) {
                    (Some(status), _) => format!("{visibility}\n{status}"),
                    (None, UpdateState::Available(r)) => {
                        format!("{visibility}\nVersão {} disponível", r.version)
                    }
                    _ => visibility.into(),
                }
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
            self.update_item().as_ref(),
        ))
    }

    /// Presets podem ter sido criados no editor desde a última abertura.
    fn menu_about_to_show(&mut self) {
        self.reload_presets();
    }
}
