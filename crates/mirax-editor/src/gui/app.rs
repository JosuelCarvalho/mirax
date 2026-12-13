//! Janela principal: compõe barra, navegação, inspetor e prévia; cuida da
//! persistência (debounce), do histórico de desfazer e dos atalhos.

use std::time::{Duration, Instant};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText};
use mirax_domain::{AppState, Crosshair, DynamicCrosshair};

use super::{
    brand,
    overlay_status::OverlayStatus,
    preview::PreviewPanel,
    sections::{
        appearance, color::ColorSection, cs2_pros::Cs2ProsSection, dynamic::DynamicSection,
        overlay, position, presets::PresetsSection, profiles::ProfilesSection, shape,
        share::ShareSection, shortcuts::ShortcutsSection, updates::UpdatesSection,
    },
    sidebar::{sidebar, Section},
    theme,
    thumbnails::Thumbnails,
    toast::Toasts,
    toolbar::{toolbar, ToolbarState},
    undo::History,
    widgets,
};
use crate::composition::Services;

/// Tempo sem mudanças antes de gravar (evita escrever a cada quadro de um arraste).
const SAVE_DEBOUNCE: Duration = Duration::from_millis(100);
/// Frequência de releitura do arquivo (mudanças feitas por `mirax toggle` etc.).
const EXTERNAL_POLL: Duration = Duration::from_secs(1);

const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const REDO_ALT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);

pub struct EditorApp {
    services: Services,
    /// Estado em edição na interface.
    state: AppState,
    /// Último estado gravado com sucesso (ou lido do disco).
    saved: AppState,
    /// Instante da última mudança ainda não gravada.
    dirty_since: Option<Instant>,
    last_external_poll: Instant,

    history: History<Crosshair>,
    section: Section,
    confirm_reset: bool,
    /// O modal de restaurar acabou de abrir (foca o botão principal).
    reset_just_opened: bool,
    /// Widget com foco no quadro anterior e se nele já houve digitação:
    /// sem digitação, Ctrl+Z continua desfazendo a mira.
    focus_seen: Option<egui::Id>,
    typed_in_focus: bool,

    overlay_status: OverlayStatus,
    preview: PreviewPanel,
    thumbnails: Thumbnails,
    color: ColorSection,
    presets: PresetsSection,
    cs2_pros: Cs2ProsSection,
    dynamic: DynamicSection,
    profiles: ProfilesSection,
    share: ShareSection,
    shortcuts: ShortcutsSection,
    updates: UpdatesSection,
    /// Tema e "reduzir movimento" (persistidos nas preferências do app).
    appearance: theme::Appearance,
    /// Tema da barra de título já aplicado (só Windows).
    #[cfg(windows)]
    title_bar_dark: Option<bool>,
    toasts: Toasts,
    /// Marca do Mirax na barra superior (ausente se o PNG não decodificar).
    mark: Option<egui::TextureHandle>,
}

impl EditorApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        services: Services,
        startup_message: Option<String>,
    ) -> Self {
        let appearance = theme::Appearance {
            theme: services.configure_updates.theme().unwrap_or_default(),
            reduce_motion: services.configure_updates.reduce_motion().unwrap_or(false),
        };
        theme::init(&cc.egui_ctx, appearance);

        let mut toasts = Toasts::default();
        let state = match services.edit.current() {
            Ok(s) => s,
            Err(e) => {
                toasts.error(format!(
                    "Não foi possível ler a configuração ({e}); usando o padrão."
                ));
                AppState::default()
            }
        };
        if let Some(msg) = startup_message {
            toasts.error(msg);
        }
        // Aviso único por sessão: fechar o editor não desliga a mira.
        toasts.info(overlay::TRAY_HINT);

        Self {
            saved: state.clone(),
            state,
            dirty_since: None,
            last_external_poll: Instant::now(),
            history: History::default(),
            section: Section::Mira,
            confirm_reset: false,
            reset_just_opened: false,
            focus_seen: None,
            typed_in_focus: false,
            overlay_status: OverlayStatus::new(&services.overlay),
            preview: PreviewPanel::new(services.renderer.clone(), services.backgrounds.clone()),
            thumbnails: Thumbnails::new(services.renderer.clone()),
            color: ColorSection::default(),
            presets: PresetsSection::new(&services.presets, &mut toasts),
            cs2_pros: Cs2ProsSection::default(),
            dynamic: DynamicSection::new(services.active_window.clone()),
            profiles: ProfilesSection::new(services.active_window.clone(), &services.presets),
            share: ShareSection::default(),
            shortcuts: ShortcutsSection::default(),
            updates: UpdatesSection::new(&services),
            appearance,
            #[cfg(windows)]
            title_bar_dark: None,
            toasts,
            mark: brand::load_mark(&cc.egui_ctx),
            services,
        }
    }

    // ------------------------------------------------------------ persistência

    fn mark_dirty(&mut self) {
        self.dirty_since = Some(Instant::now());
    }

    /// Grava se a última mudança já "assentou"; senão agenda um novo quadro.
    fn flush_if_due(&mut self, ctx: &egui::Context) {
        let Some(since) = self.dirty_since else {
            return;
        };
        let elapsed = since.elapsed();
        if elapsed < SAVE_DEBOUNCE {
            ctx.request_repaint_after(SAVE_DEBOUNCE - elapsed);
            return;
        }
        self.save_now();
    }

    fn save_now(&mut self) {
        self.dirty_since = None;
        if self.state == self.saved {
            return;
        }
        match self.services.edit.commit(self.state.clone()) {
            Ok(saved) => {
                // O caso de uso sanitiza: a interface passa a refletir o que foi gravado.
                self.state = saved.clone();
                self.saved = saved;
            }
            Err(e) => {
                // Evita repetir o erro a cada quadro: considera esta versão "vista".
                self.saved = self.state.clone();
                self.toasts.error(format!("Falha ao salvar: {e}"));
            }
        }
    }

    /// Adota mudanças feitas fora do editor (ex.: atalho `mirax toggle`),
    /// apenas quando não há edição local pendente.
    fn poll_external_changes(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(EXTERNAL_POLL);
        if self.last_external_poll.elapsed() < EXTERNAL_POLL
            || self.dirty_since.is_some()
            || self.state != self.saved
        {
            return;
        }
        self.last_external_poll = Instant::now();
        if let Ok(disk) = self.services.edit.current() {
            if disk != self.saved {
                // Mudança externa da mira (ex.: `mirax import`) também é desfazível.
                self.history
                    .record(self.state.crosshair.clone(), &disk.crosshair);
                self.state = disk.clone();
                self.saved = disk;
            }
        }
    }

    fn save_appearance(&mut self) {
        let uc = &self.services.configure_updates;
        let saved = uc
            .set_theme(self.appearance.theme)
            .and_then(|()| uc.set_reduce_motion(self.appearance.reduce_motion));
        if let Err(e) = saved {
            self.toasts
                .error(format!("Não foi possível salvar a aparência ({e})."));
        }
    }

    /// A barra de título nativa do Windows acompanha o tema.
    #[cfg(windows)]
    fn sync_title_bar(&mut self, frame: &eframe::Frame, dark: bool) {
        if self.title_bar_dark != Some(dark) {
            self.title_bar_dark = Some(dark);
            super::title_bar::use_dark(frame, dark);
        }
    }

    // ------------------------------------------------------------ ações

    fn undo(&mut self) {
        if let Some(previous) = self.history.undo(&self.state.crosshair) {
            self.state.crosshair = previous;
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.history.redo(&self.state.crosshair) {
            self.state.crosshair = next;
        }
    }

    /// Atalhos globais. Um campo de texto em que o usuário já digitou tem
    /// prioridade (desfazer do próprio campo, copiar a seleção etc.); com o
    /// foco no campo mas sem digitação, os atalhos valem para a mira.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.wants_keyboard_input();
        let focused = ctx.memory(|m| m.focused());
        if focused != self.focus_seen {
            self.focus_seen = focused;
            self.typed_in_focus = false;
        }
        if typing {
            let typed = ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Text(_) | egui::Event::Paste(_) | egui::Event::Cut
                    ) || matches!(
                        e,
                        egui::Event::Key {
                            key: Key::Backspace | Key::Delete,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
            self.typed_in_focus |= typed;
            if self.typed_in_focus {
                return;
            }
        }
        let (undo, redo, copy) = ctx.input_mut(|i| {
            // O mais específico primeiro (Ctrl+Shift+Z antes de Ctrl+Z).
            let redo = i.consume_shortcut(&REDO) || i.consume_shortcut(&REDO_ALT);
            let undo = i.consume_shortcut(&UNDO);
            let copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            (undo, redo, copy)
        });
        if redo {
            self.redo();
        } else if undo {
            self.undo();
        }
        if copy && !typing && self.section == Section::Compartilhar {
            ShareSection::copy_code(
                ctx,
                &self.services.share,
                &self.state.crosshair,
                &mut self.toasts,
            );
        }
    }

    // ------------------------------------------------------------ painéis

    fn top_bar(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::none()
            .fill(theme::pal().sidebar)
            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
            .stroke(egui::Stroke::new(1.0_f32, theme::pal().separator));
        egui::TopBottomPanel::top("barra")
            .frame(frame)
            .exact_height(56.0)
            .show(ctx, |ui| {
                let state = ToolbarState {
                    overlay_running: self.overlay_status.running,
                    can_undo: self.history.can_undo(),
                    can_redo: self.history.can_redo(),
                    is_default: self.state.crosshair == Crosshair::default(),
                    mark: self.mark.as_ref().map(|t| t.id()),
                };
                let actions = toolbar(ui, &state, &mut self.state.overlay.visible);
                if actions.undo {
                    self.undo();
                }
                if actions.redo {
                    self.redo();
                }
                if actions.reset {
                    self.confirm_reset = true;
                    self.reset_just_opened = true;
                }
            });
    }

    fn navigation(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::none()
            .fill(theme::pal().sidebar)
            .inner_margin(egui::Margin::symmetric(10.0, 4.0));
        egui::SidePanel::left("navegacao")
            .frame(frame)
            .resizable(false)
            .exact_width(208.0)
            .show_separator_line(true)
            .show(ctx, |ui| {
                // Rodapé com altura reservada: a lista rola se faltar espaço.
                const FOOTER: f32 = 36.0;
                let list_height = (ui.available_height() - FOOTER).max(0.0);
                egui::ScrollArea::vertical()
                    .max_height(list_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        sidebar(ui, &mut self.section, self.overlay_status.running);
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("Versão {}", env!("CARGO_PKG_VERSION")))
                            .size(theme::SIZE_SMALL)
                            .color(theme::pal().label_3),
                    );
                });
            });
    }

    fn inspector(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::none().fill(theme::pal().grouped);
        egui::SidePanel::left("inspetor")
            .frame(frame)
            .resizable(true)
            .default_width(420.0)
            .width_range(380.0..=620.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("inspetor", self.section))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::none()
                            .inner_margin(egui::Margin {
                                left: theme::INSPECTOR_MARGIN,
                                right: theme::INSPECTOR_MARGIN,
                                top: 24.0,
                                bottom: 28.0,
                            })
                            .show(ui, |ui| self.section_content(ui));
                    });
            });
    }

    fn section_content(&mut self, ui: &mut egui::Ui) {
        let c = &mut self.state.crosshair;
        match self.section {
            Section::Dinamica => self.dynamic.ui(
                ui,
                &mut self.state.dynamic,
                DynamicCrosshair::affects(c.style),
                self.services.probe_input,
            ),
            Section::Mira => shape::ui(ui, c, &mut self.thumbnails),
            Section::Cor => self.color.ui(ui, c),
            Section::Posicao => position::ui(ui, c),
            Section::Presets => self.presets.ui(
                ui,
                &self.services.presets,
                c,
                &mut self.thumbnails,
                &mut self.toasts,
            ),
            Section::Cs2Pros => self
                .cs2_pros
                .ui(ui, c, &mut self.thumbnails, &mut self.toasts),
            Section::Compartilhar => self.share.ui(ui, &self.services.share, c, &mut self.toasts),
            Section::Atalhos => self.shortcuts.ui(
                ui,
                &mut self.state.shortcuts,
                &self.services,
                self.overlay_status.running,
                &mut self.toasts,
            ),
            Section::Perfis => self.profiles.ui(
                ui,
                &self.services.presets,
                &mut self.state.profiles,
                &mut self.toasts,
            ),
            Section::Overlay => {
                overlay::ui(
                    ui,
                    &self.services.overlay,
                    &mut self.overlay_status,
                    &mut self.state.overlay,
                    &mut self.toasts,
                );
                if appearance::ui(ui, &mut self.appearance) {
                    theme::set_appearance(ui.ctx(), self.appearance);
                    ui.ctx().request_repaint();
                    self.save_appearance();
                }
                self.updates.ui(ui, &self.services, &mut self.toasts);
            }
        }
    }

    fn preview(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::none()
            .fill(theme::pal().window)
            .inner_margin(egui::Margin::same(20.0));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            // Simulação da mira dinâmica (só enquanto há atividade simulada).
            // Soma-se ao pulso dentro da prévia (um único caminho de render).
            let extra = self.dynamic.tick(ctx, &self.state.dynamic);
            let extra = if DynamicCrosshair::affects(self.state.crosshair.style) {
                extra
            } else {
                0.0
            };
            self.preview
                .ui(ui, &self.state.crosshair, extra, self.state.overlay.visible);
        });
    }

    /// Confirmação para "Restaurar padrão" (com fundo escurecido).
    fn reset_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_reset {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.confirm_reset = false;
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("veu"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(140));
                if response.clicked() {
                    self.confirm_reset = false;
                }
            });

        egui::Window::new("restaurar")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([360.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Restaurar a mira padrão?").font(theme::font(theme::Type::Title)),
                );
                ui.add_space(4.0);
                widgets::helper(
                    ui,
                    "Todos os ajustes de estilo, cor e posição voltam ao padrão. \
                     Você pode desfazer com Ctrl+Z.",
                );
                ui.add_space(theme::GRID);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let primary = ui.add(widgets::primary_button("Restaurar"));
                    if self.reset_just_opened {
                        primary.request_focus();
                        self.reset_just_opened = false;
                    }
                    let enter = ui.input(|i| {
                        i.events.iter().any(|e| {
                            matches!(
                                e,
                                egui::Event::Key {
                                    key: Key::Enter,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                }
                            )
                        })
                    });
                    if primary.clicked() || enter {
                        self.state.crosshair = Crosshair::default();
                        self.confirm_reset = false;
                        self.toasts
                            .ok("Mira restaurada para o padrão. Ctrl+Z desfaz.");
                    }
                    if ui.add(widgets::button("Cancelar")).clicked() {
                        self.confirm_reset = false;
                    }
                });
            });
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        {
            let dark = theme::sync(ctx);
            self.sync_title_bar(_frame, dark);
        }
        #[cfg(not(windows))]
        theme::sync(ctx);
        widgets::track_input_mode(ctx);
        widgets::track_input_mode(ctx);
        self.poll_external_changes(ctx);
        self.overlay_status.poll_if_due(ctx, &self.services.overlay);
        self.updates.poll(ctx, &mut self.toasts);
        self.handle_shortcuts(ctx);

        let before = self.state.clone();

        self.top_bar(ctx);
        self.navigation(ctx);
        self.inspector(ctx);
        self.preview(ctx);
        self.reset_dialog(ctx);
        self.toasts.show(ctx);

        // Histórico: agrupa arrastes e digitação num único passo de desfazer.
        let in_gesture = ctx.input(|i| i.pointer.any_down()) || ctx.wants_keyboard_input();
        self.history
            .observe(&before.crosshair, &self.state.crosshair, in_gesture);

        // Qualquer mudança (controles, presets, importação, visibilidade)
        // reinicia o debounce: grava quando o usuário "para" de mexer.
        if self.state != before {
            self.mark_dirty();
        }
        self.flush_if_due(ctx);
    }
}

impl Drop for EditorApp {
    /// Não perde a última edição se a janela fechar dentro do debounce.
    fn drop(&mut self) {
        if self.dirty_since.is_some() || self.state != self.saved {
            self.save_now();
        }
    }
}
