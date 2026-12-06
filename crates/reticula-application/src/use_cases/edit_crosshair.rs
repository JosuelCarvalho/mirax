use std::sync::Arc;

use reticula_domain::{AppState, Crosshair};

use crate::{error::AppResult, ports::StateRepository};

/// Caso de uso: ler e gravar a mira ativa.
/// Garante que nada inválido é persistido.
pub struct EditCrosshair {
    repo: Arc<dyn StateRepository>,
}

impl EditCrosshair {
    pub fn new(repo: Arc<dyn StateRepository>) -> Self {
        Self { repo }
    }

    pub fn current(&self) -> AppResult<AppState> {
        Ok(self.repo.load()?.sanitized())
    }

    /// Valida, grava e devolve o estado efetivamente salvo.
    pub fn commit(&self, state: AppState) -> AppResult<AppState> {
        let state = state.sanitized();
        self.repo.save(&state)?;
        Ok(state)
    }

    /// Troca só a mira ativa (ex.: aplicar um preset), preservando o estado
    /// do overlay (visível/oculto).
    pub fn apply(&self, crosshair: Crosshair) -> AppResult<AppState> {
        let mut state = self.current()?;
        state.crosshair = crosshair;
        self.commit(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::InMemoryState;

    #[test]
    fn commit_sanitizes_before_saving() {
        let repo = Arc::new(InMemoryState::default());
        let uc = EditCrosshair::new(repo.clone());
        let mut s = AppState::default();
        s.crosshair.thickness = 1000.0;
        let saved = uc.commit(s).unwrap();
        assert!(saved.crosshair.thickness <= 12.0);
        assert_eq!(repo.load().unwrap(), saved);
    }

    #[test]
    fn apply_replaces_crosshair_and_keeps_visibility() {
        let repo = Arc::new(InMemoryState::default());
        let uc = EditCrosshair::new(repo.clone());
        let mut s = AppState::default();
        s.overlay.visible = false;
        uc.commit(s).unwrap();

        let dot = Crosshair {
            style: reticula_domain::CrosshairStyle::Dot,
            ..Crosshair::default()
        };
        let saved = uc.apply(dot.clone()).unwrap();
        assert_eq!(saved.crosshair, dot.sanitized());
        assert!(!saved.overlay.visible);
        assert_eq!(repo.load().unwrap(), saved);
    }
}
