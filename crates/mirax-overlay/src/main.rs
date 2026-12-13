//! # mirax-overlay
//!
//! Raiz de composição do overlay: monta os adaptadores de infraestrutura,
//! injeta-os nos casos de uso e entrega os quadros à camada de apresentação
//! da plataforma:
//!
//! - Linux: superfície Wayland `wlr-layer-shell` (`wayland`) + bandeja SNI;
//!   atalhos globais pelo portal `GlobalShortcuts` (quando o compositor o tem);
//! - Windows: janela Win32 em camadas, clicável "através", com bandeja e
//!   atalhos globais na mesma thread (`win32`).
//!
//! ## Encerramento
//!
//! Também encerra limpo pelo item "Sair" do ícone na bandeja.
//!
//! Não instalamos handlers de sinal (exigiria `libc`/`signal-hook` ou a
//! feature `signals` do calloop). A escolha foi manter simples:
//! - Encerramento **limpo**: se o arquivo de PID for removido (por exemplo,
//!   pelo editor), o overlay percebe no próximo tique do timer e sai,
//!   descartando o guard normalmente.
//! - Encerramento por **sinal** (ou `TerminateProcess` no Windows): o
//!   processo morre e o arquivo de PID fica para trás; o `PidFile::acquire`
//!   seguinte detecta o PID obsoleto e o reaproveita.
//!
//! ## Reinício após atualização
//!
//! Linux: quando a bandeja instala uma versão nova, o laço sai como em
//! "Sair"; depois de liberar o arquivo de PID, `main` dispara um processo
//! destacado (`sh -c 'sleep 1; exec <mirax-overlay>'`) que inicia o binário
//! novo. Windows: o instalador (`setup.exe`) assume, o overlay só sai e o
//! próprio instalador o reabre no final.

// Sem janela de console no Windows (o overlay é um programa de bandeja).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod controller;
mod frame;
mod hotkeys;
mod shortcuts;
mod tick;
mod tray;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod win32;

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use mirax_application::{
    CheckForUpdates, CrosshairRenderer, CyclePresets, EditCrosshair, EditorLauncher, GlobalHotkeys,
    InstallUpdate, LinkOpener, ManagePresets, OpenEditor, PresetRepository, ResolveGameProfile,
    RunShortcuts, StateRepository, ToggleVisibility,
};
use mirax_domain::{AppState, Version};
use mirax_infrastructure::{
    active_window, legacy, AppPaths, FileChangeDetector, GitHubReleaseSource,
    JsonHotkeyReportRepository, JsonPresetRepository, JsonStateRepository,
    JsonUpdatePrefsRepository, PidFile, ProcessEditorLauncher, SelfUpdater, SystemClock,
    TinySkiaRenderer,
};

use controller::{ChangeSource, OverlayController, StateObserver};
use tray::{TrayFlags, TrayNotifier, TrayServices};

/// Intervalo de verificação de alterações no arquivo de estado.
const POLL_INTERVAL: Duration = Duration::from_millis(150);

/// Tudo o que o laço da plataforma precisa, já montado.
pub struct Overlay {
    pub controller: OverlayController,
    pub tray: TrayServices,
    pub flags: TrayFlags,
    pub pid_file: PathBuf,
    /// Monta o caso de uso dos atalhos globais em cima do backend da
    /// plataforma (que a plataforma cria: no Windows precisa da janela).
    pub build_shortcuts: Box<dyn FnOnce(Arc<dyn GlobalHotkeys>) -> RunShortcuts>,
}

fn main() -> ExitCode {
    // Antes de qualquer thread (bandeja) ou conexão Wayland — set_var é
    // seguro com o processo ainda single-thread. Iniciado por uma unidade
    // systemd do COSMIC, o ambiente pode não ter WAYLAND_DISPLAY; o valor
    // recuperado também é herdado pelo editor aberto pela bandeja.
    #[cfg(target_os = "linux")]
    {
        use mirax_infrastructure::session_env;
        if session_env::ensure_wayland_display() == session_env::WaylandEnv::NotFound {
            eprintln!(
                "mirax-overlay: nenhuma sessão Wayland encontrada (WAYLAND_DISPLAY \
                 não definido e nenhum socket wayland-N em $XDG_RUNTIME_DIR)"
            );
            return ExitCode::FAILURE;
        }
    }
    // Antes de criar qualquer janela: pixels físicos (mira nítida em 125%, 150%…).
    #[cfg(windows)]
    win32::enable_per_monitor_dpi();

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

    // Sem console no Windows: diagnósticos vão para mirax-overlay.log ao
    // lado do arquivo de PID (depois do guard, para uma segunda instância
    // não apagar o registro da que está rodando).
    #[cfg(windows)]
    if let Some(dir) = paths.pid_file.parent() {
        win32::redirect_stderr_if_missing(&dir.join("mirax-overlay.log"));
    }

    let repo: Arc<dyn StateRepository> =
        Arc::new(JsonStateRepository::new(paths.state_file.clone()));
    let renderer: Arc<dyn CrosshairRenderer> = Arc::new(TinySkiaRenderer::new());
    let overlay = Overlay {
        controller: build_controller(&paths, repo.clone(), renderer.clone()),
        tray: tray_services(&paths, repo.clone(), renderer),
        flags: TrayFlags::default(),
        pid_file: paths.pid_file.clone(),
        build_shortcuts: shortcuts_builder(&paths, repo.clone()),
    };
    let restart = overlay.flags.restart.clone();

    #[cfg(target_os = "linux")]
    let result = run_linux(overlay).map_err(|e| e.to_string());
    #[cfg(windows)]
    let result = win32::run(overlay, POLL_INTERVAL).map_err(|e| e.to_string());

    // Libera o arquivo de PID antes de iniciar o overlay novo.
    drop(pid_guard);
    if restart.load(Ordering::SeqCst) {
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
    // Perfis por jogo: a observação da janela em foco roda aqui, no overlay
    // (o processo sempre vivo). A fonte só abre conexão/consulta o sistema
    // quando o recurso está ligado em `state.json`.
    let profiles = ResolveGameProfile::new(
        Arc::new(JsonPresetRepository::new(paths.presets_file.clone())),
        active_window::open(),
    );
    // Mira dinâmica: a fonte de entrada só é criada se o usuário a ligar.
    // O relógio das animações é o do controlador (o mesmo do pulso).
    OverlayController::new(EditCrosshair::new(repo), renderer, changes)
        .with_profiles(profiles)
        .with_dynamic(Box::new(mirax_infrastructure::open_input_source))
}

/// Prepara a montagem do caso de uso dos atalhos globais.
fn shortcuts_builder(
    paths: &AppPaths,
    repo: Arc<dyn StateRepository>,
) -> Box<dyn FnOnce(Arc<dyn GlobalHotkeys>) -> RunShortcuts> {
    let presets_file = paths.presets_file.clone();
    let report_file = paths.hotkeys_file.clone();
    Box::new(move |hotkeys| {
        let presets = Arc::new(ManagePresets::new(Arc::new(JsonPresetRepository::new(
            presets_file,
        ))));
        RunShortcuts::new(
            hotkeys,
            ToggleVisibility::new(repo.clone()),
            CyclePresets::new(repo, presets),
            Arc::new(JsonHotkeyReportRepository::new(report_file)),
        )
    })
}

/// Linux: atalhos pelo portal GlobalShortcuts; sem ele, a funcionalidade
/// fica desligada e o motivo vai para a interface do editor.
#[cfg(target_os = "linux")]
fn linux_hotkeys() -> Arc<dyn GlobalHotkeys> {
    use mirax_infrastructure::{PortalHotkeys, UnavailableHotkeys};
    match PortalHotkeys::connect() {
        Ok(portal) => Arc::new(portal),
        Err(reason) => {
            eprintln!("mirax-overlay: atalhos globais desativados: {reason}");
            Arc::new(UnavailableHotkeys::new(reason))
        }
    }
}

/// Abre endereços no navegador padrão da plataforma.
fn link_opener() -> Arc<dyn LinkOpener> {
    #[cfg(windows)]
    let opener = Arc::new(mirax_infrastructure::ShellLinkOpener);
    #[cfg(not(windows))]
    let opener = Arc::new(mirax_infrastructure::XdgLinkOpener);
    opener
}

/// Monta os casos de uso da bandeja (e dos atalhos, no Windows).
fn tray_services(
    paths: &AppPaths,
    repo: Arc<dyn StateRepository>,
    renderer: Arc<dyn CrosshairRenderer>,
) -> TrayServices {
    let presets: Arc<dyn PresetRepository> =
        Arc::new(JsonPresetRepository::new(paths.presets_file.clone()));
    let launcher: Arc<dyn EditorLauncher> =
        Arc::new(ProcessEditorLauncher::new(AppPaths::editor_binary()));
    TrayServices {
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
            link_opener(),
        )),
    }
}

/// Linux: registra a bandeja (SNI) e roda o laço Wayland. Sem bandeja
/// disponível (sem barramento de sessão ou sem host SNI), segue sem ela.
#[cfg(target_os = "linux")]
fn run_linux(overlay: Overlay) -> Result<(), wayland::WaylandError> {
    let Overlay {
        mut controller,
        tray: services,
        flags,
        pid_file,
        build_shortcuts,
    } = overlay;
    let shortcuts = build_shortcuts(linux_hotkeys());
    let tray = match tray::spawn(services, controller.state().clone(), flags.clone()) {
        Ok(handle) => Some(handle),
        Err(e) => {
            eprintln!(
                "mirax-overlay: aviso: ícone na bandeja indisponível ({e}); \
                 o overlay continua sem ele"
            );
            None
        }
    };
    if let Some(tray) = &tray {
        controller.observe(Box::new(tray.notifier()));
    }

    let initial = controller.frame();
    let quit = flags.quit;
    let result = wayland::run(initial, POLL_INTERVAL, move || {
        shortcuts::pump(&shortcuts, &controller);
        let action = tick::next(&mut controller, &pid_file, &quit);
        (action, controller.next_delay(POLL_INTERVAL))
    });
    if let Some(tray) = tray {
        tray.shutdown();
    }
    result
}

/// Versão deste binário (do `Cargo.toml` do workspace).
fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("versão do crate é semver")
}

/// Inicia o overlay recém-instalado num processo destacado. O `sleep` dá
/// tempo deste processo terminar (e o compositor soltar a superfície).
#[cfg(unix)]
fn restart_with_new_binary() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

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

/// No Windows quem reabre o overlay é o instalador (`InstallOutcome::Handoff`);
/// a flag `restart` nunca é ligada lá.
#[cfg(windows)]
fn restart_with_new_binary() {}
