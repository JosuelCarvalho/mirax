use crate::{crosshair::Crosshair, shortcut::Shortcuts};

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

/// Agregado persistido: a mira ativa + o estado do overlay.
/// É o contrato compartilhado entre o editor e o overlay.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AppState {
    pub crosshair: Crosshair,
    pub overlay: OverlayState,
    /// Atalhos globais (o overlay os registra no sistema).
    pub shortcuts: Shortcuts,
}

impl AppState {
    pub fn sanitized(self) -> Self {
        Self {
            crosshair: self.crosshair.sanitized(),
            ..self
        }
    }
}
