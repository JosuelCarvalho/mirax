//! Ícone na bandeja do sistema.
//!
//! Este módulo é o **núcleo** da bandeja, igual em todas as plataformas:
//! conhece apenas casos de uso da aplicação ([`TrayServices`]), o modelo do
//! menu ([`menu`]) e o ícone gerado a partir da mira ([`icon`]). O que muda
//! por sistema é só o *backend* que mostra o ícone e o menu:
//!
//! - Linux: `sni` — StatusNotifierItem via D-Bus (crate `ksni`), em threads
//!   próprias, então nunca bloqueia o laço Wayland;
//! - Windows: `crate::win32::tray` — `Shell_NotifyIconW` na mesma thread
//!   (e janela) do overlay.
//!
//! Comportamento comum:
//! - clique esquerdo: abrir o editor;
//! - clique do meio (Linux): mostrar/esconder a mira;
//! - clique direito: menu (ver [`menu::build`]).
//!
//! O backend recebe o estado mais recente por um canal ([`TrayNotifier`]) e
//! as threads de fundo alteram o núcleo por um [`Dispatch`], que entrega a
//! alteração na thread dona da bandeja.
//!
//! Atualizações: uma thread de fundo pergunta ao caso de uso
//! [`CheckForUpdates`] a cada hora (ele mesmo limita as consultas à rede a
//! uma por dia e respeita a opção "verificar automaticamente"). Havendo
//! versão nova, o menu ganha "⬆ Atualizar para vX.Y.Z"; ao clicar, a
//! instalação roda em outra thread e, se der certo, o overlay pede para ser
//! reiniciado com a versão nova (flag `restart`) — ou, quando o instalador
//! do sistema assume ([`InstallOutcome::Handoff`], Windows), só fecha.

pub mod icon;
pub mod menu;
#[cfg(target_os = "linux")]
mod sni;

#[cfg(target_os = "linux")]
pub use sni::spawn;

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use mirax_application::{
    CheckForUpdates, CrosshairRenderer, EditCrosshair, InstallOutcome, InstallUpdate,
    ManagePresets, OpenEditor, RenderedImage, ToggleVisibility, Visibility,
};
use mirax_domain::{AppState, Preset, ReleaseInfo};

use menu::{Action, Entry, UpdateItem};

/// Frequência com que a thread de fundo pergunta por atualizações (a ida
/// à rede em si acontece no máximo uma vez por dia).
const UPDATE_POLL: Duration = Duration::from_secs(60 * 60);

pub const TITLE: &str = "Mirax";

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
pub struct TrayError(pub String);

impl fmt::Display for TrayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Alteração do núcleo pedida por outra thread.
pub type Job = Box<dyn FnOnce(&mut TrayCore) + Send>;

/// Entrega um [`Job`] na thread dona da bandeja. Devolve `false` se a
/// bandeja já terminou (quem chama pode parar).
pub trait Dispatch: Send + Sync {
    fn dispatch(&self, job: Job) -> bool;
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

/// Inicia as threads de fundo da bandeja (atualizações e repasse de
/// estado) e devolve o canal que o controlador usa para avisar mudanças.
pub fn start_threads(
    check_updates: Arc<CheckForUpdates>,
    dispatcher: Arc<dyn Dispatch>,
) -> Result<TrayNotifier, TrayError> {
    let checker = dispatcher.clone();
    thread::Builder::new()
        .name("mirax-updates".into())
        .spawn(move || check_updates_periodically(check_updates, checker))
        .map_err(|e| TrayError(e.to_string()))?;

    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("mirax-tray".into())
        .spawn(move || forward_updates(rx, dispatcher))
        .map_err(|e| TrayError(e.to_string()))?;
    Ok(TrayNotifier(tx))
}

/// Aplica na bandeja os estados recebidos (só o mais recente de cada rajada).
/// Termina quando todos os [`TrayNotifier`] são descartados ou a bandeja fecha.
fn forward_updates(rx: Receiver<AppState>, dispatcher: Arc<dyn Dispatch>) {
    while let Ok(mut state) = rx.recv() {
        while let Ok(newer) = rx.try_recv() {
            state = newer;
        }
        if !dispatcher.dispatch(Box::new(move |tray| tray.refresh(state))) {
            break;
        }
    }
}

/// Pergunta por atualizações agora e depois a cada [`UPDATE_POLL`].
/// Erros (sem rede etc.) só vão para o log: nunca derrubam o overlay.
fn check_updates_periodically(uc: Arc<CheckForUpdates>, dispatcher: Arc<dyn Dispatch>) {
    loop {
        match uc.execute(false) {
            Ok(Some(release)) => {
                if !dispatcher.dispatch(Box::new(move |t| t.offer_update(release))) {
                    break;
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("mirax-overlay: não foi possível verificar atualizações ({e})"),
        }
        thread::sleep(UPDATE_POLL);
    }
}

/// Estado e ações da bandeja, independentes do backend.
pub struct TrayCore {
    services: TrayServices,
    flags: TrayFlags,
    state: AppState,
    presets: Vec<Preset>,
    /// Mira renderizada (fonte dos ícones).
    image: RenderedImage,
    update: UpdateState,
    /// Mensagem curta mostrada na dica do ícone (resultado da atualização).
    status: Option<String>,
    /// Entrega alterações na thread da bandeja (a instalação avisa o fim por ela).
    dispatcher: Option<Arc<dyn Dispatch>>,
}

impl TrayCore {
    pub fn new(services: TrayServices, initial: AppState, flags: TrayFlags) -> Self {
        let mut core = Self {
            services,
            flags,
            state: initial,
            presets: Vec::new(),
            image: RenderedImage::empty(0),
            update: UpdateState::None,
            status: None,
            dispatcher: None,
        };
        core.reload_presets();
        core.render_image();
        core
    }

    pub fn set_dispatcher(&mut self, dispatcher: Arc<dyn Dispatch>) {
        self.dispatcher = Some(dispatcher);
    }

    pub fn check_updates(&self) -> Arc<CheckForUpdates> {
        self.services.check_updates.clone()
    }

    pub fn visible(&self) -> bool {
        self.state.overlay.visible
    }

    /// Mira renderizada e se o ícone deve aparecer esmaecido (mira oculta).
    pub fn icon_source(&self) -> (&RenderedImage, bool) {
        (&self.image, !self.state.overlay.visible)
    }

    pub fn refresh(&mut self, state: AppState) {
        self.state = state;
        self.reload_presets();
        self.render_image();
    }

    pub fn reload_presets(&mut self) {
        match self.services.presets.list() {
            Ok(list) => self.presets = list,
            Err(e) => eprintln!("mirax-overlay: bandeja: falha ao ler os presets ({e})"),
        }
    }

    fn render_image(&mut self) {
        self.image = self.services.renderer.render(&self.state.crosshair);
    }

    /// Itens do menu para o estado atual.
    pub fn menu(&self) -> Vec<Entry> {
        menu::build(
            self.state.overlay.visible,
            &self.presets,
            &self.state.crosshair,
            self.update_item().as_ref(),
        )
    }

    /// Texto da dica do ícone (abaixo do título "Mirax").
    pub fn tooltip(&self) -> String {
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
        let (Some(dispatcher), release) = (self.dispatcher.clone(), release.clone()) else {
            return;
        };
        self.update = UpdateState::Installing(release.clone());
        self.status = Some(format!("Baixando a versão {}…", release.version));
        let uc = self.services.install_update.clone();
        let spawned = thread::Builder::new()
            .name("mirax-instalar".into())
            .spawn(move || {
                let result = uc.execute(&release).map_err(|e| e.to_string());
                dispatcher.dispatch(Box::new(move |t| t.install_finished(release, result)));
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

    /// Alterna a visibilidade a partir do estado gravado (atalho de teclado).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn toggle_visibility(&mut self) {
        match self.services.visibility.execute(Visibility::Toggle) {
            Ok(visible) => self.state.overlay.visible = visible,
            Err(e) => eprintln!("mirax-overlay: não foi possível alternar a mira ({e})"),
        }
    }

    pub fn perform(&mut self, action: Action) {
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
                })
            }
            Action::ApplyPreset(i) => match self.presets.get(i) {
                Some(preset) => self
                    .services
                    .edit
                    .apply(preset.crosshair.clone())
                    .map(|state| {
                        self.state = state;
                        self.render_image();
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
