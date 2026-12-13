//! Atalhos globais: adaptadores independentes de plataforma (relatório em
//! disco e a implementação "indisponível"). O backend do Linux (portal) está
//! em `portal_hotkeys`; o do Windows (`RegisterHotKey`)
//! vive no overlay, porque precisa da fila de mensagens da janela.

use std::{io::ErrorKind, path::PathBuf};

use mirax_application::{
    GlobalHotkeys, HotkeyAvailability, HotkeyReport, HotkeyReportRepository, PortError,
};
use mirax_domain::{ShortcutAction, Shortcuts};
use serde::{Deserialize, Serialize};

use crate::atomic;

/// Backend de reserva: o sistema não oferece atalhos globais. Não registra
/// nada; só carrega o motivo para a interface explicar ao usuário.
pub struct UnavailableHotkeys {
    reason: String,
}

impl UnavailableHotkeys {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl GlobalHotkeys for UnavailableHotkeys {
    fn report(&self) -> HotkeyReport {
        HotkeyReport::unavailable(self.reason.clone())
    }
    fn apply(&self, _: &Shortcuts) {}
    fn drain_triggered(&self) -> Vec<ShortcutAction> {
        Vec::new()
    }
}

/// Relatório em `mirax-hotkeys.json` (pasta de execução, ao lado do PID).
pub struct JsonHotkeyReportRepository {
    path: PathBuf,
}

impl JsonHotkeyReportRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ReportDto {
    active: bool,
    reason: Option<String>,
    rejected: Vec<String>,
}

impl From<&HotkeyReport> for ReportDto {
    fn from(r: &HotkeyReport) -> Self {
        let (active, reason) = match &r.availability {
            HotkeyAvailability::Active => (true, None),
            HotkeyAvailability::Unavailable { reason } => (false, Some(reason.clone())),
        };
        Self {
            active,
            reason,
            rejected: r.rejected.iter().map(|a| a.id().to_owned()).collect(),
        }
    }
}

impl From<ReportDto> for HotkeyReport {
    fn from(d: ReportDto) -> Self {
        Self {
            availability: if d.active {
                HotkeyAvailability::Active
            } else {
                HotkeyAvailability::Unavailable {
                    reason: d.reason.unwrap_or_else(|| "motivo desconhecido".into()),
                }
            },
            rejected: d
                .rejected
                .iter()
                .filter_map(|id| ShortcutAction::from_id(id))
                .collect(),
        }
    }
}

impl HotkeyReportRepository for JsonHotkeyReportRepository {
    fn load(&self) -> Result<Option<HotkeyReport>, PortError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice::<ReportDto>(crate::atomic::strip_bom(&bytes))
                .map(|d| Some(d.into()))
                .map_err(|e| PortError::Format(e.to_string())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(PortError::Io(e.to_string())),
        }
    }

    fn save(&self, report: &HotkeyReport) -> Result<(), PortError> {
        let json = serde_json::to_vec_pretty(&ReportDto::from(report))
            .map_err(|e| PortError::Format(e.to_string()))?;
        atomic::write(&self.path, &json).map_err(|e| PortError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str) -> JsonHotkeyReportRepository {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        JsonHotkeyReportRepository::new(dir.join("mirax-hotkeys.json"))
    }

    #[test]
    fn missing_file_means_no_report() {
        assert_eq!(repo("hk-missing").load().unwrap(), None);
    }

    #[test]
    fn roundtrips_both_states() {
        let r = repo("hk-roundtrip");
        let unavailable = HotkeyReport::unavailable("sem portal");
        r.save(&unavailable).unwrap();
        assert_eq!(r.load().unwrap(), Some(unavailable));

        let partial = HotkeyReport {
            rejected: vec![ShortcutAction::NextPreset],
            ..HotkeyReport::active()
        };
        r.save(&partial).unwrap();
        assert_eq!(r.load().unwrap(), Some(partial));
    }

    #[test]
    fn unavailable_backend_reports_reason_and_does_nothing() {
        let h = UnavailableHotkeys::new("x");
        h.apply(&Shortcuts::default());
        assert!(h.drain_triggered().is_empty());
        assert_eq!(h.report(), HotkeyReport::unavailable("x"));
    }

    #[test]
    fn loads_with_and_without_utf8_bom() {
        let r = repo("hk-bom");
        r.save(&HotkeyReport::active()).unwrap();
        let json = std::fs::read_to_string(&r.path).unwrap();
        std::fs::write(&r.path, format!("\u{feff}{json}")).unwrap();
        assert_eq!(r.load().unwrap(), Some(HotkeyReport::active()));
    }
}
