//! Preferências do app (atualizador e aparência) em `~/.config/mirax/updates.json`.

use std::{io::ErrorKind, path::PathBuf};

use mirax_application::{PortError, ThemeChoice, UpdatePrefs, UpdatePrefsRepository};
use mirax_domain::{ReleaseAsset, ReleaseInfo, Version};
use serde::{Deserialize, Serialize};

use crate::atomic;

pub struct JsonUpdatePrefsRepository {
    path: PathBuf,
}

impl JsonUpdatePrefsRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct PrefsDto {
    version: u32,
    auto_check: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_check: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latest: Option<ReleaseDto>,
    /// "system" (padrão), "light" ou "dark".
    theme: String,
    reduce_motion: bool,
}

impl Default for PrefsDto {
    fn default() -> Self {
        Self {
            version: 1,
            auto_check: true,
            last_check: None,
            latest: None,
            theme: ThemeChoice::System.id().to_owned(),
            reduce_motion: false,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct ReleaseDto {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    page_url: String,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Serialize, Deserialize)]
struct AssetDto {
    name: String,
    url: String,
}

impl From<&ReleaseInfo> for ReleaseDto {
    fn from(r: &ReleaseInfo) -> Self {
        Self {
            version: r.version.to_string(),
            notes: r.notes.clone(),
            page_url: r.page_url.clone(),
            assets: r
                .assets
                .iter()
                .map(|a| AssetDto {
                    name: a.name.clone(),
                    url: a.url.clone(),
                })
                .collect(),
        }
    }
}

impl ReleaseDto {
    fn into_domain(self) -> Option<ReleaseInfo> {
        Some(ReleaseInfo {
            version: Version::parse(&self.version).ok()?,
            notes: self.notes,
            page_url: self.page_url,
            assets: self
                .assets
                .into_iter()
                .map(|a| ReleaseAsset {
                    name: a.name,
                    url: a.url,
                })
                .collect(),
        })
    }
}

impl UpdatePrefsRepository for JsonUpdatePrefsRepository {
    fn load(&self) -> Result<UpdatePrefs, PortError> {
        let dto: PrefsDto = match std::fs::read(&self.path) {
            // Arquivo corrompido não deve travar o app: volta ao padrão.
            Ok(bytes) => {
                serde_json::from_slice(crate::atomic::strip_bom(&bytes)).unwrap_or_default()
            }
            Err(e) if e.kind() == ErrorKind::NotFound => PrefsDto::default(),
            Err(e) => return Err(PortError::Io(e.to_string())),
        };
        Ok(UpdatePrefs {
            auto_check: dto.auto_check,
            last_check: dto.last_check,
            latest: dto.latest.and_then(ReleaseDto::into_domain),
            theme: ThemeChoice::from_id(&dto.theme),
            reduce_motion: dto.reduce_motion,
        })
    }

    fn save(&self, prefs: &UpdatePrefs) -> Result<(), PortError> {
        let dto = PrefsDto {
            version: 1,
            auto_check: prefs.auto_check,
            last_check: prefs.last_check,
            latest: prefs.latest.as_ref().map(ReleaseDto::from),
            theme: prefs.theme.id().to_owned(),
            reduce_motion: prefs.reduce_motion,
        };
        let json = serde_json::to_vec_pretty(&dto).map_err(|e| PortError::Format(e.to_string()))?;
        atomic::write(&self.path, &json).map_err(|e| PortError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn repo(name: &str) -> JsonUpdatePrefsRepository {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        JsonUpdatePrefsRepository::new(dir.join("updates.json"))
    }

    #[test]
    fn defaults_when_missing_or_corrupt() {
        let r = repo("prefs-default");
        assert_eq!(r.load().unwrap(), UpdatePrefs::default());
        fs::create_dir_all(r.path.parent().unwrap()).unwrap();
        fs::write(&r.path, "{lixo").unwrap();
        assert_eq!(r.load().unwrap(), UpdatePrefs::default());
    }

    #[test]
    fn roundtrip() {
        let r = repo("prefs-roundtrip");
        let prefs = UpdatePrefs {
            auto_check: false,
            last_check: Some(42),
            latest: Some(ReleaseInfo {
                version: Version::new(0, 2, 0),
                notes: "n".into(),
                page_url: "https://p".into(),
                assets: vec![ReleaseAsset {
                    name: "SHA256SUMS".into(),
                    url: "https://u".into(),
                }],
            }),
            theme: ThemeChoice::Dark,
            reduce_motion: true,
        };
        r.save(&prefs).unwrap();
        assert_eq!(r.load().unwrap(), prefs);
    }

    #[test]
    fn loads_with_and_without_utf8_bom() {
        for (name, bom) in [("sem", ""), ("com", "\u{feff}")] {
            let r = repo(&format!("prefs-bom-{name}"));
            fs::create_dir_all(r.path.parent().unwrap()).unwrap();
            fs::write(&r.path, format!("{bom}{{\"auto_check\":false}}")).unwrap();
            assert!(!r.load().unwrap().auto_check, "{name}");
        }
    }
}
