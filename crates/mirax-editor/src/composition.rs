//! Raiz de composição: o ÚNICO lugar deste binário que conhece os tipos
//! concretos da infraestrutura. Todo o resto (CLI e GUI) enxerga apenas os
//! casos de uso e as portas da camada de aplicação.

use std::sync::Arc;

use mirax_application::{
    Autostart, ControlOverlay, CrosshairRenderer, EditCrosshair, ManagePresets, OverlayProcess,
    PresetRepository, ShareCodec, ShareCrosshair, StateRepository, ToggleVisibility,
};
use mirax_infrastructure::{
    legacy, AppPaths, Base64ShareCodec, DesktopFileAutostart, JsonPresetRepository,
    JsonStateRepository, PidFileOverlayProcess, TinySkiaRenderer,
};

/// Serviços disponíveis para as camadas de apresentação.
#[derive(Clone)]
pub struct Services {
    pub edit: Arc<EditCrosshair>,
    pub visibility: Arc<ToggleVisibility>,
    pub presets: Arc<ManagePresets>,
    pub share: Arc<ShareCrosshair>,
    pub overlay: Arc<ControlOverlay>,
    pub renderer: Arc<dyn CrosshairRenderer>,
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
        let autostart: Arc<dyn Autostart> = Arc::new(DesktopFileAutostart::new(
            paths.autostart_file.clone(),
            overlay_bin,
        ));
        let renderer: Arc<dyn CrosshairRenderer> = Arc::new(TinySkiaRenderer::new());

        Self {
            edit: Arc::new(EditCrosshair::new(state_repo.clone())),
            visibility: Arc::new(ToggleVisibility::new(state_repo)),
            presets: Arc::new(ManagePresets::new(preset_repo)),
            share: Arc::new(ShareCrosshair::new(codec)),
            overlay: Arc::new(ControlOverlay::new(process, autostart)),
            renderer,
        }
    }
}
