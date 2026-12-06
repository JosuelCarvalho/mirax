use std::sync::Arc;

use crate::{error::AppResult, ports::StateRepository};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Show,
    Hide,
    Toggle,
}

/// Caso de uso: mostrar/esconder a mira (usado por atalhos globais via CLI).
pub struct ToggleVisibility {
    repo: Arc<dyn StateRepository>,
}

impl ToggleVisibility {
    pub fn new(repo: Arc<dyn StateRepository>) -> Self {
        Self { repo }
    }

    /// Devolve a visibilidade resultante.
    pub fn execute(&self, action: Visibility) -> AppResult<bool> {
        let mut state = self.repo.load()?;
        state.overlay.visible = match action {
            Visibility::Show => true,
            Visibility::Hide => false,
            Visibility::Toggle => !state.overlay.visible,
        };
        self.repo.save(&state)?;
        Ok(state.overlay.visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::InMemoryState;

    #[test]
    fn toggle_flips_and_persists() {
        let repo = Arc::new(InMemoryState::default());
        let uc = ToggleVisibility::new(repo.clone());
        assert!(!uc.execute(Visibility::Toggle).unwrap());
        assert!(uc.execute(Visibility::Toggle).unwrap());
        assert!(!uc.execute(Visibility::Hide).unwrap());
        assert!(!repo.load().unwrap().overlay.visible);
    }
}
