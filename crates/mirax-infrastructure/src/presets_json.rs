use std::{io::ErrorKind, path::PathBuf};

use mirax_application::{PortError, PresetRepository};
use mirax_domain::Preset;

use crate::{
    atomic,
    dto::{PresetDto, PresetsDto, FORMAT_VERSION},
};

/// Presets do usuário em `~/.config/mirax/presets.json`.
pub struct JsonPresetRepository {
    path: PathBuf,
}

impl JsonPresetRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> Result<PresetsDto, PortError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(atomic::strip_bom(&bytes))
                .map_err(|e| PortError::Format(e.to_string())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(PresetsDto::default()),
            Err(e) => Err(PortError::Io(e.to_string())),
        }
    }

    fn write(&self, mut dto: PresetsDto) -> Result<(), PortError> {
        dto.version = FORMAT_VERSION;
        let json = serde_json::to_vec_pretty(&dto).map_err(|e| PortError::Format(e.to_string()))?;
        atomic::write(&self.path, &json).map_err(|e| PortError::Io(e.to_string()))
    }
}

impl PresetRepository for JsonPresetRepository {
    fn list(&self) -> Result<Vec<Preset>, PortError> {
        Ok(self.read()?.presets.into_iter().map(Preset::from).collect())
    }

    /// Mesmo nome = substitui.
    fn save(&self, preset: &Preset) -> Result<(), PortError> {
        let mut dto = self.read()?;
        dto.presets.retain(|p| p.name != preset.name);
        dto.presets.push(PresetDto::from(preset));
        self.write(dto)
    }

    fn delete(&self, name: &str) -> Result<(), PortError> {
        let mut dto = self.read()?;
        let before = dto.presets.len();
        dto.presets.retain(|p| p.name != name);
        if dto.presets.len() == before {
            return Err(PortError::NotFound(name.to_owned()));
        }
        self.write(dto)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::Crosshair;

    #[test]
    fn save_replace_delete() {
        let dir = std::env::temp_dir().join(format!("mirax-presets-{}", std::process::id()));
        let repo = JsonPresetRepository::new(dir.join("presets.json"));
        repo.save(&Preset::user("a", Crosshair::default())).unwrap();
        let c = Crosshair {
            gap: 7.0,
            ..Crosshair::default()
        };
        repo.save(&Preset::user("a", c.clone())).unwrap();
        let list = repo.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].crosshair, c);
        repo.delete("a").unwrap();
        assert!(repo.list().unwrap().is_empty());
        assert!(repo.delete("a").is_err());
    }

    #[test]
    fn lists_with_and_without_utf8_bom() {
        for (name, bom) in [("sem", ""), ("com", "\u{feff}")] {
            let dir = std::env::temp_dir()
                .join(format!("mirax-presets-bom-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("presets.json");
            std::fs::write(&path, format!("{bom}{{\"version\":1,\"presets\":[]}}")).unwrap();
            assert!(
                JsonPresetRepository::new(path).list().unwrap().is_empty(),
                "{name}"
            );
        }
    }
}
