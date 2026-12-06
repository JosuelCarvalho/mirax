//! Modelo do menu da bandeja (módulo puro, sem D-Bus): descreve *o que*
//! aparece e *qual ação* cada item dispara. A tradução para o `ksni` fica
//! em `tray/mod.rs`.

use reticula_domain::{Crosshair, Preset};

/// Ação disparada por um item do menu (ou por cliques no ícone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    OpenEditor,
    SetVisible(bool),
    /// Índice na lista de presets usada para montar o menu.
    ApplyPreset(usize),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item {
        label: String,
        action: Action,
    },
    Check {
        label: String,
        checked: bool,
        action: Action,
    },
    Submenu {
        label: String,
        entries: Vec<Entry>,
    },
    Separator,
}

/// Rótulo do primeiro item, conforme a mira está visível ou não.
pub fn visibility_label(visible: bool) -> &'static str {
    if visible {
        "Esconder mira"
    } else {
        "Mostrar mira"
    }
}

/// Monta o menu:
///
/// 1. "Esconder mira" / "Mostrar mira" (alterna a visibilidade)
/// 2. ─────
/// 3. "Abrir editor"
/// 4. "Presets ▸" (embutidos, separador, do usuário; marca o que coincide
///    com a mira atual)
/// 5. ─────
/// 6. "Sair"
pub fn build(visible: bool, presets: &[Preset], current: &Crosshair) -> Vec<Entry> {
    vec![
        Entry::Item {
            label: visibility_label(visible).into(),
            action: Action::SetVisible(!visible),
        },
        Entry::Separator,
        Entry::Item {
            label: "Abrir editor".into(),
            action: Action::OpenEditor,
        },
        Entry::Submenu {
            label: "Presets".into(),
            entries: preset_entries(presets, current),
        },
        Entry::Separator,
        Entry::Item {
            label: "Sair".into(),
            action: Action::Quit,
        },
    ]
}

fn preset_entries(presets: &[Preset], current: &Crosshair) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(presets.len() + 1);
    for (i, preset) in presets.iter().enumerate() {
        // Separa embutidos dos presets do usuário.
        if i > 0 && presets[i - 1].builtin && !preset.builtin {
            entries.push(Entry::Separator);
        }
        entries.push(Entry::Check {
            label: escape_mnemonic(&preset.name),
            checked: &preset.crosshair == current,
            action: Action::ApplyPreset(i),
        });
    }
    entries
}

/// No DBusMenu `_` marca a tecla de atalho; `__` é um sublinhado literal.
pub fn escape_mnemonic(label: &str) -> String {
    label.replace('_', "__")
}

#[cfg(test)]
mod tests {
    use super::*;
    use reticula_domain::builtin_presets;

    fn presets() -> Vec<Preset> {
        let mut all = builtin_presets();
        all.push(Preset::user(
            "minha_mira",
            Crosshair {
                thickness: 4.0,
                ..Crosshair::default()
            },
        ));
        all
    }

    fn label(e: &Entry) -> &str {
        match e {
            Entry::Item { label, .. } | Entry::Check { label, .. } => label,
            Entry::Submenu { label, .. } => label,
            Entry::Separator => "---",
        }
    }

    #[test]
    fn order_starts_with_visibility_toggle() {
        let menu = build(true, &presets(), &Crosshair::default());
        let labels: Vec<_> = menu.iter().map(label).collect();
        assert_eq!(
            labels,
            [
                "Esconder mira",
                "---",
                "Abrir editor",
                "Presets",
                "---",
                "Sair"
            ]
        );
    }

    #[test]
    fn visibility_item_label_and_action_follow_state() {
        let p = presets();
        let c = Crosshair::default();
        assert_eq!(
            build(true, &p, &c)[0],
            Entry::Item {
                label: "Esconder mira".into(),
                action: Action::SetVisible(false),
            }
        );
        assert_eq!(
            build(false, &p, &c)[0],
            Entry::Item {
                label: "Mostrar mira".into(),
                action: Action::SetVisible(true),
            }
        );
    }

    #[test]
    fn open_editor_and_quit_actions() {
        let menu = build(true, &presets(), &Crosshair::default());
        assert!(matches!(
            &menu[2],
            Entry::Item {
                action: Action::OpenEditor,
                ..
            }
        ));
        assert!(matches!(
            &menu[5],
            Entry::Item {
                action: Action::Quit,
                ..
            }
        ));
    }

    #[test]
    fn presets_submenu_lists_all_and_checks_current() {
        let p = presets();
        let current = p.last().unwrap().crosshair.clone();
        let menu = build(true, &p, &current);
        let Entry::Submenu { entries, .. } = &menu[3] else {
            panic!("esperava submenu de presets");
        };
        // Todos os presets + um separador entre embutidos e do usuário.
        assert_eq!(entries.len(), p.len() + 1);
        assert_eq!(entries[entries.len() - 2], Entry::Separator);

        let checked: Vec<_> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Check {
                    label,
                    checked: true,
                    action,
                } => Some((label.clone(), action.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            checked,
            vec![("minha__mira".to_string(), Action::ApplyPreset(p.len() - 1))]
        );
    }

    #[test]
    fn no_separator_without_user_presets() {
        let p = builtin_presets();
        let menu = build(true, &p, &Crosshair::default());
        let Entry::Submenu { entries, .. } = &menu[3] else {
            panic!("esperava submenu de presets");
        };
        assert_eq!(entries.len(), p.len());
        assert!(!entries.contains(&Entry::Separator));
    }

    #[test]
    fn escapes_underscores() {
        assert_eq!(escape_mnemonic("a_b"), "a__b");
        assert_eq!(escape_mnemonic("Ponto"), "Ponto");
    }
}
