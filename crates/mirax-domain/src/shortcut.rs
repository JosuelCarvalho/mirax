//! Atalhos globais de teclado: ações, combinações e a configuração do
//! usuário. Texto canônico (`Ctrl+Alt+F9`) serve para exibir e persistir.

use std::fmt;
use std::str::FromStr;

/// O que um atalho global faz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    ToggleVisibility,
    NextPreset,
    PreviousPreset,
}

impl ShortcutAction {
    pub const ALL: [ShortcutAction; 3] = [
        Self::ToggleVisibility,
        Self::NextPreset,
        Self::PreviousPreset,
    ];

    /// Identificador estável (id do atalho no portal, por exemplo).
    pub fn id(self) -> &'static str {
        match self {
            Self::ToggleVisibility => "toggle",
            Self::NextPreset => "next-preset",
            Self::PreviousPreset => "prev-preset",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    /// Texto para a interface.
    pub fn label(self) -> &'static str {
        match self {
            Self::ToggleVisibility => "Mostrar ou esconder a mira",
            Self::NextPreset => "Próximo preset",
            Self::PreviousPreset => "Preset anterior",
        }
    }

    /// Comando de linha que faz o mesmo (para atrelar no compositor).
    pub fn cli_command(self) -> &'static str {
        match self {
            Self::ToggleVisibility => "mirax toggle",
            Self::NextPreset => "mirax next-preset",
            Self::PreviousPreset => "mirax prev-preset",
        }
    }
}

/// Tecla principal de um atalho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// F1 a F24.
    Function(u8),
    /// A a Z (sempre maiúscula).
    Letter(char),
    /// 0 a 9 (fileira superior).
    Digit(u8),
    Space,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Function(n) => write!(f, "F{n}"),
            Self::Letter(c) => write!(f, "{c}"),
            Self::Digit(d) => write!(f, "{d}"),
            Self::Space => f.write_str("Space"),
        }
    }
}

impl FromStr for Key {
    type Err = ShortcutParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let t = s.trim();
        if t.eq_ignore_ascii_case("space") {
            return Ok(Self::Space);
        }
        let mut chars = t.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() => Ok(Self::Letter(c.to_ascii_uppercase())),
            (Some(c), None) if c.is_ascii_digit() => Ok(Self::Digit(c as u8 - b'0')),
            (Some('F' | 'f'), Some(_)) => match t[1..].parse::<u8>() {
                Ok(n) if (1..=24).contains(&n) => Ok(Self::Function(n)),
                _ => Err(ShortcutParseError::UnknownKey(t.to_owned())),
            },
            _ => Err(ShortcutParseError::UnknownKey(t.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutParseError {
    Empty,
    UnknownKey(String),
    MissingKey,
    MultipleKeys,
    NoModifier,
}

impl fmt::Display for ShortcutParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("atalho vazio"),
            Self::UnknownKey(k) => write!(
                f,
                "tecla desconhecida: '{k}' (use F1 a F24, A a Z, 0 a 9 ou Space)"
            ),
            Self::MissingKey => f.write_str("falta a tecla principal (ex.: Ctrl+Alt+F9)"),
            Self::MultipleKeys => f.write_str("use só uma tecla principal, além dos modificadores"),
            Self::NoModifier => {
                f.write_str("inclua ao menos um modificador (Ctrl, Alt, Shift ou Super)")
            }
        }
    }
}

impl std::error::Error for ShortcutParseError {}

/// Combinação de modificadores + tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Tecla Super / Windows.
    pub logo: bool,
    pub key: Key,
}

impl Shortcut {
    pub fn new(key: Key) -> Self {
        Self {
            ctrl: false,
            alt: false,
            shift: false,
            logo: false,
            key,
        }
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.logo, "Super"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

impl FromStr for Shortcut {
    type Err = ShortcutParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.trim().is_empty() {
            return Err(ShortcutParseError::Empty);
        }
        let (mut ctrl, mut alt, mut shift, mut logo) = (false, false, false, false);
        let mut key: Option<Key> = None;
        for part in s.split('+') {
            match part.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "super" | "win" | "windows" | "logo" | "meta" => logo = true,
                _ => {
                    let parsed: Key = part.parse()?;
                    if key.replace(parsed).is_some() {
                        return Err(ShortcutParseError::MultipleKeys);
                    }
                }
            }
        }
        let key = key.ok_or(ShortcutParseError::MissingKey)?;
        if !(ctrl || alt || shift || logo) {
            return Err(ShortcutParseError::NoModifier);
        }
        Ok(Self {
            ctrl,
            alt,
            shift,
            logo,
            key,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutError {
    /// A combinação já pertence a outra ação.
    Conflict(ShortcutAction),
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict(a) => write!(f, "essa combinação já é usada por \"{}\"", a.label()),
        }
    }
}

impl std::error::Error for ShortcutError {}

/// Atalho configurado para cada ação (`None` = sem atalho).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcuts {
    pub toggle: Option<Shortcut>,
    pub next_preset: Option<Shortcut>,
    pub previous_preset: Option<Shortcut>,
}

impl Default for Shortcuts {
    /// Padrões: Super+F9 (como era no Windows), Super+F10 e Super+Shift+F10.
    fn default() -> Self {
        let f = |n, shift| Shortcut {
            logo: true,
            shift,
            ..Shortcut::new(Key::Function(n))
        };
        Self {
            toggle: Some(f(9, false)),
            next_preset: Some(f(10, false)),
            previous_preset: Some(f(10, true)),
        }
    }
}

impl Shortcuts {
    pub fn get(&self, action: ShortcutAction) -> Option<Shortcut> {
        match action {
            ShortcutAction::ToggleVisibility => self.toggle,
            ShortcutAction::NextPreset => self.next_preset,
            ShortcutAction::PreviousPreset => self.previous_preset,
        }
    }

    /// Define (ou remove) o atalho de uma ação; recusa combinação já usada
    /// por outra ação.
    pub fn set(
        &mut self,
        action: ShortcutAction,
        shortcut: Option<Shortcut>,
    ) -> Result<(), ShortcutError> {
        if let Some(s) = shortcut {
            if let Some(other) = ShortcutAction::ALL
                .into_iter()
                .find(|&a| a != action && self.get(a) == Some(s))
            {
                return Err(ShortcutError::Conflict(other));
            }
        }
        match action {
            ShortcutAction::ToggleVisibility => self.toggle = shortcut,
            ShortcutAction::NextPreset => self.next_preset = shortcut,
            ShortcutAction::PreviousPreset => self.previous_preset = shortcut,
        }
        Ok(())
    }

    /// Ações que têm atalho, na ordem de [`ShortcutAction::ALL`].
    pub fn bindings(&self) -> Vec<(ShortcutAction, Shortcut)> {
        ShortcutAction::ALL
            .into_iter()
            .filter_map(|a| self.get(a).map(|s| (a, s)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(s: &str) -> Shortcut {
        s.parse().unwrap()
    }

    #[test]
    fn parses_and_prints_canonical_form() {
        assert_eq!(sc("ctrl + alt + f9").to_string(), "Ctrl+Alt+F9");
        assert_eq!(sc("Win+Shift+a").to_string(), "Shift+Super+A");
        assert_eq!(sc("SUPER+space").to_string(), "Super+Space");
        assert_eq!(sc("Alt+7").key, Key::Digit(7));
    }

    #[test]
    fn display_round_trips() {
        for a in ShortcutAction::ALL {
            let s = Shortcuts::default().get(a).unwrap();
            assert_eq!(s.to_string().parse::<Shortcut>().unwrap(), s);
        }
    }

    #[test]
    fn rejects_invalid_input() {
        assert_eq!("".parse::<Shortcut>(), Err(ShortcutParseError::Empty));
        assert_eq!(
            "Ctrl".parse::<Shortcut>(),
            Err(ShortcutParseError::MissingKey)
        );
        assert_eq!(
            "F9".parse::<Shortcut>(),
            Err(ShortcutParseError::NoModifier)
        );
        assert_eq!(
            "Ctrl+A+B".parse::<Shortcut>(),
            Err(ShortcutParseError::MultipleKeys)
        );
        assert!(matches!(
            "Ctrl+F25".parse::<Shortcut>(),
            Err(ShortcutParseError::UnknownKey(_))
        ));
        assert!(matches!(
            "Ctrl+Enter".parse::<Shortcut>(),
            Err(ShortcutParseError::UnknownKey(_))
        ));
        assert!("Ctrl+F0".parse::<Shortcut>().is_err());
    }

    #[test]
    fn defaults_are_distinct() {
        let b = Shortcuts::default().bindings();
        assert_eq!(b.len(), 3);
        assert_ne!(b[1].1, b[2].1);
    }

    #[test]
    fn set_rejects_conflicts_but_allows_same_action() {
        let mut s = Shortcuts::default();
        let taken = s.get(ShortcutAction::NextPreset).unwrap();
        assert_eq!(
            s.set(ShortcutAction::ToggleVisibility, Some(taken)),
            Err(ShortcutError::Conflict(ShortcutAction::NextPreset))
        );
        assert_eq!(s.toggle, Shortcuts::default().toggle);
        s.set(ShortcutAction::NextPreset, Some(taken)).unwrap();
        s.set(ShortcutAction::ToggleVisibility, None).unwrap();
        assert!(s.toggle.is_none());
        assert_eq!(s.bindings().len(), 2);
    }

    #[test]
    fn action_ids_round_trip() {
        for a in ShortcutAction::ALL {
            assert_eq!(ShortcutAction::from_id(a.id()), Some(a));
        }
        assert_eq!(ShortcutAction::from_id("x"), None);
    }
}
