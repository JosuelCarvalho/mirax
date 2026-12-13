//! Implementações em memória das portas, só para testes.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use mirax_domain::{ActiveWindow, AppState, Preset, ReleaseInfo, Version};

use crate::ports::{
    ActiveWindowSource, ActiveWindowSupport, Clock, PortError, PresetRepository, StateRepository,
    UpdatePrefs, UpdatePrefsRepository,
};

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

/// Preferências de atualização em memória.
pub struct InMemoryUpdatePrefs(Mutex<UpdatePrefs>);

impl InMemoryUpdatePrefs {
    pub fn new(prefs: UpdatePrefs) -> Self {
        Self(Mutex::new(prefs))
    }
    pub fn get(&self) -> UpdatePrefs {
        self.0.lock().unwrap().clone()
    }
}

impl UpdatePrefsRepository for InMemoryUpdatePrefs {
    fn load(&self) -> Result<UpdatePrefs, PortError> {
        Ok(self.get())
    }
    fn save(&self, prefs: &UpdatePrefs) -> Result<(), PortError> {
        *self.0.lock().unwrap() = prefs.clone();
        Ok(())
    }
}

/// Relógio ajustável.
pub struct FakeClock(AtomicU64);

impl FakeClock {
    pub fn new(now: u64) -> Self {
        Self(AtomicU64::new(now))
    }
    pub fn set(&self, now: u64) {
        self.0.store(now, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Release de exemplo com a versão dada.
pub fn release(version: &str) -> ReleaseInfo {
    ReleaseInfo {
        version: Version::parse(version).unwrap(),
        notes: format!("Notas da {version}"),
        page_url: format!("https://example.invalid/releases/v{version}"),
        assets: Vec::new(),
    }
}

/// Janela em foco controlável pelo teste.
pub struct FakeActiveWindow {
    window: Mutex<Option<ActiveWindow>>,
    support: ActiveWindowSupport,
}

impl FakeActiveWindow {
    pub fn new(id: Option<&str>) -> Self {
        Self {
            window: Mutex::new(id.map(|id| ActiveWindow::new(id, ""))),
            support: ActiveWindowSupport::Available,
        }
    }
    pub fn focus(&self, id: Option<&str>) {
        *self.window.lock().unwrap() = id.map(|id| ActiveWindow::new(id, ""));
    }
}

impl ActiveWindowSource for FakeActiveWindow {
    fn support(&self) -> ActiveWindowSupport {
        self.support.clone()
    }
    fn active(&self) -> Option<ActiveWindow> {
        self.window.lock().unwrap().clone()
    }
}
