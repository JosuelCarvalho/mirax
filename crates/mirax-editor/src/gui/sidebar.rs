//! Navegação lateral: seções agrupadas por tarefa (editar, biblioteca,
//! sistema), com a seleção destacada pelo acento.

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, FontId, Rounding, Sense, Ui};

use super::{
    icons::{self, Icon},
    theme, widgets,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Mira,
    Cor,
    Posicao,
    Dinamica,
    Presets,
    Cs2Pros,
    Compartilhar,
    Atalhos,
    Perfis,
    Overlay,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mira => "Mira",
            Self::Cor => "Cor",
            Self::Posicao => "Posição e tamanho",
            Self::Dinamica => "Mira dinâmica",
            Self::Presets => "Presets",
            Self::Cs2Pros => "CS2 Pros",
            Self::Compartilhar => "Compartilhar",
            Self::Atalhos => "Atalhos",
            Self::Perfis => "Perfis por jogo",
            Self::Overlay => "Overlay",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Mira => Icon::Crosshair,
            Self::Cor => Icon::Palette,
            Self::Posicao => Icon::Position,
            Self::Dinamica => Icon::Pulse,
            Self::Presets => Icon::Grid,
            Self::Cs2Pros => Icon::Trophy,
            Self::Compartilhar => Icon::Share,
            Self::Atalhos => Icon::Keyboard,
            Self::Perfis => Icon::Game,
            Self::Overlay => Icon::Window,
        }
    }
}

/// (título do grupo, seções)
const GROUPS: [(&str, &[Section]); 3] = [
    (
        "Editar",
        &[
            Section::Mira,
            Section::Cor,
            Section::Posicao,
            Section::Dinamica,
        ],
    ),
    (
        "Biblioteca",
        &[Section::Presets, Section::Cs2Pros, Section::Compartilhar],
    ),
    (
        "Sistema",
        &[Section::Atalhos, Section::Perfis, Section::Overlay],
    ),
];

const ROW_HEIGHT: f32 = 34.0;

/// Desenha a navegação. `overlay_running` alimenta um indicador discreto
/// ao lado de "Overlay".
pub fn sidebar(ui: &mut Ui, current: &mut Section, overlay_running: bool) {
    // Dez linhas precisam caber em janelas baixas (960 × 600) sem rolagem.
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(theme::GRID);
    for (title, sections) in GROUPS {
        ui.add_space(theme::GRID);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(title)
                    .font(theme::medium_font(theme::Type::Footnote.size()))
                    .color(theme::pal().label_3),
            );
        });
        ui.add_space(2.0);
        for &section in sections {
            let badge = (section == Section::Overlay).then_some(overlay_running);
            if nav_row(ui, section, *current == section, badge) {
                *current = section;
            }
        }
    }
}

fn nav_row(ui: &mut Ui, section: Section, selected: bool, badge: Option<bool>) -> bool {
    let p = theme::pal();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    widgets::describe(
        &response,
        egui::WidgetType::SelectableLabel,
        section.label(),
    );
    let painter = ui.painter();
    let radius = theme::RADIUS_CONTROL;

    let on = ui.ctx().animate_bool_responsive(response.id, selected);
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id.with("h"), response.hovered() && !selected);
    let tint = theme::mix(p.sidebar, p.accent, if p.dark { 0.16 } else { 0.14 });
    let fill = theme::mix(theme::mix(p.sidebar, p.fill_1, hover), tint, on);
    if on > 0.0 || hover > 0.0 {
        painter.rect_filled(rect, Rounding::same(radius), fill);
    }

    let icon_color = theme::mix(p.label_2, p.accent_text, on);
    let text_color = theme::mix(theme::mix(p.label_2, p.label, hover), p.label, on);

    icons::paint(
        painter,
        section.icon(),
        pos2(rect.left() + 22.0, rect.center().y),
        18.0,
        icon_color,
    );
    let font = if selected {
        theme::medium_font(theme::SIZE_BODY)
    } else {
        FontId::proportional(theme::SIZE_BODY)
    };
    painter.text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        section.label(),
        font,
        text_color,
    );

    if let Some(running) = badge {
        let color = if running { p.success } else { p.label_4 };
        painter.circle_filled(pos2(rect.right() - 16.0, rect.center().y), 4.0, color);
    }
    widgets::focus_ring(ui, &response, rect, radius);

    response.clicked()
}
