use std::sync::Arc;

use crate::{error::AppResult, ports::UpdatePrefsRepository};

/// Caso de uso: ligar/desligar a verificação automática de atualizações.
pub struct ConfigureUpdates {
    prefs: Arc<dyn UpdatePrefsRepository>,
}

impl ConfigureUpdates {
    pub fn new(prefs: Arc<dyn UpdatePrefsRepository>) -> Self {
        Self { prefs }
    }

    pub fn auto_check(&self) -> AppResult<bool> {
        Ok(self.prefs.load()?.auto_check)
    }

    pub fn set_auto_check(&self, enabled: bool) -> AppResult<()> {
        let mut prefs = self.prefs.load()?;
        prefs.auto_check = enabled;
        Ok(self.prefs.save(&prefs)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::UpdatePrefs;
    use crate::use_cases::fakes::InMemoryUpdatePrefs;

    #[test]
    fn toggles_auto_check_keeping_the_rest() {
        let repo = Arc::new(InMemoryUpdatePrefs::new(UpdatePrefs {
            last_check: Some(7),
            ..Default::default()
        }));
        let uc = ConfigureUpdates::new(repo.clone());
        assert!(uc.auto_check().unwrap());
        uc.set_auto_check(false).unwrap();
        assert!(!uc.auto_check().unwrap());
        assert_eq!(repo.get().last_check, Some(7));
    }
}
