//! Raiz de composição: o ÚNICO lugar deste binário que conhece os tipos
//! concretos da infraestrutura. Todo o resto (CLI e GUI) enxerga apenas os
//! casos de uso e as portas da camada de aplicação.

use std::{
    process::{Command, Stdio},
    sync::Arc,
};

use mirax_application::{
    ActiveWindowSource, Autostart, CheckForUpdates, ConfigureUpdates, ControlOverlay,
    CrosshairRenderer, CyclePresets, EditCrosshair, HotkeyReportRepository, InputAvailability,
    InstallUpdate, LinkOpener, ManagePresets, ManageProfiles, OverlayProcess, PresetRepository,
    PreviewBackgrounds, ShareCodec, ShareCrosshair, StateRepository, ToggleVisibility,
    UpdatePrefsRepository,
};
use mirax_domain::Version;
use mirax_infrastructure::{
    active_window, legacy, AppPaths, Base64ShareCodec, GitHubReleaseSource, ImageCrateLoader,
    JsonHotkeyReportRepository, JsonPresetRepository, JsonStateRepository,
    JsonUpdatePrefsRepository, PidFileOverlayProcess, SelfUpdater, SteamScreenshotFinder,
    SystemClock, TinySkiaRenderer,
};
#[cfg(not(windows))]
use mirax_infrastructure::{DesktopFileAutostart, XdgLinkOpener};
#[cfg(windows)]
use mirax_infrastructure::{RegistryRunAutostart, ShellLinkOpener};

/// Serviços disponíveis para as camadas de apresentação.
#[derive(Clone)]
pub struct Services {
    pub edit: Arc<EditCrosshair>,
    pub visibility: Arc<ToggleVisibility>,
    pub presets: Arc<ManagePresets>,
    pub share: Arc<ShareCrosshair>,
    pub overlay: Arc<ControlOverlay>,
    pub renderer: Arc<dyn CrosshairRenderer>,
    pub check_updates: Arc<CheckForUpdates>,
    pub configure_updates: Arc<ConfigureUpdates>,
    pub install_update: Arc<InstallUpdate>,
    pub backgrounds: Arc<PreviewBackgrounds>,
    /// Verifica (sem ler eventos) se a entrada pode ser lida, para a mira dinâmica.
    pub probe_input: fn() -> InputAvailability,
    pub cycle_presets: Arc<CyclePresets>,
    /// Situação dos atalhos globais, publicada pelo overlay.
    pub hotkey_report: Arc<dyn HotkeyReportRepository>,
    pub profiles: Arc<ManageProfiles>,
    /// Janela em foco (usada só para "capturar" um programa ao criar regras;
    /// quem aplica os perfis é o overlay).
    pub active_window: Arc<dyn ActiveWindowSource>,
}

impl Services {
    /// Monta o grafo de objetos a partir dos caminhos padrão (XDG),
    /// importando antes a configuração do nome antigo (Retícula), se houver.
    pub fn from_env() -> Self {
        let paths = AppPaths::from_env();
        legacy::migrate_from_reticula_or_warn(&paths, "mirax");
        Self::build(&paths)
    }

    pub fn build(paths: &AppPaths) -> Self {
        let overlay_bin = AppPaths::overlay_binary();

        let state_repo: Arc<dyn StateRepository> =
            Arc::new(JsonStateRepository::new(paths.state_file.clone()));
        let preset_repo: Arc<dyn PresetRepository> =
            Arc::new(JsonPresetRepository::new(paths.presets_file.clone()));
        let codec: Arc<dyn ShareCodec> = Arc::new(Base64ShareCodec);
        let process: Arc<dyn OverlayProcess> = Arc::new(PidFileOverlayProcess::new(
            paths.pid_file.clone(),
            overlay_bin.clone(),
        ));
        // Início automático: arquivo .desktop (XDG) ou valor Run do registro.
        #[cfg(not(windows))]
        let autostart: Arc<dyn Autostart> = Arc::new(DesktopFileAutostart::new(
            paths.autostart_file.clone(),
            overlay_bin,
        ));
        #[cfg(windows)]
        let autostart: Arc<dyn Autostart> = Arc::new(RegistryRunAutostart::new(overlay_bin));
        #[cfg(not(windows))]
        let links: Arc<dyn LinkOpener> = Arc::new(XdgLinkOpener);
        #[cfg(windows)]
        let links: Arc<dyn LinkOpener> = Arc::new(ShellLinkOpener);
        let renderer: Arc<dyn CrosshairRenderer> = Arc::new(TinySkiaRenderer::new());
        let update_prefs: Arc<dyn UpdatePrefsRepository> =
            Arc::new(JsonUpdatePrefsRepository::new(paths.updates_file.clone()));

        let presets = Arc::new(ManagePresets::new(preset_repo));

        Self {
            edit: Arc::new(EditCrosshair::new(state_repo.clone())),
            cycle_presets: Arc::new(CyclePresets::new(state_repo.clone(), presets.clone())),
            profiles: Arc::new(ManageProfiles::new(state_repo.clone())),
            active_window: active_window::open(),
            visibility: Arc::new(ToggleVisibility::new(state_repo)),
            presets,
            hotkey_report: Arc::new(JsonHotkeyReportRepository::new(paths.hotkeys_file.clone())),
            share: Arc::new(ShareCrosshair::new(codec)),
            overlay: Arc::new(ControlOverlay::new(process, autostart)),
            renderer,
            check_updates: Arc::new(CheckForUpdates::new(
                Arc::new(GitHubReleaseSource::new()),
                update_prefs.clone(),
                Arc::new(SystemClock),
                current_version(),
            )),
            configure_updates: Arc::new(ConfigureUpdates::new(update_prefs)),
            install_update: Arc::new(InstallUpdate::new(
                Arc::new(SelfUpdater::for_current_process(
                    paths.update_cache_dir.clone(),
                )),
                links,
            )),
            backgrounds: Arc::new(PreviewBackgrounds::new(
                Arc::new(SteamScreenshotFinder::from_env()),
                Arc::new(ImageCrateLoader),
            )),
            probe_input: mirax_infrastructure::probe_input_access,
        }
    }
}

/// Versão deste binário (do `Cargo.toml` do workspace).
pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("versão do crate é semver")
}

/// Abre de novo o editor (já atualizado) num processo destacado, depois que
/// este fechar. Usado após instalar uma atualização.
#[cfg(unix)]
pub fn relaunch_editor() -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    Command::new("sh")
        .args(["-c", "sleep 1; exec \"$0\""])
        .arg(AppPaths::editor_binary())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// No Windows a atualização é entregue ao instalador (`Handoff`), que fecha
/// o editor; isto só serve de reserva e abre o editor de novo na hora.
#[cfg(windows)]
pub fn relaunch_editor() -> Result<(), String> {
    Command::new(AppPaths::editor_binary())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
