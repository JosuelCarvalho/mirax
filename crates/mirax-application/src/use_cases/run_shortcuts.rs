use std::sync::{Arc, Mutex};

use mirax_domain::{ShortcutAction, Shortcuts};

use crate::{
    error::AppResult,
    ports::{GlobalHotkeys, HotkeyReport, HotkeyReportRepository},
    use_cases::{
        cycle_presets::{CyclePresets, Direction},
        toggle_visibility::{ToggleVisibility, Visibility},
    },
};

/// Resultado de uma ação disparada por atalho (para registrar em log).
#[derive(Debug)]
pub struct ShortcutOutcome {
    pub action: ShortcutAction,
    /// Mensagem de sucesso ou o erro.
    pub result: Result<String, String>,
}

#[derive(Default)]
struct Memory {
    applied: Option<Shortcuts>,
    published: Option<HotkeyReport>,
}

/// Caso de uso do overlay: mantém os atalhos globais registrados conforme
/// a configuração, executa as ações disparadas e publica a situação dos
/// atalhos para o editor mostrar.
///
/// Roda no overlay (processo sempre vivo); o editor só edita a
/// configuração e lê o relatório.
pub struct RunShortcuts {
    hotkeys: Arc<dyn GlobalHotkeys>,
    visibility: ToggleVisibility,
    cycle: CyclePresets,
    report: Arc<dyn HotkeyReportRepository>,
    memory: Mutex<Memory>,
}

impl RunShortcuts {
    pub fn new(
        hotkeys: Arc<dyn GlobalHotkeys>,
        visibility: ToggleVisibility,
        cycle: CyclePresets,
        report: Arc<dyn HotkeyReportRepository>,
    ) -> Self {
        Self {
            hotkeys,
            visibility,
            cycle,
            report,
            memory: Mutex::new(Memory::default()),
        }
    }

    /// Uma passada (chamada a cada tique do overlay): registra os atalhos
    /// se a configuração mudou, executa o que foi disparado e publica a
    /// situação se ela mudou.
    pub fn tick(&self, wanted: &Shortcuts) -> Vec<ShortcutOutcome> {
        let mut memory = self.memory.lock().unwrap_or_else(|e| e.into_inner());
        if memory.applied.as_ref() != Some(wanted) {
            self.hotkeys.apply(wanted);
            memory.applied = Some(*wanted);
        }
        let outcomes = self
            .hotkeys
            .drain_triggered()
            .into_iter()
            .map(|action| ShortcutOutcome {
                action,
                result: self.perform(action).map_err(|e| e.to_string()),
            })
            .collect();
        let report = self.hotkeys.report();
        if memory.published.as_ref() != Some(&report) && self.report.save(&report).is_ok() {
            memory.published = Some(report);
        }
        outcomes
    }

    fn perform(&self, action: ShortcutAction) -> AppResult<String> {
        Ok(match action {
            ShortcutAction::ToggleVisibility => {
                let visible = self.visibility.execute(Visibility::Toggle)?;
                if visible {
                    "mira visível"
                } else {
                    "mira oculta"
                }
                .to_owned()
            }
            ShortcutAction::NextPreset => self.cycle.execute(Direction::Next)?,
            ShortcutAction::PreviousPreset => self.cycle.execute(Direction::Previous)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ports::StateRepository,
        use_cases::{
            fakes::{FakeHotkeys, InMemoryPresets, InMemoryReport, InMemoryState},
            manage_presets::ManagePresets,
        },
    };
    use mirax_domain::builtin_presets;

    struct Setup {
        hotkeys: Arc<FakeHotkeys>,
        state: Arc<InMemoryState>,
        report: Arc<InMemoryReport>,
        uc: RunShortcuts,
    }

    fn setup(report: HotkeyReport) -> Setup {
        let hotkeys = Arc::new(FakeHotkeys::new(report));
        let state = Arc::new(InMemoryState::default());
        let report = Arc::new(InMemoryReport::default());
        let presets = Arc::new(ManagePresets::new(Arc::new(InMemoryPresets::default())));
        let uc = RunShortcuts::new(
            hotkeys.clone(),
            ToggleVisibility::new(state.clone()),
            CyclePresets::new(state.clone(), presets),
            report.clone(),
        );
        Setup {
            hotkeys,
            state,
            report,
            uc,
        }
    }

    #[test]
    fn applies_only_when_configuration_changes() {
        let s = setup(HotkeyReport::active());
        let mut wanted = Shortcuts::default();
        s.uc.tick(&wanted);
        s.uc.tick(&wanted);
        assert_eq!(s.hotkeys.applied.lock().unwrap().len(), 1);
        wanted.toggle = None;
        s.uc.tick(&wanted);
        assert_eq!(s.hotkeys.applied.lock().unwrap().len(), 2);
    }

    #[test]
    fn runs_triggered_actions() {
        let s = setup(HotkeyReport::active());
        let wanted = Shortcuts::default();
        s.hotkeys.press(ShortcutAction::ToggleVisibility);
        s.hotkeys.press(ShortcutAction::NextPreset);
        let out = s.uc.tick(&wanted);
        assert_eq!(out.len(), 2);
        assert_eq!(
            out[1].result.as_deref(),
            Ok(builtin_presets()[1].name.as_str())
        );
        let state = s.state.load().unwrap();
        assert!(!state.overlay.visible);
        assert_eq!(state.crosshair, builtin_presets()[1].crosshair);
        assert!(s.uc.tick(&wanted).is_empty());
    }

    #[test]
    fn publishes_report_once_and_again_when_it_changes() {
        let s = setup(HotkeyReport::unavailable("sem portal"));
        s.uc.tick(&Shortcuts::default());
        assert_eq!(
            s.report.0.lock().unwrap().clone(),
            Some(HotkeyReport::unavailable("sem portal"))
        );
        *s.report.0.lock().unwrap() = None;
        s.uc.tick(&Shortcuts::default());
        assert!(s.report.0.lock().unwrap().is_none(), "não republica igual");
        *s.hotkeys.report.lock().unwrap() = HotkeyReport::active();
        s.uc.tick(&Shortcuts::default());
        assert_eq!(
            s.report.0.lock().unwrap().clone(),
            Some(HotkeyReport::active())
        );
    }
}
