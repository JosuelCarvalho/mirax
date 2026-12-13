//! Barra superior: identidade do app, status do overlay, alternância
//! rápida de visibilidade e ações globais (desfazer/refazer, restaurar).

use eframe::egui::{self, vec2, Align, Layout, RichText, Sense, Stroke, TextureId, Ui};

use super::{platform, theme, widgets};

/// O que o usuário pediu na barra neste quadro.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ToolbarActions {
    pub undo: bool,
    pub redo: bool,
    pub reset: bool,
}

pub struct ToolbarState {
    pub overlay_running: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub is_default: bool,
    /// Textura da marca do Mirax (ver `brand::load_mark`).
    pub mark: Option<TextureId>,
}

pub fn toolbar(ui: &mut Ui, state: &ToolbarState, visible: &mut bool) -> ToolbarActions {
    let mut actions = ToolbarActions::default();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GRID;
        if let Some(mark) = state.mark {
            app_mark(ui, mark);
        }
        ui.label(
            RichText::new("Mirax")
                .font(theme::font(theme::Type::Headline))
                .color(theme::pal().label),
        );
        ui.add_space(theme::GRID);
        if state.overlay_running {
            widgets::status_pill(ui, "Ativa", theme::pal().success, true)
                .on_hover_text("O overlay está em execução.");
        } else {
            widgets::status_pill(ui, "Parada", theme::pal().label_3, false)
                .on_hover_text("O overlay não está em execução. Inicie-o na seção Overlay.");
        }

        ui.add_space(theme::GRID);
        vertical_divider(ui);
        ui.add_space(theme::GRID);
        widgets::toggle_labeled(ui, visible, "Mostrar mira")
            .on_hover_text(platform::SHOW_SHORTCUT_HINT);
        ui.label(RichText::new("Mostrar mira").color(theme::pal().label))
            .on_hover_text(platform::SHOW_SHORTCUT_HINT);

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::GRID;
            actions.reset = ui
                .add_enabled(!state.is_default, widgets::button("Restaurar padrão"))
                .on_hover_text("Volta todos os ajustes da mira ao padrão.")
                .clicked();
            actions.redo = ui
                .add_enabled(state.can_redo, widgets::button("Refazer"))
                .on_hover_text("Ctrl+Shift+Z")
                .clicked();
            actions.undo = ui
                .add_enabled(state.can_undo, widgets::button("Desfazer"))
                .on_hover_text("Ctrl+Z")
                .clicked();
        });
    });
    actions
}

/// Marca do Mirax (o mesmo símbolo do ícone do app).
fn app_mark(ui: &mut Ui, mark: TextureId) {
    ui.add(egui::Image::new((mark, vec2(26.0, 26.0))));
}

fn vertical_divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0_f32, theme::pal().separator),
    );
}
