use std::sync::Arc;

use mirax_domain::{builtin_presets, ActiveWindow, AppState, Crosshair};

use crate::ports::{ActiveWindowSource, ActiveWindowSupport, PresetRepository};

/// Qual mira deve aparecer agora e por quê.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileResolution {
    pub crosshair: Crosshair,
    /// Preset de uma regra que casou; `None` = mira padrão do estado.
    pub preset: Option<String>,
}

/// Caso de uso: dado o estado e a janela em foco, decide a mira efetiva.
///
/// Recurso desligado, janela desconhecida, nenhuma regra casando ou preset
/// da regra inexistente (apagado): cai na mira padrão do estado — nunca
/// deixa o overlay sem mira.
pub struct ResolveGameProfile {
    presets: Arc<dyn PresetRepository>,
    windows: Arc<dyn ActiveWindowSource>,
}

impl ResolveGameProfile {
    pub fn new(presets: Arc<dyn PresetRepository>, windows: Arc<dyn ActiveWindowSource>) -> Self {
        Self { presets, windows }
    }

    /// Janela em foco agora (leitura barata). O chamador compara com a
    /// anterior para só chamar [`Self::resolve`] quando algo mudou.
    pub fn active_window(&self) -> Option<ActiveWindow> {
        self.windows.active()
    }

    /// O sistema informa a janela em foco? (leitura barata)
    pub fn window_support(&self) -> ActiveWindowSupport {
        self.windows.support()
    }

    pub fn resolve(&self, state: &AppState, window: Option<&ActiveWindow>) -> ProfileResolution {
        let fallback = || ProfileResolution {
            crosshair: state.crosshair.clone(),
            preset: None,
        };
        if !state.profiles.enabled {
            return fallback();
        }
        let Some(rule) = window.and_then(|w| state.profiles.rule_for(w)) else {
            return fallback();
        };
        match self.find_preset(&rule.preset) {
            Some(crosshair) => ProfileResolution {
                crosshair: crosshair.sanitized(),
                preset: Some(rule.preset.clone()),
            },
            None => fallback(),
        }
    }

    fn find_preset(&self, name: &str) -> Option<Crosshair> {
        let user = self.presets.list().unwrap_or_default();
        user.into_iter()
            .chain(builtin_presets())
            .find(|p| p.name == name)
            .map(|p| p.crosshair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::fakes::{FakeActiveWindow, InMemoryPresets};
    use mirax_domain::{CrosshairStyle, Preset};

    fn setup() -> (ResolveGameProfile, AppState) {
        let dot = Crosshair {
            style: CrosshairStyle::Dot,
            ..Crosshair::default()
        };
        let presets = InMemoryPresets::default();
        presets
            .0
            .lock()
            .unwrap()
            .push(Preset::user("Meu ponto", dot));
        let uc = ResolveGameProfile::new(
            Arc::new(presets),
            Arc::new(FakeActiveWindow::new(Some("cs2"))),
        );
        let mut state = AppState::default();
        state.crosshair.thickness = 7.0;
        state.profiles.enabled = true;
        state.profiles.add_rule("cs2.exe", "Meu ponto").unwrap();
        state
            .profiles
            .add_rule("steam_app_*", "Cruz + ponto verde")
            .unwrap();
        (uc, state)
    }

    fn win(id: &str) -> ActiveWindow {
        ActiveWindow::new(id, "")
    }

    #[test]
    fn matching_rule_applies_user_preset() {
        let (uc, state) = setup();
        let r = uc.resolve(&state, Some(&win("CS2.EXE")));
        assert_eq!(r.preset.as_deref(), Some("Meu ponto"));
        assert_eq!(r.crosshair.style, CrosshairStyle::Dot);
    }

    #[test]
    fn matching_rule_applies_builtin_preset() {
        let (uc, state) = setup();
        let r = uc.resolve(&state, Some(&win("steam_app_730")));
        assert_eq!(r.preset.as_deref(), Some("Cruz + ponto verde"));
    }

    #[test]
    fn no_rule_falls_back_to_default_crosshair() {
        let (uc, state) = setup();
        let r = uc.resolve(&state, Some(&win("firefox")));
        assert_eq!(r.preset, None);
        assert_eq!(r.crosshair, state.crosshair);
    }

    #[test]
    fn unknown_window_falls_back() {
        let (uc, state) = setup();
        assert_eq!(uc.resolve(&state, None).crosshair, state.crosshair);
    }

    #[test]
    fn disabled_feature_ignores_rules() {
        let (uc, mut state) = setup();
        state.profiles.enabled = false;
        assert_eq!(uc.resolve(&state, Some(&win("cs2"))).preset, None);
    }

    #[test]
    fn missing_preset_falls_back() {
        let (uc, mut state) = setup();
        state.profiles.add_rule("valorant", "Apagado").unwrap();
        let r = uc.resolve(&state, Some(&win("valorant")));
        assert_eq!(r.preset, None);
        assert_eq!(r.crosshair, state.crosshair);
    }

    #[test]
    fn active_window_reads_the_source() {
        let src = Arc::new(FakeActiveWindow::new(None));
        let uc = ResolveGameProfile::new(Arc::new(InMemoryPresets::default()), src.clone());
        assert_eq!(uc.active_window(), None);
        src.focus(Some("cs2"));
        assert_eq!(uc.active_window().unwrap().id, "cs2");
    }
}
