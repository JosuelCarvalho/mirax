use std::{io::ErrorKind, path::PathBuf};

use mirax_application::{PortError, StateRepository};
use mirax_domain::AppState;

use crate::{atomic, dto::StateDto};

/// Estado em `~/.config/mirax/state.json`.
/// Arquivo ausente = estado padrão (primeira execução).
pub struct JsonStateRepository {
    path: PathBuf,
}

impl JsonStateRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl StateRepository for JsonStateRepository {
    fn load(&self) -> Result<AppState, PortError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice::<StateDto>(&bytes)
                .map(AppState::from)
                .map_err(|e| PortError::Format(e.to_string())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(AppState::default()),
            Err(e) => Err(PortError::Io(e.to_string())),
        }
    }

    fn save(&self, state: &AppState) -> Result<(), PortError> {
        let json = serde_json::to_vec_pretty(&StateDto::from(state))
            .map_err(|e| PortError::Format(e.to_string()))?;
        atomic::write(&self.path, &json).map_err(|e| PortError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::CrosshairStyle;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("state.json")
    }

    #[test]
    fn missing_file_yields_default() {
        let repo = JsonStateRepository::new(temp_file("missing").with_file_name("nada.json"));
        assert_eq!(repo.load().unwrap(), AppState::default());
    }

    #[test]
    fn roundtrip() {
        let repo = JsonStateRepository::new(temp_file("roundtrip"));
        let mut s = AppState::default();
        s.crosshair.style = CrosshairStyle::Brackets;
        s.crosshair.rotation = 33.0;
        s.overlay.visible = false;
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap(), s);
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_fields() {
        let path = temp_file("partial");
        std::fs::write(&path, r#"{"crosshair":{"style":"dot"}}"#).unwrap();
        let s = JsonStateRepository::new(path).load().unwrap();
        assert_eq!(s.crosshair.style, CrosshairStyle::Dot);
        assert!(s.overlay.visible);
    }

    #[test]
    fn old_state_without_profiles_loads_with_feature_off() {
        let path = temp_file("old-state");
        std::fs::write(
            &path,
            r#"{"version":1,"crosshair":{"style":"dot"},"overlay":{"visible":false}}"#,
        )
        .unwrap();
        let s = JsonStateRepository::new(path).load().unwrap();
        assert!(!s.profiles.enabled);
        assert!(s.profiles.rules.is_empty());
        assert!(!s.overlay.visible);
    }

    #[test]
    fn profiles_roundtrip() {
        let repo = JsonStateRepository::new(temp_file("profiles"));
        let mut s = AppState::default();
        s.profiles.enabled = true;
        s.profiles.add_rule("cs2.exe", "Clássica ciano").unwrap();
        s.profiles
            .add_rule("steam_app_*", "Cruz + ponto verde")
            .unwrap();
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap(), s);
    }

    #[test]
    fn partial_profiles_use_defaults() {
        let path = temp_file("partial-profiles");
        std::fs::write(
            &path,
            r#"{"profiles":{"rules":[{"pattern":"cs2","preset":"A"}]}}"#,
        )
        .unwrap();
        let s = JsonStateRepository::new(path).load().unwrap();
        assert!(!s.profiles.enabled);
        assert_eq!(s.profiles.rules.len(), 1);
    }
}
