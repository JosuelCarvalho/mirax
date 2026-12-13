//! Seção "Mira": estilo (grade visual), rotação e forma.

use eframe::egui::{
    self, pos2, vec2, Align2, CursorIcon, FontId, Rect, RichText, Rounding, Sense, Stroke, Ui,
};
use mirax_domain::{limits, Crosshair, CrosshairStyle, Param};

use crate::gui::{
    theme,
    thumbnails::Thumbnails,
    widgets::{self, SliderSpec},
};

const TILE_MIN_WIDTH: f32 = 84.0;
const TILE_HEIGHT: f32 = 84.0;
const TILE_GAP: f32 = 8.0;

pub fn ui(ui: &mut Ui, c: &mut Crosshair, thumbs: &mut Thumbnails) {
    widgets::page_header(
        ui,
        "Mira",
        "Escolha o formato e ajuste as proporções. A prévia ao lado mostra o resultado real.",
    );

    widgets::group(ui, "Estilo", None, |card| {
        card.full(|ui| style_grid(ui, c, thumbs));
    });

    rotation_group(ui, c);

    if c.uses(Param::Image) {
        image_group(ui, c);
        return;
    }

    let d = Crosshair::default();
    let uses_shape = [Param::Thickness, Param::Length, Param::Gap, Param::Radius]
        .into_iter()
        .any(|p| c.uses(p))
        || c.style.uses(Param::Count)
        || c.style.uses(Param::DotSize);
    if uses_shape {
        widgets::group(
            ui,
            "Forma",
            Some("Só aparecem os ajustes que fazem sentido para o estilo escolhido."),
            |card| {
                if c.uses(Param::Thickness) {
                    card.slider(
                        "Espessura",
                        &mut c.thickness,
                        SliderSpec::px(limits::THICKNESS, d.thickness),
                    );
                }
                if c.uses(Param::Length) {
                    card.slider(
                        "Comprimento",
                        &mut c.length,
                        SliderSpec::px(limits::LENGTH, d.length),
                    );
                }
                if c.uses(Param::Gap) {
                    card.slider(
                        "Espaço central",
                        &mut c.gap,
                        SliderSpec::px(limits::GAP, d.gap),
                    );
                }
                if c.uses(Param::Radius) {
                    card.slider(
                        "Raio",
                        &mut c.radius,
                        SliderSpec::px(limits::RADIUS, d.radius),
                    );
                }
                if c.style.uses(Param::Count) {
                    let label = if c.style == CrosshairStyle::Segmented {
                        "Arcos"
                    } else {
                        "Pontos"
                    };
                    card.slider_count(label, &mut c.count, limits::COUNT, d.count);
                }
                if c.style.uses(Param::SegmentGap) {
                    card.slider(
                        "Espaço entre arcos",
                        &mut c.segment_gap,
                        SliderSpec::degrees(limits::SEGMENT_GAP, d.segment_gap),
                    );
                }
                if c.style.uses(Param::DotSize) {
                    card.slider(
                        if c.style == CrosshairStyle::Dot {
                            "Tamanho"
                        } else {
                            "Tamanho dos pontos"
                        },
                        &mut c.dot_size,
                        SliderSpec::px(limits::DOT_SIZE, d.dot_size),
                    );
                }
            },
        );
    }

    widgets::group(
        ui,
        "Detalhes",
        Some("Com bordas suaves desligadas, as linhas ficam nítidas e alinhadas aos pixels."),
        |card| {
            if c.style.uses(Param::CenterDot) {
                card.toggle("Ponto central", &mut c.center_dot);
                // Em "Pontos de dispersão" o tamanho já está em "Forma"
                // (e vale também para o ponto central).
                if !c.style.uses(Param::DotSize) {
                    let enabled = c.center_dot;
                    card.slider_if(
                        enabled,
                        "Tamanho do ponto",
                        &mut c.dot_size,
                        SliderSpec::px(limits::DOT_SIZE, d.dot_size),
                    );
                }
            }
            if c.uses(Param::Arms) {
                card.row("Braços", |ui| arms_chips(ui, c));
            }
            card.toggle("Bordas suaves", &mut c.antialias);
        },
    );

    if c.style.uses(Param::Pulse) {
        pulse_group(ui, c);
    }
}

/// Efeito de "respiração": a mira se afasta do centro e volta, em ciclo.
fn pulse_group(ui: &mut Ui, c: &mut Crosshair) {
    let d = Crosshair::default().pulse;
    widgets::group(
        ui,
        "Pulso",
        Some("A mira expande e contrai sozinha, em ciclo, mesmo parada. Diferente da mira dinâmica, que reage ao tiro e ao andar. A prévia mostra ao vivo."),
        |card| {
            card.toggle("Pulso", &mut c.pulse.enabled);
            let on = c.pulse.enabled;
            card.slider_if(
                on,
                "Período",
                &mut c.pulse.period,
                SliderSpec::seconds(limits::PULSE_PERIOD, d.period),
            );
            card.slider_if(
                on,
                "Amplitude",
                &mut c.pulse.amplitude,
                SliderSpec::px(limits::PULSE_AMPLITUDE, d.amplitude),
            );
        },
    );
}

fn style_grid(ui: &mut Ui, c: &mut Crosshair, thumbs: &mut Thumbnails) {
    let width = ui.available_width();
    let cols = (((width + TILE_GAP) / (TILE_MIN_WIDTH + TILE_GAP)).floor() as usize).max(1);
    let tile_w = (width - TILE_GAP * (cols as f32 - 1.0)) / cols as f32;

    for chunk in CrosshairStyle::ALL.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TILE_GAP;
            for &style in chunk {
                if style_tile(ui, style, c, thumbs, tile_w) {
                    c.style = style;
                }
            }
        });
        ui.add_space(TILE_GAP - ui.spacing().item_spacing.y);
    }
}

fn style_tile(
    ui: &mut Ui,
    style: CrosshairStyle,
    c: &Crosshair,
    thumbs: &mut Thumbnails,
    width: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, TILE_HEIGHT), Sense::click());
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(style.label());
    let selected = c.style == style;

    let (fill, stroke) = if selected {
        (
            theme::mix(theme::CONTROL, theme::ACCENT, 0.12),
            Stroke::new(2.0_f32, theme::ACCENT),
        )
    } else if response.hovered() {
        (
            theme::CONTROL_HOVER,
            Stroke::new(1.0_f32, theme::CONTROL_ACTIVE),
        )
    } else {
        (theme::CONTROL, Stroke::NONE)
    };
    ui.painter().rect(rect, Rounding::same(8.0), fill, stroke);

    let thumb_rect = Rect::from_min_max(
        rect.min + vec2(6.0, 6.0),
        pos2(rect.right() - 6.0, rect.bottom() - 26.0),
    );
    if style == CrosshairStyle::Image {
        ui.painter().text(
            thumb_rect.center(),
            Align2::CENTER_CENTER,
            "PNG",
            FontId::new(14.0, theme::semibold()),
            theme::TEXT_SECONDARY,
        );
    } else {
        let sample = Thumbnails::style_sample(style, c);
        thumbs.paint(ui, &format!("estilo:{}", style.id()), &sample, thumb_rect);
    }

    let label = short_label(style);
    ui.painter().text(
        pos2(rect.center().x, rect.bottom() - 14.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        if selected {
            theme::TEXT
        } else {
            theme::TEXT_SECONDARY
        },
    );
    response.clicked() && !selected
}

/// Rótulos curtos para caber nos blocos (o nome completo fica na dica).
fn short_label(style: CrosshairStyle) -> &'static str {
    match style {
        CrosshairStyle::Cross => "Cruz",
        CrosshairStyle::Chevron => "Chevron",
        CrosshairStyle::Image => "Imagem",
        CrosshairStyle::Segmented => "Segmentado",
        CrosshairStyle::Scatter => "Pontos",
        other => other.label(),
    }
}

fn arms_chips(ui: &mut Ui, c: &mut Crosshair) {
    ui.spacing_mut().item_spacing.x = 6.0;
    for (value, label) in [
        (&mut c.arms.top, "Cima"),
        (&mut c.arms.bottom, "Baixo"),
        (&mut c.arms.left, "Esq."),
        (&mut c.arms.right, "Dir."),
    ] {
        let text = RichText::new(label).size(13.0).color(if *value {
            theme::ON_ACCENT
        } else {
            theme::TEXT_SECONDARY
        });
        let button = egui::Button::new(text)
            .fill(if *value {
                theme::ACCENT
            } else {
                theme::CONTROL
            })
            .rounding(Rounding::same(12.0))
            .min_size(vec2(0.0, 24.0));
        if ui.add(button).clicked() {
            *value = !*value;
        }
    }
}

fn image_group(ui: &mut Ui, c: &mut Crosshair) {
    widgets::group(
        ui,
        "Imagem",
        Some(
            "Somente PNG. A imagem é centralizada na tela; use transparência nas \
             áreas vazias. Cor e contorno vêm do próprio arquivo.",
        ),
        |card| {
            card.full(|ui| {
                ui.label(RichText::new("Caminho do arquivo").color(theme::TEXT));
                let mut text = c.image_path.clone().unwrap_or_default();
                let response = ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(crate::gui::platform::IMAGE_PATH_HINT)
                        .desired_width(f32::INFINITY)
                        .margin(vec2(8.0, 6.0)),
                );
                if response.changed() {
                    c.image_path = Some(text);
                }
            });
        },
    );
}

/// Rotação da mira (vale para todos os estilos, inclusive imagem).
fn rotation_group(ui: &mut Ui, c: &mut Crosshair) {
    let d = Crosshair::default();
    widgets::group(ui, "Rotação", None, |card| {
        card.slider(
            "Ângulo",
            &mut c.rotation,
            SliderSpec::degrees(limits::ROTATION, d.rotation),
        );
        card.row("", |ui| {
            for (label, delta) in [("−45°", -45.0), ("−1°", -1.0), ("+1°", 1.0), ("+45°", 45.0)]
            {
                if ui.small_button(label).clicked() {
                    c.rotation = (c.rotation + delta).rem_euclid(360.0);
                }
            }
        });
    });
}
