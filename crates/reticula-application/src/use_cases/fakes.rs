//! Implementações em memória das portas, só para testes.

use std::sync::Mutex;

use reticula_domain::{AppState, Preset};

use crate::ports::{PortError, PresetRepository, StateRepository};

#[derive(Default)]
pub struct InMemoryState(pub Mutex<AppState>);

impl StateRepository for InMemoryState {
    fn load(&self) -> Result<AppState, PortError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, state: &AppState) -> Result<(), PortError> {
        *self.0.lock().unwrap() = state.clone();
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemoryPresets(pub Mutex<Vec<Preset>>);

impl PresetRepository for InMemoryPresets {
    fn list(&self) -> Result<Vec<Preset>, PortError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, preset: &Preset) -> Result<(), PortError> {
        let mut v = self.0.lock().unwrap();
        v.retain(|p| p.name != preset.name);
        v.push(preset.clone());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), PortError> {
        let mut v = self.0.lock().unwrap();
        let before = v.len();
        v.retain(|p| p.name != name);
        if v.len() == before {
            return Err(PortError::NotFound(name.to_owned()));
        }
        Ok(())
    }
}
