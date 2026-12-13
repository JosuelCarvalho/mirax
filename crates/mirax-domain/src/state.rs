use crate::{crosshair::Crosshair, profile::GameProfiles};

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
    pub profiles: GameProfiles,
}

impl AppState {
    pub fn sanitized(self) -> Self {
        Self {
            crosshair: self.crosshair.sanitized(),
            profiles: self.profiles.sanitized(),
            ..self
        }
    }
}
