use std::sync::Arc;

use mirax_domain::{GameProfiles, ProfileRule};

use crate::{
    error::{AppError, AppResult},
    ports::StateRepository,
};

/// Caso de uso: consultar e editar as regras de perfis por jogo
/// (usado pela linha de comando; o editor gráfico edita o estado em memória
/// e grava junto com o resto).
pub struct ManageProfiles {
    repo: Arc<dyn StateRepository>,
}

impl ManageProfiles {
    pub fn new(repo: Arc<dyn StateRepository>) -> Self {
        Self { repo }
    }

    pub fn profiles(&self) -> AppResult<GameProfiles> {
        Ok(self.repo.load()?.sanitized().profiles)
    }

    pub fn rules(&self) -> AppResult<Vec<ProfileRule>> {
        Ok(self.profiles()?.rules)
    }

    pub fn set_enabled(&self, enabled: bool) -> AppResult<()> {
        self.update(|p| {
            p.enabled = enabled;
            Ok(())
        })
    }

    pub fn add_rule(&self, pattern: &str, preset: &str) -> AppResult<()> {
        self.update(|p| p.add_rule(pattern, preset))
    }

    pub fn remove_rule(&self, index: usize) -> AppResult<()> {
        self.update(|p| {
            p.remove_rule(index);
            Ok(())
        })
    }

    fn update(&self, f: impl FnOnce(&mut GameProfiles) -> Result<(), String>) -> AppResult<()> {
        let mut state = self.repo.load()?.sanitized();
        f(&mut state.profiles).map_err(AppError::Validation)?;
        self.repo.save(&state)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::InMemoryState;

    #[test]
    fn add_list_remove_and_toggle_persist() {
        let repo = Arc::new(InMemoryState::default());
        let uc = ManageProfiles::new(repo.clone());
        assert!(!uc.profiles().unwrap().enabled);

        uc.add_rule("cs2", "Clássica ciano").unwrap();
        uc.add_rule("valorant", "Cruz + ponto verde").unwrap();
        uc.set_enabled(true).unwrap();
        assert_eq!(uc.rules().unwrap().len(), 2);
        assert!(repo.load().unwrap().profiles.enabled);

        uc.remove_rule(0).unwrap();
        assert_eq!(uc.rules().unwrap()[0].pattern, "valorant");
    }

    #[test]
    fn invalid_rule_is_a_validation_error_and_changes_nothing() {
        let repo = Arc::new(InMemoryState::default());
        let uc = ManageProfiles::new(repo.clone());
        assert!(matches!(uc.add_rule("", "A"), Err(AppError::Validation(_))));
        assert!(uc.rules().unwrap().is_empty());
    }

    #[test]
    fn editing_rules_keeps_the_crosshair() {
        let repo = Arc::new(InMemoryState::default());
        let mut s = repo.load().unwrap();
        s.crosshair.thickness = 9.0;
        repo.save(&s).unwrap();
        ManageProfiles::new(repo.clone())
            .add_rule("cs2", "A")
            .unwrap();
        assert_eq!(repo.load().unwrap().crosshair.thickness, 9.0);
    }
}
