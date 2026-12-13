//! Seção "Perfis por jogo": regras "programa em foco → preset".
//!
//! Edita só as regras no estado em memória (gravadas pelo `app.rs`). Quem
//! troca a mira é o overlay, que observa a janela em foco.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::{ActiveWindowSource, ActiveWindowSupport, ManagePresets};
use mirax_domain::GameProfiles;

use crate::gui::{
    icons::Icon,
    theme,
    toast::Toasts,
    widgets::{self, Head},
};

/// Quanto tempo esperamos o usuário trocar para o jogo ao capturar.
const CAPTURE_WINDOW: Duration = Duration::from_secs(8);
const CAPTURE_POLL: Duration = Duration::from_millis(250);
/// Janelas do próprio Mirax não servem de regra.
const OWN_IDS: [&str; 4] = ["mirax", "mirax.exe", "mirax-overlay", "mirax-overlay.exe"];

pub struct ProfilesSection {
    windows: Arc<dyn ActiveWindowSource>,
    /// Consultado na primeira vez que a seção aparece (no Wayland abre a
    /// conexão com o compositor).
    support: Option<ActiveWindowSupport>,
    preset_names: Vec<String>,
    pattern: String,
    preset: String,
    capture_until: Option<Instant>,
}

impl ProfilesSection {
    pub fn new(windows: Arc<dyn ActiveWindowSource>, presets: &ManagePresets) -> Self {
        let preset_names: Vec<String> = presets
            .list()
            .map(|l| l.into_iter().map(|p| p.name).collect())
            .unwrap_or_default();
        Self {
            windows,
            support: None,
            preset: preset_names.first().cloned().unwrap_or_default(),
            preset_names,
            pattern: String::new(),
            capture_until: None,
        }
    }

    /// Recarrega os nomes (presets podem ter sido criados/apagados).
    fn reload_presets(&mut self, presets: &ManagePresets) {
        if let Ok(list) = presets.list() {
            self.preset_names = list.into_iter().map(|p| p.name).collect();
            if !self.preset_names.contains(&self.preset) {
                self.preset = self.preset_names.first().cloned().unwrap_or_default();
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        presets: &ManagePresets,
        profiles: &mut GameProfiles,
        toasts: &mut Toasts,
    ) {
        if self.support.is_none() {
            self.reload_presets(presets);
        }
        let support = self
            .support
            .get_or_insert_with(|| self.windows.support())
            .clone();
        let available = support == ActiveWindowSupport::Available;

        widgets::page_header(
            ui,
            "Perfis por jogo",
            "Troque a mira sozinho conforme o programa em foco.",
        );

        if let ActiveWindowSupport::Unavailable(reason) = &support {
            widgets::group(ui, "Indisponível neste sistema", None, |card| {
                card.notice(Icon::Alert, theme::pal().warning, reason);
                card.full(|ui| {
                    widgets::helper(
                        ui,
                        "As regras ficam salvas, mas só valem num sistema que informe \
                         a janela em foco.",
                    );
                });
            });
        }

        let head = Head {
            title: "Recurso",
            icon: Some(Icon::Game),
            help: Some(
                "O overlay troca a mira sem mexer na mira salva: ao sair do jogo, ou \
                 sem regra que combine, volta a mira atual do editor. A prévia do \
                 editor continua mostrando a mira atual. Trocar de preset durante o \
                 jogo muda a mira atual, mas a tela segue com a do perfil até você \
                 sair dele.",
            ),
            footnote: None,
        };
        widgets::group_head(ui, head, |card| {
            card.toggle("Trocar a mira pelo jogo", &mut profiles.enabled);
        });

        self.new_rule_card(ui, profiles, available, toasts);
        self.rules_card(ui, profiles);
    }

    fn new_rule_card(
        &mut self,
        ui: &mut Ui,
        profiles: &mut GameProfiles,
        available: bool,
        toasts: &mut Toasts,
    ) {
        self.poll_capture(ui.ctx(), toasts);

        widgets::group(
            ui,
            "Nova regra",
            Some(
                "Use o nome do programa (Windows, ex.: cs2.exe) ou o app_id da janela \
                 (Linux, ex.: steam_app_730). Maiúsculas não importam e * vale por \
                 qualquer trecho (steam_app_*).",
            ),
            |card| {
                card.full(|ui| {
                    widgets::text_field(
                        ui,
                        &mut self.pattern,
                        widgets::Field {
                            hint: "Programa ou app_id",
                            mono: true,
                            ..Default::default()
                        },
                    );
                });
                card.row("Preset", |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let width = ui.available_width().clamp(120.0, 240.0);
                        let current = self.preset.clone();
                        widgets::select(ui, "perfis-preset", width, &current, |ui| {
                            for name in &self.preset_names {
                                if widgets::menu_item(ui, *name == self.preset, name).clicked() {
                                    self.preset = name.clone();
                                    widgets::close_menu(ui);
                                }
                            }
                        });
                    });
                });
                card.full(|ui| {
                    widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                        let can_add = !self.pattern.trim().is_empty() && !self.preset.is_empty();
                        if ui
                            .add_enabled(can_add, widgets::primary_button("Adicionar"))
                            .clicked()
                        {
                            match profiles.add_rule(&self.pattern, &self.preset) {
                                Ok(()) => {
                                    toasts
                                        .ok(format!("Regra para “{}” salva.", self.pattern.trim()));
                                    self.pattern.clear();
                                }
                                Err(e) => toasts.error(e),
                            }
                        }
                        let capturing = self.capture_until.is_some();
                        let label = if capturing {
                            "Aguardando… troque para o jogo"
                        } else {
                            "Capturar janela em foco"
                        };
                        if ui
                            .add_enabled(available && !capturing, widgets::button(label))
                            .on_hover_text(
                                "Clique e, em até 8 segundos, passe para a janela do jogo \
                                 (Alt+Tab): o programa dela é preenchido aqui.",
                            )
                            .clicked()
                        {
                            self.capture_until = Some(Instant::now() + CAPTURE_WINDOW);
                        }
                    });
                });
            },
        );
    }

    /// Enquanto captura, olha a janela em foco; a primeira que não for do
    /// próprio Mirax preenche o campo.
    fn poll_capture(&mut self, ctx: &egui::Context, toasts: &mut Toasts) {
        let Some(deadline) = self.capture_until else {
            return;
        };
        if let Some(window) = self.windows.active() {
            let own = OWN_IDS.contains(&window.id.to_lowercase().as_str());
            if !own {
                self.pattern = window.id.clone();
                self.capture_until = None;
                toasts.ok(format!("Janela capturada: {}", window.id));
                return;
            }
        }
        if Instant::now() >= deadline {
            self.capture_until = None;
            toasts.error("Nenhuma janela de outro programa ganhou o foco a tempo.");
        } else {
            ctx.request_repaint_after(CAPTURE_POLL);
        }
    }

    fn rules_card(&mut self, ui: &mut Ui, profiles: &mut GameProfiles) {
        let mut remove = None;
        widgets::group(
            ui,
            "Regras",
            Some("Vale a primeira regra que combina. Sem regra, vale a mira atual."),
            |card| {
                if profiles.rules.is_empty() {
                    card.full(|ui| widgets::helper(ui, "Nenhuma regra ainda."));
                }
                for (i, rule) in profiles.rules.iter().enumerate() {
                    card.full(|ui| {
                        widgets::inline_row(ui, Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(widgets::button("Remover")).clicked() {
                                remove = Some(i);
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                widgets::keycap(ui, &rule.pattern);
                            });
                        });
                        let missing = !self.preset_names.contains(&rule.preset);
                        if missing {
                            ui.label(
                                RichText::new(format!("Preset “{}” não encontrado", rule.preset))
                                    .size(theme::SIZE_SMALL)
                                    .color(theme::pal().warning),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!("Preset: {}", rule.preset))
                                    .size(theme::SIZE_SMALL)
                                    .color(theme::pal().label_2),
                            );
                        }
                    });
                }
            },
        );
        if let Some(i) = remove {
            profiles.remove_rule(i);
        }
    }
}
