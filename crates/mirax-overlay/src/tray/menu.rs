//! Modelo do menu da bandeja (módulo puro, sem D-Bus nem Win32): descreve
//! *o que* aparece e *qual ação* cada item dispara. A tradução fica em cada
//! backend (`tray/sni.rs` no Linux, `win32/tray.rs` no Windows), que também
//! escapa os caracteres de atalho do seu formato (`_` no DBusMenu, `&` no
//! Win32) — os rótulos aqui são o texto literal.

use mirax_domain::{Crosshair, Preset, Version};

/// Ação disparada por um item do menu (ou por cliques no ícone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    OpenEditor,
    SetVisible(bool),
    /// Índice na lista de presets usada para montar o menu.
    ApplyPreset(usize),
    /// Instalar a versão nova anunciada no menu.
    InstallUpdate,
    Quit,
}

/// Situação da atualização, como aparece no menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateItem {
    /// Há uma versão nova: item clicável.
    Available(Version),
    /// Baixando/instalando: item desabilitado com o progresso.
    Busy(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item {
        label: String,
        action: Action,
    },
    /// Texto informativo, não clicável.
    Disabled {
        label: String,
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
///    Logo abaixo, "⬆ Atualizar para vX.Y.Z" se houver versão nova (ou o progresso).
/// 2. ─────
/// 3. "Abrir editor"
/// 4. "Presets ▸" (embutidos, separador, do usuário; marca o que coincide
///    com a mira atual)
/// 5. ─────
/// 6. "Sair"
pub fn build(
    visible: bool,
    presets: &[Preset],
    current: &Crosshair,
    update: Option<&UpdateItem>,
) -> Vec<Entry> {
    let mut entries = vec![Entry::Item {
        label: visibility_label(visible).into(),
        action: Action::SetVisible(!visible),
    }];
    match update {
        Some(UpdateItem::Available(v)) => entries.push(Entry::Item {
            label: update_label(*v),
            action: Action::InstallUpdate,
        }),
        Some(UpdateItem::Busy(text)) => entries.push(Entry::Disabled {
            label: text.clone(),
        }),
        None => {}
    }
    entries.extend([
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
    ]);
    entries
}

/// Rótulo do item de atualização.
pub fn update_label(v: Version) -> String {
    format!("⬆ Atualizar para v{v}")
}

fn preset_entries(presets: &[Preset], current: &Crosshair) -> Vec<Entry> {
    let mut entries = Vec::with_capacity(presets.len() + 1);
    for (i, preset) in presets.iter().enumerate() {
        // Separa embutidos dos presets do usuário.
        if i > 0 && presets[i - 1].builtin && !preset.builtin {
            entries.push(Entry::Separator);
        }
        entries.push(Entry::Check {
            label: preset.name.clone(),
            checked: &preset.crosshair == current,
            action: Action::ApplyPreset(i),
        });
    }
    entries
}

/// No DBusMenu `_` marca a tecla de atalho; `__` é um sublinhado literal.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn escape_dbus_mnemonic(label: &str) -> String {
    label.replace('_', "__")
}

/// Nos menus Win32 `&` marca a tecla de atalho; `&&` é um "&" literal.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn escape_win32_mnemonic(label: &str) -> String {
    label.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::builtin_presets;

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
            Entry::Disabled { label } => label,
            Entry::Submenu { label, .. } => label,
            Entry::Separator => "---",
        }
    }

    #[test]
    fn order_starts_with_visibility_toggle() {
        let menu = build(true, &presets(), &Crosshair::default(), None);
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
            build(true, &p, &c, None)[0],
            Entry::Item {
                label: "Esconder mira".into(),
                action: Action::SetVisible(false),
            }
        );
        assert_eq!(
            build(false, &p, &c, None)[0],
            Entry::Item {
                label: "Mostrar mira".into(),
                action: Action::SetVisible(true),
            }
        );
    }

    #[test]
    fn open_editor_and_quit_actions() {
        let menu = build(true, &presets(), &Crosshair::default(), None);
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
        let menu = build(true, &p, &current, None);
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
            vec![("minha_mira".to_string(), Action::ApplyPreset(p.len() - 1))]
        );
    }

    #[test]
    fn no_separator_without_user_presets() {
        let p = builtin_presets();
        let menu = build(true, &p, &Crosshair::default(), None);
        let Entry::Submenu { entries, .. } = &menu[3] else {
            panic!("esperava submenu de presets");
        };
        assert_eq!(entries.len(), p.len());
        assert!(!entries.contains(&Entry::Separator));
    }

    #[test]
    fn update_item_comes_right_after_the_first() {
        let p = presets();
        let c = Crosshair::default();
        let menu = build(
            true,
            &p,
            &c,
            Some(&UpdateItem::Available(Version::new(0, 2, 0))),
        );
        assert_eq!(
            menu[1],
            Entry::Item {
                label: "⬆ Atualizar para v0.2.0".into(),
                action: Action::InstallUpdate,
            }
        );
        assert_eq!(menu.len(), 7);

        let busy = build(true, &p, &c, Some(&UpdateItem::Busy("Baixando…".into())));
        assert_eq!(
            busy[1],
            Entry::Disabled {
                label: "Baixando…".into()
            }
        );
        // Sem novidade: o menu de sempre.
        assert_eq!(build(true, &p, &c, None).len(), 6);
    }

    #[test]
    fn escapes_mnemonics_per_backend() {
        assert_eq!(escape_dbus_mnemonic("a_b"), "a__b");
        assert_eq!(escape_dbus_mnemonic("Ponto"), "Ponto");
        assert_eq!(escape_win32_mnemonic("Ponto & cruz"), "Ponto && cruz");
        assert_eq!(escape_win32_mnemonic("a_b"), "a_b");
    }
}
