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
//!
//! ## Reinício após atualização
//!
//! Quando a bandeja instala uma versão nova, o laço sai como em "Sair"; depois
//! de liberar o arquivo de PID, `main` dispara um processo destacado
//! (`sh -c 'sleep 1; exec <mirax-overlay>'`) que inicia o binário novo.

mod controller;
mod frame;
mod tray;
mod wayland;

use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mirax_application::{
    CheckForUpdates, CrosshairRenderer, EditCrosshair, EditorLauncher, InstallUpdate,
    ManagePresets, OpenEditor, PresetRepository, StateRepository, ToggleVisibility,
};
use mirax_domain::{AppState, Version};
use mirax_infrastructure::{
    legacy, session_env, AppPaths, FileChangeDetector, GitHubReleaseSource, JsonPresetRepository,
    JsonStateRepository, JsonUpdatePrefsRepository, PidFile, ProcessEditorLauncher, SelfUpdater,
    SystemClock, TinySkiaRenderer, XdgLinkOpener,
};

use controller::{ChangeSource, OverlayController, StateObserver};
use tray::{TrayFlags, TrayHandle, TrayNotifier, TrayServices};
use wayland::{Tick, WaylandError};

/// Intervalo de verificação de alterações no arquivo de estado.
const POLL_INTERVAL: Duration = Duration::from_millis(150);

fn main() -> ExitCode {
    // Antes de qualquer thread (bandeja) ou conexão Wayland — set_var é
    // seguro com o processo ainda single-thread. Iniciado por uma unidade
    // systemd do COSMIC, o ambiente pode não ter WAYLAND_DISPLAY; o valor
    // recuperado também é herdado pelo editor aberto pela bandeja.
    if session_env::ensure_wayland_display() == session_env::WaylandEnv::NotFound {
        eprintln!(
            "mirax-overlay: nenhuma sessão Wayland encontrada (WAYLAND_DISPLAY \
             não definido e nenhum socket wayland-N em $XDG_RUNTIME_DIR)"
        );
        return ExitCode::FAILURE;
    }

    let paths = AppPaths::from_env();
    // Configuração do nome antigo (Retícula), se for a primeira execução.
    legacy::migrate_from_reticula_or_warn(&paths, "mirax-overlay");

    let pid_guard = match PidFile::acquire(&paths.pid_file) {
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

    let flags = TrayFlags::default();
    let tray = start_tray(&paths, repo, renderer, controller.state(), flags.clone());
    if let Some(tray) = &tray {
        controller.observe(Box::new(tray.notifier()));
    }

    let result = run(controller, paths.pid_file.clone(), flags.quit);
    if let Some(tray) = tray {
        tray.shutdown();
    }

    // Libera o arquivo de PID antes de iniciar o overlay novo.
    drop(pid_guard);
    if flags.restart.load(Ordering::SeqCst) {
        restart_with_new_binary();
    }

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
    flags: TrayFlags,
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
        check_updates: Arc::new(CheckForUpdates::new(
            Arc::new(GitHubReleaseSource::new()),
            Arc::new(JsonUpdatePrefsRepository::new(paths.updates_file.clone())),
            Arc::new(SystemClock),
            current_version(),
        )),
        install_update: Arc::new(InstallUpdate::new(
            Arc::new(SelfUpdater::for_current_process(
                paths.update_cache_dir.clone(),
            )),
            Arc::new(XdgLinkOpener),
        )),
    };
    match tray::spawn(services, initial.clone(), flags) {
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

/// Versão deste binário (do `Cargo.toml` do workspace).
fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("versão do crate é semver")
}

/// Inicia o overlay recém-instalado num processo destacado. O `sleep` dá
/// tempo deste processo terminar (e o compositor soltar a superfície).
fn restart_with_new_binary() {
    let program = AppPaths::overlay_binary();
    let spawned = Command::new("sh")
        .args(["-c", "sleep 1; exec \"$0\""])
        .arg(&program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    match spawned {
        Ok(_) => eprintln!(
            "mirax-overlay: iniciando a versão nova ({})",
            program.display()
        ),
        Err(e) => eprintln!("mirax-overlay: não foi possível reiniciar ({e}); rode: mirax start"),
    }
}
