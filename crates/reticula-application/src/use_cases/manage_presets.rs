use std::sync::Arc;

use reticula_domain::{builtin_presets, Crosshair, Preset};

use crate::{
    error::{AppError, AppResult},
    ports::PresetRepository,
};

const MAX_NAME_LEN: usize = 40;

/// Caso de uso: listar, salvar e apagar presets.
/// Presets embutidos são somente leitura.
pub struct ManagePresets {
    repo: Arc<dyn PresetRepository>,
}

impl ManagePresets {
    pub fn new(repo: Arc<dyn PresetRepository>) -> Self {
        Self { repo }
    }

    /// Embutidos primeiro, depois os do usuário (ordem alfabética).
    pub fn list(&self) -> AppResult<Vec<Preset>> {
        let mut user = self.repo.list()?;
        user.sort_by_key(|p| p.name.to_lowercase());
        let mut all = builtin_presets();
        all.extend(user);
        Ok(all)
    }

    pub fn save(&self, name: &str, crosshair: &Crosshair) -> AppResult<Preset> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("Dê um nome ao preset.".into()));
        }
        if name.chars().count() > MAX_NAME_LEN {
            return Err(AppError::Validation(format!(
                "Nome muito longo (máx. {MAX_NAME_LEN} caracteres)."
            )));
        }
        if Self::is_builtin(name) {
            return Err(AppError::Validation(
                "Esse nome pertence a um preset embutido.".into(),
            ));
        }
        let preset = Preset::user(name, crosshair.clone().sanitized());
        self.repo.save(&preset)?;
        Ok(preset)
    }

    pub fn delete(&self, name: &str) -> AppResult<()> {
        if Self::is_builtin(name) {
            return Err(AppError::Validation(
                "Presets embutidos não podem ser apagados.".into(),
            ));
        }
        Ok(self.repo.delete(name)?)
    }

    fn is_builtin(name: &str) -> bool {
        builtin_presets()
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::InMemoryPresets;

    fn uc() -> ManagePresets {
        ManagePresets::new(Arc::new(InMemoryPresets::default()))
    }

    #[test]
    fn saves_and_lists_user_preset_after_builtins() {
        let uc = uc();
        uc.save("  Minha  ", &Crosshair::default()).unwrap();
        let all = uc.list().unwrap();
        let last = all.last().unwrap();
        assert_eq!(last.name, "Minha");
        assert!(!last.builtin);
        assert!(all[0].builtin);
    }

    #[test]
    fn rejects_empty_and_builtin_names() {
        let uc = uc();
        assert!(uc.save("   ", &Crosshair::default()).is_err());
        assert!(uc.save("clássica ciano", &Crosshair::default()).is_err());
        assert!(uc.delete("Ponto").is_err());
    }
}
