use std::sync::Arc;

use crate::{
    error::{AppError, AppResult},
    ports::StateRepository,
    use_cases::manage_presets::ManagePresets,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Next,
    Previous,
}

/// Caso de uso: trocar a mira ativa pelo próximo/anterior preset da lista
/// (embutidos primeiro, depois os do usuário; a lista dá a volta).
///
/// O "preset atual" é o primeiro cuja mira é idêntica à ativa. Se a mira
/// foi editada e não corresponde a nenhum, "próximo" vai ao primeiro
/// preset e "anterior" ao último.
pub struct CyclePresets {
    repo: Arc<dyn StateRepository>,
    presets: Arc<ManagePresets>,
}

impl CyclePresets {
    pub fn new(repo: Arc<dyn StateRepository>, presets: Arc<ManagePresets>) -> Self {
        Self { repo, presets }
    }

    /// Aplica o preset vizinho e devolve o nome dele.
    pub fn execute(&self, direction: Direction) -> AppResult<String> {
        let list = self.presets.list()?;
        let mut state = self.repo.load()?;
        let current = list.iter().position(|p| p.crosshair == state.crosshair);
        let index = neighbor(list.len(), current, direction)
            .ok_or_else(|| AppError::Validation("Não há presets.".into()))?;
        state.crosshair = list[index].crosshair.clone();
        self.repo.save(&state)?;
        Ok(list[index].name.clone())
    }
}

/// Índice do vizinho de `current` numa lista circular de `len` itens.
fn neighbor(len: usize, current: Option<usize>, direction: Direction) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (current, direction) {
        (Some(i), Direction::Next) => (i + 1) % len,
        (Some(i), Direction::Previous) => (i + len - 1) % len,
        (None, Direction::Next) => 0,
        (None, Direction::Previous) => len - 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::{InMemoryPresets, InMemoryState};
    use mirax_domain::{builtin_presets, Crosshair};

    #[test]
    fn neighbor_wraps_around() {
        assert_eq!(neighbor(0, None, Direction::Next), None);
        assert_eq!(neighbor(3, Some(2), Direction::Next), Some(0));
        assert_eq!(neighbor(3, Some(0), Direction::Previous), Some(2));
        assert_eq!(neighbor(3, Some(1), Direction::Next), Some(2));
        assert_eq!(neighbor(3, None, Direction::Next), Some(0));
        assert_eq!(neighbor(3, None, Direction::Previous), Some(2));
    }

    fn setup() -> (Arc<InMemoryState>, CyclePresets) {
        let repo = Arc::new(InMemoryState::default());
        let presets = Arc::new(ManagePresets::new(Arc::new(InMemoryPresets::default())));
        (repo.clone(), CyclePresets::new(repo, presets))
    }

    #[test]
    fn cycles_through_builtins_and_persists() {
        let (repo, uc) = setup();
        let builtins = builtin_presets();
        // A mira padrão é a do primeiro preset embutido.
        assert_eq!(repo.load().unwrap().crosshair, builtins[0].crosshair);
        assert_eq!(uc.execute(Direction::Next).unwrap(), builtins[1].name);
        assert_eq!(repo.load().unwrap().crosshair, builtins[1].crosshair);
        assert_eq!(uc.execute(Direction::Previous).unwrap(), builtins[0].name);
        assert_eq!(
            uc.execute(Direction::Previous).unwrap(),
            builtins.last().unwrap().name
        );
        assert_eq!(uc.execute(Direction::Next).unwrap(), builtins[0].name);
    }

    #[test]
    fn edited_crosshair_starts_from_the_ends_and_keeps_visibility() {
        let (repo, uc) = setup();
        let mut s = repo.load().unwrap();
        s.crosshair = Crosshair {
            gap: 9.0,
            ..Crosshair::default()
        };
        s.overlay.visible = false;
        repo.save(&s).unwrap();
        assert_eq!(
            uc.execute(Direction::Next).unwrap(),
            builtin_presets()[0].name
        );
        assert!(!repo.load().unwrap().overlay.visible);
    }

    #[test]
    fn cycling_with_game_profiles_only_changes_the_saved_crosshair() {
        let (repo, uc) = setup();
        let mut s = repo.load().unwrap();
        s.profiles.enabled = true;
        s.profiles.add_rule("cs2.exe", "Qualquer").unwrap();
        repo.save(&s).unwrap();
        let first = uc.execute(Direction::Next).unwrap();
        let saved = repo.load().unwrap().crosshair;
        // O ciclo segue a mira salva (nunca a do perfil) e preserva as regras.
        let second = uc.execute(Direction::Next).unwrap();
        assert_ne!(first, second);
        assert_ne!(repo.load().unwrap().crosshair, saved);
        assert_eq!(repo.load().unwrap().profiles, s.profiles);
    }
}
