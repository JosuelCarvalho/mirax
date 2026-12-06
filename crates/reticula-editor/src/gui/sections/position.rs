//! Seção "Posição": rotação, escala e deslocamento.

use eframe::egui::Ui;
use reticula_domain::{limits, Crosshair, Offset};

use crate::gui::widgets::{self, SliderSpec};

pub fn ui(ui: &mut Ui, c: &mut Crosshair) {
    widgets::page_header(
        ui,
        "Posição",
        "Gire, redimensione ou desloque a mira em relação ao centro da tela.",
    );
    let d = Crosshair::default();

    widgets::group(ui, "Transformação", None, |card| {
        card.slider(
            "Rotação",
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
        card.slider(
            "Escala",
            &mut c.scale,
            SliderSpec::times(limits::SCALE, d.scale),
        );
    });

    widgets::group(
        ui,
        "Deslocamento",
        Some("Útil quando o jogo não usa o centro exato da tela. Valores em pixels da tela."),
        |card| {
            card.slider_i32("Horizontal (X)", &mut c.offset.x, limits::OFFSET, 0);
            card.slider_i32("Vertical (Y)", &mut c.offset.y, limits::OFFSET, 0);
            card.row("", |ui| {
                let centered = c.offset == Offset::default();
                if ui
                    .add_enabled(!centered, widgets::button("Centralizar"))
                    .clicked()
                {
                    c.offset = Offset::default();
                }
            });
        },
    );
}
