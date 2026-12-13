use std::sync::Arc;

use crate::{
    error::AppResult,
    ports::{ThemeChoice, UpdatePrefsRepository},
};

/// Caso de uso: preferências do app — verificação automática de atualizações
/// e aparência da interface (tema, reduzir movimento).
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

    pub fn theme(&self) -> AppResult<ThemeChoice> {
        Ok(self.prefs.load()?.theme)
    }

    pub fn set_theme(&self, theme: ThemeChoice) -> AppResult<()> {
        let mut prefs = self.prefs.load()?;
        prefs.theme = theme;
        Ok(self.prefs.save(&prefs)?)
    }

    pub fn reduce_motion(&self) -> AppResult<bool> {
        Ok(self.prefs.load()?.reduce_motion)
    }

    pub fn set_reduce_motion(&self, enabled: bool) -> AppResult<()> {
        let mut prefs = self.prefs.load()?;
        prefs.reduce_motion = enabled;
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

    #[test]
    fn stores_appearance_keeping_the_rest() {
        let repo = Arc::new(InMemoryUpdatePrefs::new(UpdatePrefs {
            last_check: Some(7),
            ..Default::default()
        }));
        let uc = ConfigureUpdates::new(repo.clone());
        assert_eq!(uc.theme().unwrap(), ThemeChoice::System);
        assert!(!uc.reduce_motion().unwrap());
        uc.set_theme(ThemeChoice::Light).unwrap();
        uc.set_reduce_motion(true).unwrap();
        assert_eq!(uc.theme().unwrap(), ThemeChoice::Light);
        assert!(uc.reduce_motion().unwrap());
        assert_eq!(repo.get().last_check, Some(7));
    }
}
