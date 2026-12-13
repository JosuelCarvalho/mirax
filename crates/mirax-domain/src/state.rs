use crate::{
    crosshair::Crosshair, dynamic::DynamicCrosshair, profile::GameProfiles, shortcut::Shortcuts,
};

/// Estado do overlay na tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayState {
    pub visible: bool,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self { visible: true }
    }
}

/// Agregado persistido: a mira ativa + o estado do overlay + os perfis por jogo.
/// É o contrato compartilhado entre o editor e o overlay.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AppState {
    pub crosshair: Crosshair,
    pub overlay: OverlayState,
    /// Mira dinâmica (opcional, desligada por padrão).
    pub dynamic: DynamicCrosshair,
    /// Atalhos globais (o overlay os registra no sistema).
    pub shortcuts: Shortcuts,
    pub profiles: GameProfiles,
}

impl AppState {
    pub fn sanitized(self) -> Self {
        Self {
            crosshair: self.crosshair.sanitized(),
            dynamic: self.dynamic.sanitized(),
            profiles: self.profiles.sanitized(),
            ..self
        }
    }
}
