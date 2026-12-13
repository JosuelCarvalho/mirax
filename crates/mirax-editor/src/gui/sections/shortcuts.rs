//! Seção "Atalhos": atalhos globais de teclado (mostrar/esconder, trocar de
//! preset) e a situação do recurso neste sistema.
//!
//! Quem registra os atalhos no sistema é o overlay (processo sempre vivo);
//! aqui só se edita a configuração (gravada em `state.json` pelo fluxo
//! normal do editor) e se lê o relatório que o overlay publica.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::{HotkeyAvailability, HotkeyReport};
use mirax_domain::{Key, Shortcut, ShortcutAction, Shortcuts};

use crate::composition::Services;
use crate::gui::{
    icons::Icon,
    theme,
    toast::Toasts,
    widgets::{self, Head},
};

const REPORT_EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct ShortcutsSection {
    /// Texto em edição de cada campo (só vale enquanto o campo tem foco).
    buffers: HashMap<ShortcutAction, String>,
    /// Ação que está esperando uma combinação do teclado.
    capturing: Option<ShortcutAction>,
    report: Option<HotkeyReport>,
    last_report: Option<Instant>,
}

impl ShortcutsSection {
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        shortcuts: &mut Shortcuts,
        services: &Services,
        overlay_running: bool,
        toasts: &mut Toasts,
    ) {
        self.refresh_report(ui.ctx(), services);
        widgets::page_header(
            ui,
            "Atalhos",
            "Teclas globais para usar durante o jogo, sem abrir o editor.",
        );
        self.status_card(ui, overlay_running, toasts);
        self.capture(ui.ctx(), shortcuts, toasts);
        self.shortcut_card(ui, shortcuts, toasts);
    }

    fn refresh_report(&mut self, ctx: &egui::Context, services: &Services) {
        if self
            .last_report
            .map_or(true, |t| t.elapsed() >= REPORT_EVERY)
        {
            self.report = services.hotkey_report.load().ok().flatten();
            self.last_report = Some(Instant::now());
        }
        ctx.request_repaint_after(REPORT_EVERY);
    }

    fn status_card(&self, ui: &mut Ui, overlay_running: bool, toasts: &mut Toasts) {
        let p = theme::pal();
        let head = Head {
            title: "Situação",
            icon: Some(Icon::Keyboard),
            ..Default::default()
        };
        widgets::group_head(ui, head, |card| {
            card.row("Atalhos globais", |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    match (&self.report, overlay_running) {
                        (_, false) => widgets::status_pill(ui, "Overlay parado", p.label_3, false),
                        (None, true) => widgets::status_pill(ui, "Aguardando", p.label_3, false),
                        (Some(r), true) => match r.availability {
                            HotkeyAvailability::Active => {
                                widgets::status_pill(ui, "Ativos", p.success, true)
                            }
                            HotkeyAvailability::Unavailable { .. } => {
                                widgets::status_pill(ui, "Indisponíveis", p.warning, true)
                            }
                        },
                    };
                });
            });
            if !overlay_running {
                card.full(|ui| {
                    widgets::helper(
                        ui,
                        "Quem registra os atalhos é o overlay: inicie-o na seção Overlay.",
                    )
                });
            } else if let Some(HotkeyReport {
                availability: HotkeyAvailability::Unavailable { reason },
                ..
            }) = &self.report
            {
                card.notice(
                    Icon::Alert,
                    p.warning,
                    &format!("Neste sistema o recurso está desativado: {reason}."),
                );
                card.full(|ui| {
                    widgets::helper(
                        ui,
                        "Atrele estes comandos a teclas nas configurações do seu sistema \
                         (no COSMIC: Configurações › Teclado › Atalhos personalizados):",
                    );
                    for action in ShortcutAction::ALL {
                        command_row(ui, action, toasts);
                    }
                });
            }
        });
    }

    fn shortcut_card(&mut self, ui: &mut Ui, shortcuts: &mut Shortcuts, toasts: &mut Toasts) {
        let rejected = self
            .report
            .as_ref()
            .map(|r| r.rejected.clone())
            .unwrap_or_default();
        let head = Head {
            title: "Combinações",
            icon: Some(Icon::Keyboard),
            help: Some(
                "Escreva com +, ex.: Ctrl+Alt+F9 ou Super+F10. Teclas aceitas: F1 a F24, \
                 A a Z, 0 a 9 e Space, com ao menos um modificador (Ctrl, Alt, Shift ou \
                 Super). \"Capturar\" lê Ctrl, Alt e Shift; para Super, digite.",
            ),
            footnote: None,
        };
        widgets::group_head(ui, head, |card| {
            for action in ShortcutAction::ALL {
                let current = shortcuts.get(action).map(|s| s.to_string());
                card.full(|ui| {
                    // Linha 1: nome da ação e "Limpar".
                    widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(current.is_some(), widgets::button("Limpar"))
                            .clicked()
                        {
                            self.apply(shortcuts, action, None, toasts);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(RichText::new(action.label()).color(theme::pal().label));
                        });
                    });
                    // Linha 2: combinação atual (nunca cortada) e "Capturar".
                    widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                        let capturing = self.capturing == Some(action);
                        let label = if capturing {
                            "Pressione…"
                        } else {
                            "Capturar"
                        };
                        if ui.add(widgets::button(label)).clicked() {
                            self.capturing = (!capturing).then_some(action);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            match &current {
                                Some(text) => {
                                    widgets::keycap(ui, text);
                                }
                                None => widgets::helper(ui, "Sem atalho"),
                            };
                        });
                    });
                    // Linha 3: digitar (necessário para a tecla Super).
                    self.field(ui, shortcuts, action, toasts);
                });
                if rejected.contains(&action) {
                    card.notice(
                        Icon::Alert,
                        theme::pal().warning,
                        "O sistema recusou esta combinação (talvez outro programa já a use). \
                         Escolha outra.",
                    );
                }
            }
            card.full(|ui| {
                if ui.add(widgets::button("Restaurar padrões")).clicked() {
                    *shortcuts = Shortcuts::default();
                    self.buffers.clear();
                    toasts.ok("Atalhos restaurados.");
                }
            });
        });
    }

    /// Campo de texto de uma ação: confirma (Enter ou perda de foco) se o
    /// texto for válido; senão avisa e mantém o atalho anterior. Fica vazio
    /// quando sem foco: a combinação atual aparece na tecla acima.
    fn field(
        &mut self,
        ui: &mut Ui,
        shortcuts: &mut Shortcuts,
        action: ShortcutAction,
        toasts: &mut Toasts,
    ) {
        let current = shortcuts
            .get(action)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let buffer = self.buffers.entry(action).or_default();
        let response = widgets::text_field(
            ui,
            buffer,
            widgets::Field {
                hint: "Ou digite, ex.: Super+F10",
                mono: true,
                ..Default::default()
            },
        );
        if response.lost_focus() {
            let text = std::mem::take(buffer);
            let text = text.trim();
            if !text.is_empty() && text != current {
                match text.parse::<Shortcut>() {
                    Ok(s) => self.apply(shortcuts, action, Some(s), toasts),
                    Err(e) => toasts.error(format!("Atalho inválido: {e}.")),
                }
            }
            self.buffers.remove(&action);
        }
    }

    fn apply(
        &mut self,
        shortcuts: &mut Shortcuts,
        action: ShortcutAction,
        shortcut: Option<Shortcut>,
        toasts: &mut Toasts,
    ) {
        match shortcuts.set(action, shortcut) {
            Ok(()) => {
                self.buffers.remove(&action);
            }
            Err(e) => toasts.error(format!("Não foi possível definir o atalho: {e}.")),
        }
    }

    /// Modo "Capturar": a próxima combinação digitada vira o atalho.
    fn capture(&mut self, ctx: &egui::Context, shortcuts: &mut Shortcuts, toasts: &mut Toasts) {
        let Some(action) = self.capturing else {
            return;
        };
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else {
            return;
        };
        if key == egui::Key::Escape {
            self.capturing = None;
            return;
        }
        let Ok(key) = key.name().parse::<Key>() else {
            return; // tecla sem suporte (ou só um modificador): segue esperando
        };
        let shortcut = Shortcut {
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            logo: false,
            key,
        };
        if !(shortcut.ctrl || shortcut.alt || shortcut.shift) {
            toasts.info("Use ao menos Ctrl, Alt ou Shift junto com a tecla (Esc cancela).");
            return;
        }
        self.capturing = None;
        self.apply(shortcuts, action, Some(shortcut), toasts);
    }
}

/// Linha "comando + Copiar" para o usuário atrelar no compositor.
fn command_row(ui: &mut Ui, action: ShortcutAction, toasts: &mut Toasts) {
    widgets::inline_row(ui, Layout::left_to_right(Align::Center), |ui| {
        widgets::keycap(ui, action.cli_command());
        if ui.add(widgets::button("Copiar")).clicked() {
            ui.ctx().copy_text(action.cli_command().to_owned());
            toasts.ok("Comando copiado.");
        }
        ui.label(RichText::new(action.label()).color(theme::pal().label_2));
    });
}
