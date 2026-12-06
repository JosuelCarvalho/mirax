//! Barra superior: identidade do app, status do overlay, alternância
//! rápida de visibilidade e ações globais (desfazer/refazer, restaurar).

use eframe::egui::{self, pos2, vec2, Align, FontId, Layout, RichText, Sense, Stroke, Ui};

use super::{theme, widgets};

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
}

pub fn toolbar(ui: &mut Ui, state: &ToolbarState, visible: &mut bool) -> ToolbarActions {
    let mut actions = ToolbarActions::default();
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = theme::GRID;
        app_mark(ui);
        ui.label(
            RichText::new("Retícula")
                .font(FontId::new(17.0, theme::semibold()))
                .color(theme::TEXT),
        );
        ui.add_space(theme::GRID);
        if state.overlay_running {
            widgets::status_pill(ui, "Ativa", theme::SUCCESS, true)
                .on_hover_text("O overlay está em execução.");
        } else {
            widgets::status_pill(ui, "Parada", theme::TEXT_TERTIARY, false)
                .on_hover_text("O overlay não está em execução. Inicie-o na seção Overlay.");
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::GRID;
            widgets::toggle(ui, visible)
                .on_hover_text("Mostra ou esconde a mira sem encerrar o overlay.");
            ui.label(RichText::new("Mostrar mira").color(theme::TEXT));

            ui.add_space(theme::GRID);
            vertical_divider(ui);
            ui.add_space(theme::GRID);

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

/// Pequeno retículo desenhado (eco do ícone do app).
fn app_mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.rect_filled(rect, 7.0, egui::Color32::from_rgb(0x1c, 0x24, 0x30));
    let stroke = Stroke::new(2.0_f32, theme::ACCENT);
    p.circle_stroke(c, 6.5, stroke);
    for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let d = vec2(dx, dy);
        p.line_segment([c + d * 3.0, c + d * 10.0], stroke);
    }
    p.circle_filled(pos2(c.x, c.y), 1.3, theme::ACCENT);
}

fn vertical_divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, 22.0), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0_f32, theme::DIVIDER),
    );
}
