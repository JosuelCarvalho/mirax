//! Backend Win32 das portas de atalhos globais: `RegisterHotKey` na janela
//! auxiliar. O `wndproc` recebe `WM_HOTKEY` e o laço entrega o id a
//! [`Win32Hotkeys::trigger`]; as ações são executadas pelo caso de uso
//! `RunShortcuts` no tique seguinte.

use std::sync::{Mutex, MutexGuard};

use mirax_application::{GlobalHotkeys, HotkeyReport};
use mirax_domain::{Shortcut, ShortcutAction, Shortcuts};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};

use crate::hotkeys::{
    action_from_id, action_id, modifiers, open_editor_candidates, virtual_key, OPEN_EDITOR_ID,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Win32Hotkeys {
    /// HWND como inteiro para o tipo ser `Send + Sync`.
    hwnd: isize,
    registered: Mutex<Vec<i32>>,
    rejected: Mutex<Vec<ShortcutAction>>,
    triggered: Mutex<Vec<ShortcutAction>>,
}

impl Win32Hotkeys {
    /// Registra o atalho fixo de abrir o editor; os configuráveis vêm em `apply`.
    pub fn new(hwnd: HWND) -> Self {
        let this = Self {
            hwnd: hwnd as isize,
            registered: Mutex::new(Vec::new()),
            rejected: Mutex::new(Vec::new()),
            triggered: Mutex::new(Vec::new()),
        };
        let [preferred, fallback] = open_editor_candidates();
        if this.register(OPEN_EDITOR_ID, &preferred) {
            eprintln!("mirax-overlay: atalho {preferred} = abrir o editor");
        } else if this.register(OPEN_EDITOR_ID, &fallback) {
            eprintln!(
                "mirax-overlay: {preferred} já está em uso por outro programa; \
                 usando {fallback} para abrir o editor"
            );
        } else {
            eprintln!("mirax-overlay: aviso: nenhum atalho disponível para abrir o editor");
        }
        this
    }

    fn register(&self, id: i32, shortcut: &Shortcut) -> bool {
        // SAFETY: janela auxiliar válida durante toda a vida do overlay; ids únicos.
        let ok = unsafe {
            RegisterHotKey(
                self.hwnd as HWND,
                id,
                modifiers(shortcut),
                virtual_key(shortcut.key),
            ) != 0
        };
        if ok {
            lock(&self.registered).push(id);
        }
        ok
    }

    /// Chamado pelo laço de mensagens num `WM_HOTKEY`. Devolve `true` se
    /// era o atalho de abrir o editor (tratado pelo chamador); os demais
    /// ficam na fila para o `RunShortcuts`.
    pub fn trigger(&self, id: i32) -> bool {
        if id == OPEN_EDITOR_ID {
            return true;
        }
        if let Some(action) = action_from_id(id) {
            lock(&self.triggered).push(action);
        }
        false
    }
}

impl GlobalHotkeys for Win32Hotkeys {
    fn report(&self) -> HotkeyReport {
        HotkeyReport {
            rejected: lock(&self.rejected).clone(),
            ..HotkeyReport::active()
        }
    }

    fn apply(&self, shortcuts: &Shortcuts) {
        let old = std::mem::take(&mut *lock(&self.registered));
        for id in old.into_iter().filter(|&id| id != OPEN_EDITOR_ID) {
            // SAFETY: atalho registrado nesta janela.
            unsafe { UnregisterHotKey(self.hwnd as HWND, id) };
        }
        // O atalho do editor continua registrado: reanota-o.
        lock(&self.registered).push(OPEN_EDITOR_ID);
        let mut rejected = Vec::new();
        for (action, shortcut) in shortcuts.bindings() {
            if self.register(action_id(action), &shortcut) {
                eprintln!("mirax-overlay: atalho {shortcut} = {}", action.label());
            } else {
                eprintln!(
                    "mirax-overlay: aviso: {shortcut} ({}) já está em uso por outro programa",
                    action.label()
                );
                rejected.push(action);
            }
        }
        *lock(&self.rejected) = rejected;
    }

    fn drain_triggered(&self) -> Vec<ShortcutAction> {
        std::mem::take(&mut *lock(&self.triggered))
    }
}

impl Drop for Win32Hotkeys {
    fn drop(&mut self) {
        for &id in lock(&self.registered).iter() {
            // SAFETY: atalhos registrados nesta janela.
            unsafe { UnregisterHotKey(self.hwnd as HWND, id) };
        }
    }
}
