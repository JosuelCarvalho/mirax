//! # mirax-overlay
//!
//! Raiz de composição do overlay: monta os adaptadores de infraestrutura,
//! injeta-os nos casos de uso e entrega os quadros à camada Wayland.
//!
//! ## Encerramento (SIGTERM/SIGINT)
//!
//! Também encerra limpo pelo item "Sair" do ícone na bandeja.
//!
//! Não instalamos handlers de sinal (exigiria `libc`/`signal-hook` ou a
//! feature `signals` do calloop). A escolha foi manter simples:
//! - Encerramento **limpo**: se o arquivo de PID for removido (por exemplo,
//!   pelo editor), o overlay percebe no próximo tique do timer e sai,
//!   descartando o guard normalmente.
//! - Encerramento por **sinal**: o processo morre e o arquivo de PID fica para
//!   trás; o `PidFile::acquire` seguinte detecta o PID obsoleto e o reaproveita.

mod controller;
mod frame;
mod tray;
mod wayland;

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mirax_application::{
    CrosshairRenderer, EditCrosshair, EditorLauncher, ManagePresets, OpenEditor, PresetRepository,
    StateRepository, ToggleVisibility,
};
use mirax_domain::AppState;
use mirax_infrastructure::{
    legacy, AppPaths, FileChangeDetector, JsonPresetRepository, JsonStateRepository, PidFile,
    ProcessEditorLauncher, TinySkiaRenderer,
};

use controller::{ChangeSource, OverlayController, StateObserver};
use tray::{TrayHandle, TrayNotifier, TrayServices};
use wayland::{Tick, WaylandError};

/// Intervalo de verificação de alterações no arquivo de estado.
const POLL_INTERVAL: Duration = Duration::from_millis(150);

fn main() -> ExitCode {
    let paths = AppPaths::from_env();
    // Configuração do nome antigo (Retícula), se for a primeira execução.
    legacy::migrate_from_reticula_or_warn(&paths, "mirax-overlay");

    let _pid_guard = match PidFile::acquire(&paths.pid_file) {
        Ok(guard) => guard,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            println!("mirax-overlay: o overlay já está em execução.");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!(
                "mirax-overlay: não foi possível criar o arquivo de PID ({}): {e}",
                paths.pid_file.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let repo: Arc<dyn StateRepository> =
        Arc::new(JsonStateRepository::new(paths.state_file.clone()));
    let renderer: Arc<dyn CrosshairRenderer> = Arc::new(TinySkiaRenderer::new());
    let mut controller = build_controller(&paths, repo.clone(), renderer.clone());

    let quit = Arc::new(AtomicBool::new(false));
    let tray = start_tray(&paths, repo, renderer, controller.state(), quit.clone());
    if let Some(tray) = &tray {
        controller.observe(Box::new(tray.notifier()));
    }

    let result = run(controller, paths.pid_file.clone(), quit);
    if let Some(tray) = tray {
        tray.shutdown();
    }

    // `_pid_guard` é descartado ao sair de `main`, removendo o arquivo de PID.
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mirax-overlay: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Adapta o detector de alterações da infraestrutura à trait do controlador.
impl ChangeSource for FileChangeDetector {
    fn changed(&mut self) -> bool {
        FileChangeDetector::changed(self)
    }
}

/// Encaminha as mudanças de estado detectadas pelo controlador à bandeja.
impl StateObserver for TrayNotifier {
    fn state_changed(&mut self, state: &AppState) {
        self.notify(state);
    }
}

/// Monta adaptadores → caso de uso → controlador.
fn build_controller(
    paths: &AppPaths,
    repo: Arc<dyn StateRepository>,
    renderer: Arc<dyn CrosshairRenderer>,
) -> OverlayController {
    let changes = Box::new(FileChangeDetector::new(paths.state_file.clone()));
    OverlayController::new(EditCrosshair::new(repo), renderer, changes)
}

/// Monta os casos de uso da bandeja e a registra. Sem bandeja disponível
/// (sem barramento de sessão ou sem host SNI), o overlay segue sem ela.
fn start_tray(
    paths: &AppPaths,
    repo: Arc<dyn StateRepository>,
    renderer: Arc<dyn CrosshairRenderer>,
    initial: &AppState,
    quit: Arc<AtomicBool>,
) -> Option<TrayHandle> {
    let presets: Arc<dyn PresetRepository> =
        Arc::new(JsonPresetRepository::new(paths.presets_file.clone()));
    let launcher: Arc<dyn EditorLauncher> =
        Arc::new(ProcessEditorLauncher::new(AppPaths::editor_binary()));
    let services = TrayServices {
        edit: EditCrosshair::new(repo.clone()),
        visibility: ToggleVisibility::new(repo),
        presets: ManagePresets::new(presets),
        open_editor: OpenEditor::new(launcher),
        renderer,
    };
    match tray::spawn(services, initial.clone(), quit) {
        Ok(handle) => Some(handle),
        Err(e) => {
            eprintln!(
                "mirax-overlay: aviso: ícone na bandeja indisponível ({e}); \
                 o overlay continua sem ele"
            );
            None
        }
    }
}

fn run(
    mut controller: OverlayController,
    pid_file: PathBuf,
    quit: Arc<AtomicBool>,
) -> Result<(), WaylandError> {
    let initial = controller.frame();
    wayland::run(initial, POLL_INTERVAL, move || {
        if quit.load(Ordering::SeqCst) {
            eprintln!("mirax-overlay: \"Sair\" escolhido na bandeja; encerrando");
            return Tick::Quit;
        }
        if !pid_file.exists() {
            eprintln!("mirax-overlay: arquivo de PID removido; encerrando");
            return Tick::Quit;
        }
        match controller.poll() {
            Some(frame) => Tick::Redraw(frame),
            None => Tick::Idle,
        }
    })
}
