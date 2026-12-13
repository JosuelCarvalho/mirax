//! Controle das janelas conhecidas e de qual está em foco, sem nada de
//! Wayland (testável). Cada backend alimenta com os eventos do compositor.

use std::collections::HashMap;
use std::hash::Hash;

use mirax_domain::ActiveWindow;

#[derive(Debug, Default)]
struct Entry {
    app_id: String,
    title: String,
    /// Ordem em que ganhou o foco (maior = mais recente); `None` = sem foco.
    focused_at: Option<u64>,
}

#[derive(Debug)]
pub struct Tracker<K> {
    windows: HashMap<K, Entry>,
    counter: u64,
}

impl<K> Default for Tracker<K> {
    fn default() -> Self {
        Self {
            windows: HashMap::new(),
            counter: 0,
        }
    }
}

impl<K: Eq + Hash> Tracker<K> {
    pub fn set_app_id(&mut self, key: K, app_id: String) {
        self.windows.entry(key).or_default().app_id = app_id;
    }

    pub fn set_title(&mut self, key: K, title: String) {
        self.windows.entry(key).or_default().title = title;
    }

    pub fn set_focused(&mut self, key: K, focused: bool) {
        self.counter += 1;
        let order = self.counter;
        let entry = self.windows.entry(key).or_default();
        match (focused, entry.focused_at) {
            (true, None) => entry.focused_at = Some(order),
            (false, _) => entry.focused_at = None,
            (true, Some(_)) => {}
        }
    }

    pub fn remove(&mut self, key: &K) {
        self.windows.remove(key);
    }

    /// Janela em foco: se o compositor marca mais de uma durante uma troca,
    /// vale a que ganhou o foco por último. Sem `app_id` usa o título.
    pub fn active(&self) -> Option<ActiveWindow> {
        let entry = self
            .windows
            .values()
            .filter(|e| e.focused_at.is_some())
            .max_by_key(|e| e.focused_at)?;
        let id = if entry.app_id.is_empty() {
            &entry.title
        } else {
            &entry.app_id
        };
        (!id.is_empty()).then(|| ActiveWindow::new(id.clone(), entry.title.clone()))
    }
}

/// O estado do compositor chega como um array de `u32` (nativo) com os
/// valores do enum `state`; `activated` vale 2 nos protocolos wlr e COSMIC.
pub fn has_activated(state: &[u8]) -> bool {
    const ACTIVATED: u32 = 2;
    (0..state.len() / 4).any(|i| {
        let word = [
            state[4 * i],
            state[4 * i + 1],
            state[4 * i + 2],
            state[4 * i + 3],
        ];
        u32::from_ne_bytes(word) == ACTIVATED
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_window_focused_means_none() {
        let mut t = Tracker::default();
        t.set_app_id(1, "firefox".into());
        assert_eq!(t.active(), None);
    }

    #[test]
    fn focus_follows_the_latest_activation() {
        let mut t = Tracker::default();
        t.set_app_id(1, "firefox".into());
        t.set_app_id(2, "steam_app_730".into());
        t.set_focused(1, true);
        assert_eq!(t.active().unwrap().id, "firefox");
        // O novo ganha o foco antes de o antigo perdê-lo (ordem de eventos).
        t.set_focused(2, true);
        assert_eq!(t.active().unwrap().id, "steam_app_730");
        t.set_focused(1, false);
        assert_eq!(t.active().unwrap().id, "steam_app_730");
        t.set_focused(2, false);
        assert_eq!(t.active(), None);
    }

    #[test]
    fn repeated_state_event_does_not_steal_focus() {
        let mut t = Tracker::default();
        t.set_app_id(1, "a".into());
        t.set_app_id(2, "b".into());
        t.set_focused(1, true);
        t.set_focused(2, true);
        t.set_focused(1, true);
        assert_eq!(t.active().unwrap().id, "b");
    }

    #[test]
    fn closed_window_is_forgotten_and_empty_app_id_uses_title() {
        let mut t = Tracker::default();
        t.set_title(1, "Meu jogo".into());
        t.set_focused(1, true);
        assert_eq!(t.active().unwrap().id, "Meu jogo");
        t.remove(&1);
        assert_eq!(t.active(), None);
    }

    #[test]
    fn parses_state_array() {
        let bytes = |v: &[u32]| v.iter().flat_map(|n| n.to_ne_bytes()).collect::<Vec<u8>>();
        assert!(has_activated(&bytes(&[0, 2, 3])));
        assert!(!has_activated(&bytes(&[0, 3])));
        assert!(!has_activated(&[]));
        assert!(!has_activated(&[2, 0, 0]));
    }
}
