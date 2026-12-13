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
            Ok(bytes) => serde_json::from_slice::<StateDto>(atomic::strip_bom(&bytes))
                .map(AppState::from)
                .map_err(|e| {
                    PortError::Format(format!(
                        "{} está corrompido ({e}). Renomeie ou apague o arquivo \
                         para recomeçar; ele não foi alterado.",
                        self.path.display()
                    ))
                }),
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
    fn new_fields_roundtrip_and_old_files_get_defaults() {
        let repo = JsonStateRepository::new(temp_file("novos"));
        let mut s = AppState::default();
        s.crosshair.style = CrosshairStyle::Segmented;
        s.crosshair.count = 9;
        s.crosshair.pulse.enabled = true;
        s.crosshair.pulse.period = 3.0;
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap(), s);

        let path = temp_file("antigo");
        std::fs::write(&path, r#"{"version":1,"crosshair":{"style":"cross"}}"#).unwrap();
        let loaded = JsonStateRepository::new(path).load().unwrap();
        assert_eq!(loaded.crosshair.count, 4);
        assert!(!loaded.crosshair.pulse.enabled);
    }

    #[test]
    fn corrupt_file_error_names_path_and_next_step() {
        let path = temp_file("corrompido");
        std::fs::write(&path, "{ nao e json").unwrap();
        let msg = JsonStateRepository::new(path.clone())
            .load()
            .unwrap_err()
            .to_string();
        assert!(msg.contains(&path.display().to_string()), "{msg}");
        assert!(msg.contains("Renomeie ou apague"), "{msg}");
        assert_eq!(std::fs::read(&path).unwrap(), b"{ nao e json");
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_fields() {
        let path = temp_file("partial");
        std::fs::write(&path, r#"{"crosshair":{"style":"dot"}}"#).unwrap();
        let s = JsonStateRepository::new(path).load().unwrap();
        assert_eq!(s.crosshair.style, CrosshairStyle::Dot);
        assert!(s.overlay.visible);
        // state.json antigo, sem a seção "dynamic": mira dinâmica desligada.
        assert_eq!(s.dynamic, mirax_domain::DynamicCrosshair::default());
        assert!(!s.dynamic.enabled);
    }

    #[test]
    fn dynamic_roundtrip_and_partial_fields() {
        let path = temp_file("dynamic");
        let repo = JsonStateRepository::new(path.clone());
        let mut s = AppState::default();
        s.dynamic.enabled = true;
        s.dynamic.intensity = 12.0;
        s.dynamic.return_ms = 500;
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap(), s);

        std::fs::write(&path, r#"{"dynamic":{"enabled":true,"intensity":999}}"#).unwrap();
        let d = repo.load().unwrap().dynamic;
        assert!(d.enabled);
        assert_eq!(d.intensity, 30.0);
        assert_eq!(
            d.return_ms,
            mirax_domain::DynamicCrosshair::default().return_ms
        );
        // state.json antigo, sem o campo: portão de foco ligado.
        assert!(d.only_in_game);

        std::fs::write(&path, r#"{"dynamic":{"only_in_game":false}}"#).unwrap();
        assert!(!repo.load().unwrap().dynamic.only_in_game);
    }

    #[test]
    fn old_file_without_shortcuts_gets_defaults() {
        let path = temp_file("old-format");
        std::fs::write(&path, br#"{"version":1,"overlay":{"visible":false}}"#).unwrap();
        let state = JsonStateRepository::new(path).load().unwrap();
        assert!(!state.overlay.visible);
        assert_eq!(state.shortcuts, mirax_domain::Shortcuts::default());
    }

    #[test]
    fn shortcuts_roundtrip_including_cleared_ones() {
        let repo = JsonStateRepository::new(temp_file("shortcuts"));
        let mut s = AppState::default();
        s.shortcuts.toggle = Some("Ctrl+Alt+K".parse().unwrap());
        s.shortcuts.next_preset = None;
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap().shortcuts, s.shortcuts);
    }

    #[test]
    fn invalid_or_duplicate_shortcut_text_is_dropped() {
        let path = temp_file("bad-shortcuts");
        std::fs::write(
            &path,
            br#"{"shortcuts":{"toggle":"Ctrl+F9","next_preset":"ctrl+f9","previous_preset":"lixo"}}"#,
        )
        .unwrap();
        let s = JsonStateRepository::new(path).load().unwrap().shortcuts;
        assert_eq!(s.toggle, Some("Ctrl+F9".parse().unwrap()));
        assert_eq!(s.next_preset, None);
        assert_eq!(s.previous_preset, None);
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
    fn state_without_any_new_section_loads_with_defaults() {
        // state.json de antes de dynamic, shortcuts e profiles.
        let path = temp_file("pre-sections");
        std::fs::write(
            &path,
            r#"{"version":1,"crosshair":{"style":"cross"},"overlay":{"visible":true}}"#,
        )
        .unwrap();
        let s = JsonStateRepository::new(path).load().unwrap();
        assert_eq!(s.dynamic, mirax_domain::DynamicCrosshair::default());
        assert_eq!(s.shortcuts, mirax_domain::Shortcuts::default());
        assert_eq!(s.profiles, mirax_domain::GameProfiles::default());
        assert!(!s.profiles.enabled && !s.dynamic.enabled);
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

    #[test]
    fn loads_with_and_without_utf8_bom() {
        let json = r#"{"version":1,"crosshair":{"style":"dot"}}"#;
        for (name, bom) in [("bom-sem", ""), ("bom-com", "\u{feff}")] {
            let path = temp_file(name);
            std::fs::write(&path, format!("{bom}{json}")).unwrap();
            let s = JsonStateRepository::new(path).load().unwrap();
            assert_eq!(s.crosshair.style, CrosshairStyle::Dot, "{name}");
        }
    }

    #[test]
    fn unknown_style_in_user_state_is_tolerated() {
        let path = temp_file("estilo-desconhecido");
        std::fs::write(
            &path,
            r#"{"version":1,"crosshair":{"style":"segmented_circle"}}"#,
        )
        .unwrap();
        assert!(JsonStateRepository::new(path).load().is_ok());
    }
}
