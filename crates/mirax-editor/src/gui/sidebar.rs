//! Navegação lateral: seções agrupadas por tarefa (editar, biblioteca,
//! sistema), com a seleção destacada pelo acento.

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, FontId, Rect, Rounding, Sense, Ui};

use super::{
    icons::{self, Icon},
    theme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Mira,
    Cor,
    Posicao,
    Presets,
    Cs2Pros,
    Compartilhar,
    Overlay,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mira => "Mira",
            Self::Cor => "Cor",
            Self::Posicao => "Posição e tamanho",
            Self::Presets => "Presets",
            Self::Cs2Pros => "CS2 Pros",
            Self::Compartilhar => "Compartilhar",
            Self::Overlay => "Overlay",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Mira => Icon::Crosshair,
            Self::Cor => Icon::Palette,
            Self::Posicao => Icon::Position,
            Self::Presets => Icon::Grid,
            Self::Cs2Pros => Icon::Trophy,
            Self::Compartilhar => Icon::Share,
            Self::Overlay => Icon::Window,
        }
    }
}

/// (título do grupo, seções)
const GROUPS: [(&str, &[Section]); 3] = [
    ("Editar", &[Section::Mira, Section::Cor, Section::Posicao]),
    (
        "Biblioteca",
        &[Section::Presets, Section::Cs2Pros, Section::Compartilhar],
    ),
    ("Sistema", &[Section::Overlay]),
];

const ROW_HEIGHT: f32 = 34.0;

/// Desenha a navegação. `overlay_running` alimenta um indicador discreto
/// ao lado de "Overlay".
pub fn sidebar(ui: &mut Ui, current: &mut Section, overlay_running: bool) {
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
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();

    if selected {
        painter.rect_filled(
            rect,
            Rounding::same(8.0),
            theme::mix(theme::pal().sidebar, theme::pal().accent, 0.14),
        );
        // Barra de acento à esquerda.
        let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(3.0, 18.0));
        painter.rect_filled(bar, Rounding::same(1.5), theme::pal().accent);
    } else if response.hovered() {
        painter.rect_filled(rect, Rounding::same(8.0), theme::pal().fill_1);
    }

    let (icon_color, text_color) = if selected {
        (theme::pal().accent, theme::pal().label)
    } else {
        (theme::pal().label_2, theme::pal().label_2)
    };
    let text_color = if response.hovered() && !selected {
        theme::pal().label
    } else {
        text_color
    };

    icons::paint(
        painter,
        section.icon(),
        pos2(rect.left() + 24.0, rect.center().y),
        18.0,
        icon_color,
    );
    let font = if selected {
        FontId::new(theme::SIZE_BODY, theme::semibold())
    } else {
        FontId::proportional(theme::SIZE_BODY)
    };
    painter.text(
        pos2(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        section.label(),
        font,
        text_color,
    );

    if let Some(running) = badge {
        let color = if running {
            theme::pal().success
        } else {
            theme::pal().label_3
        };
        painter.circle_filled(pos2(rect.right() - 16.0, rect.center().y), 4.0, color);
    }

    response.clicked()
}
