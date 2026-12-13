//! Parte pura dos atalhos globais do Windows: tradução de [`Shortcut`] para
//! o que o `RegisterHotKey` espera e os ids das mensagens `WM_HOTKEY`. O
//! registro de verdade fica em `win32/hotkeys.rs`.
//!
//! Além dos atalhos configuráveis (mostrar/esconder, presets), o overlay
//! mantém um atalho fixo para abrir o editor: `Win+Shift+F9` (ou
//! `Ctrl+Alt+Shift+F9` se outro programa já usar o primeiro).

#![cfg_attr(not(windows), allow(dead_code))]

use mirax_domain::{Key, Shortcut, ShortcutAction};

/// Id (`WM_HOTKEY`) do atalho fixo "abrir o editor".
pub const OPEN_EDITOR_ID: i32 = 100;

/// Combinações do atalho "abrir o editor", em ordem de preferência.
pub fn open_editor_candidates() -> [Shortcut; 2] {
    let f9 = Shortcut::new(Key::Function(9));
    [
        Shortcut {
            logo: true,
            shift: true,
            ..f9
        },
        Shortcut {
            ctrl: true,
            alt: true,
            shift: true,
            ..f9
        },
    ]
}

/// Id do `RegisterHotKey` de uma ação (1, 2, 3).
pub fn action_id(action: ShortcutAction) -> i32 {
    ShortcutAction::ALL
        .iter()
        .position(|&a| a == action)
        .expect("ação está em ALL") as i32
        + 1
}

pub fn action_from_id(id: i32) -> Option<ShortcutAction> {
    ShortcutAction::ALL
        .into_iter()
        .find(|&a| action_id(a) == id)
}

// Valores de MOD_* do Win32 (iguais em toda versão do Windows).
const MOD_ALT: u32 = 0x1;
const MOD_CONTROL: u32 = 0x2;
const MOD_SHIFT: u32 = 0x4;
const MOD_WIN: u32 = 0x8;
const MOD_NOREPEAT: u32 = 0x4000;

/// Modificadores para o `RegisterHotKey` (sempre sem repetição ao segurar).
pub fn modifiers(s: &Shortcut) -> u32 {
    let mut m = MOD_NOREPEAT;
    for (on, bit) in [
        (s.ctrl, MOD_CONTROL),
        (s.alt, MOD_ALT),
        (s.shift, MOD_SHIFT),
        (s.logo, MOD_WIN),
    ] {
        if on {
            m |= bit;
        }
    }
    m
}

/// Código de tecla virtual (`VK_*`) da tecla principal.
pub fn virtual_key(key: Key) -> u32 {
    match key {
        // VK_F1 = 0x70 … VK_F24 = 0x87.
        Key::Function(n) => 0x6F + n as u32,
        // 'A'..'Z' e '0'..'9' têm o próprio código ASCII.
        Key::Letter(c) => c as u32,
        Key::Digit(d) => b'0' as u32 + d as u32,
        Key::Space => 0x20,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(s: &str) -> Shortcut {
        s.parse().unwrap()
    }

    #[test]
    fn translates_modifiers() {
        assert_eq!(modifiers(&sc("Ctrl+Alt+F9")), 0x4000 | 0x2 | 0x1);
        assert_eq!(modifiers(&sc("Super+Shift+F10")), 0x4000 | 0x8 | 0x4);
    }

    #[test]
    fn translates_keys() {
        assert_eq!(virtual_key(Key::Function(1)), 0x70);
        assert_eq!(virtual_key(Key::Function(9)), 0x78);
        assert_eq!(virtual_key(Key::Function(24)), 0x87);
        assert_eq!(virtual_key(Key::Letter('K')), 0x4B);
        assert_eq!(virtual_key(Key::Digit(0)), 0x30);
        assert_eq!(virtual_key(Key::Space), 0x20);
    }

    #[test]
    fn ids_round_trip_and_do_not_clash_with_open_editor() {
        for a in ShortcutAction::ALL {
            assert_eq!(action_from_id(action_id(a)), Some(a));
            assert_ne!(action_id(a), OPEN_EDITOR_ID);
        }
        assert_eq!(action_from_id(OPEN_EDITOR_ID), None);
        assert_eq!(action_from_id(0), None);
    }

    #[test]
    fn open_editor_has_a_fallback() {
        let [a, b] = open_editor_candidates();
        assert_eq!(a.to_string(), "Shift+Super+F9");
        assert_eq!(b.to_string(), "Ctrl+Alt+Shift+F9");
    }
}
