//! Navegação lateral: seções agrupadas por tarefa (editar, biblioteca,
//! sistema), com a seleção destacada pelo acento.

use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, FontId, Rect, Rounding, Sense, Ui};

use super::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Mira,
    Cor,
    Posicao,
    Dinamica,
    Presets,
    Cs2Pros,
    Partilhar,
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
            Self::Partilhar => "Partilhar",
            Self::Atalhos => "Atalhos",
            Self::Perfis => "Perfis por jogo",
            Self::Overlay => "Overlay",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Mira => "🎯",
            Self::Cor => "🎨",
            Self::Posicao => "📍",
            Self::Dinamica => "⚡",
            Self::Presets => "☰",
            Self::Cs2Pros => "🏆",
            Self::Partilhar => "🔗",
            Self::Atalhos => "⌨",
            Self::Perfis => "🎮",
            Self::Overlay => "🖵",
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
        &[Section::Presets, Section::Cs2Pros, Section::Partilhar],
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
    ui.add_space(theme::GRID);
    for (title, sections) in GROUPS {
        ui.add_space(theme::GRID);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .font(FontId::new(11.0, theme::semibold()))
                    .color(theme::TEXT_TERTIARY),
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
            theme::mix(theme::BG_SIDEBAR, theme::ACCENT, 0.14),
        );
        // Barra de acento à esquerda.
        let bar = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(3.0, 18.0));
        painter.rect_filled(bar, Rounding::same(1.5), theme::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(rect, Rounding::same(8.0), theme::CONTROL);
    }

    let (icon_color, text_color) = if selected {
        (theme::ACCENT, theme::TEXT)
    } else {
        (theme::TEXT_SECONDARY, theme::TEXT_SECONDARY)
    };
    let text_color = if response.hovered() && !selected {
        theme::TEXT
    } else {
        text_color
    };

    painter.text(
        pos2(rect.left() + 24.0, rect.center().y),
        Align2::CENTER_CENTER,
        section.icon(),
        FontId::proportional(16.0),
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
            theme::SUCCESS
        } else {
            theme::TEXT_TERTIARY
        };
        painter.circle_filled(pos2(rect.right() - 16.0, rect.center().y), 4.0, color);
    }

    response.clicked()
}
