//! Atalhos globais de teclado do overlay (usados no Windows; no Linux o
//! atalho é configurado no próprio ambiente, ex.: COSMIC → `mirax toggle`).
//!
//! Módulo puro: descreve as combinações e a ordem de tentativa. O registro
//! de verdade (`RegisterHotKey`) fica no backend Win32, que só informa se
//! cada tentativa deu certo.
//!
//! | Ação              | Preferido      | Reserva (se outro programa já usa) |
//! |-------------------|----------------|------------------------------------|
//! | Mostrar/esconder  | `Win+F9`       | `Ctrl+Alt+F9`                      |
//! | Abrir o editor    | `Win+Shift+F9` | `Ctrl+Alt+Shift+F9`                |

#![cfg_attr(not(windows), allow(dead_code))]

/// O que o atalho faz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleCrosshair,
    OpenEditor,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 2] = [Self::ToggleCrosshair, Self::OpenEditor];

    /// Combinações na ordem de preferência.
    pub fn candidates(self) -> [Combo; 2] {
        match self {
            Self::ToggleCrosshair => [Combo::F9.win(), Combo::F9.ctrl().alt()],
            Self::OpenEditor => [Combo::F9.win().shift(), Combo::F9.ctrl().alt().shift()],
        }
    }

    /// Identificador estável (usado como id do `RegisterHotKey`).
    pub fn id(self) -> i32 {
        match self {
            Self::ToggleCrosshair => 1,
            Self::OpenEditor => 2,
        }
    }

    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::ToggleCrosshair => "mostrar/esconder a mira",
            Self::OpenEditor => "abrir o editor",
        }
    }
}

/// Tecla + modificadores. Só F9 por enquanto (pouco usada por jogos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Combo {
    /// F9 sem modificadores.
    pub const F9: Combo = Combo {
        win: false,
        ctrl: false,
        alt: false,
        shift: false,
    };

    const fn win(self) -> Self {
        Self { win: true, ..self }
    }
    const fn ctrl(self) -> Self {
        Self { ctrl: true, ..self }
    }
    const fn alt(self) -> Self {
        Self { alt: true, ..self }
    }
    const fn shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }

    /// Texto para o usuário, ex.: `Ctrl+Alt+Shift+F9`.
    pub fn label(self) -> String {
        let mut parts = Vec::new();
        if self.win {
            parts.push("Win");
        }
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        parts.push("F9");
        parts.join("+")
    }
}

/// Resultado do registro de um atalho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// A combinação preferida.
    Preferred(Combo),
    /// A preferida estava ocupada; ficou a reserva.
    Fallback(Combo),
    /// Nenhuma combinação disponível.
    Unavailable,
}

/// Tenta as combinações de `action` em ordem e para na primeira que
/// `try_register` aceitar.
pub fn register(action: HotkeyAction, mut try_register: impl FnMut(Combo) -> bool) -> Registration {
    let [preferred, fallback] = action.candidates();
    if try_register(preferred) {
        Registration::Preferred(preferred)
    } else if try_register(fallback) {
        Registration::Fallback(fallback)
    } else {
        Registration::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        let [t, tf] = HotkeyAction::ToggleCrosshair.candidates();
        assert_eq!(t.label(), "Win+F9");
        assert_eq!(tf.label(), "Ctrl+Alt+F9");
        let [e, ef] = HotkeyAction::OpenEditor.candidates();
        assert_eq!(e.label(), "Win+Shift+F9");
        assert_eq!(ef.label(), "Ctrl+Alt+Shift+F9");
    }

    #[test]
    fn preferred_combo_wins_when_free() {
        let mut tried = Vec::new();
        let r = register(HotkeyAction::ToggleCrosshair, |c| {
            tried.push(c.label());
            true
        });
        assert_eq!(r, Registration::Preferred(Combo::F9.win()));
        assert_eq!(tried, ["Win+F9"]);
    }

    #[test]
    fn falls_back_when_preferred_is_taken() {
        let mut tried = Vec::new();
        let r = register(HotkeyAction::OpenEditor, |c| {
            tried.push(c.label());
            !c.win
        });
        assert_eq!(r, Registration::Fallback(Combo::F9.ctrl().alt().shift()));
        assert_eq!(tried, ["Win+Shift+F9", "Ctrl+Alt+Shift+F9"]);
    }

    #[test]
    fn unavailable_when_everything_is_taken() {
        assert_eq!(
            register(HotkeyAction::ToggleCrosshair, |_| false),
            Registration::Unavailable
        );
    }

    #[test]
    fn ids_round_trip() {
        for a in HotkeyAction::ALL {
            assert_eq!(HotkeyAction::from_id(a.id()), Some(a));
        }
        assert_eq!(HotkeyAction::from_id(99), None);
    }
}
