//! Seção "Posição e tamanho": escala e deslocamento.
//! (A rotação fica na seção "Mira", junto do estilo.)

use eframe::egui::Ui;
use mirax_domain::{limits, Crosshair, Offset};

use crate::gui::widgets::{self, SliderSpec};

pub fn ui(ui: &mut Ui, c: &mut Crosshair) {
    widgets::page_header(
        ui,
        "Posição e tamanho",
        "Mude o tamanho da mira ou mova-a para longe do centro da tela.",
    );
    let d = Crosshair::default();

    widgets::group(ui, "Tamanho", None, |card| {
        card.slider(
            "Ampliação",
            &mut c.scale,
            SliderSpec::times(limits::SCALE, d.scale),
        );
    });

    widgets::group_with_help(
        ui,
        "Mover a mira",
        Some(
            "Útil quando o jogo não usa o centro exato da tela. Os valores são em \
             pixels da tela.",
        ),
        None,
        |card| {
            card.slider_i32("Horizontal", &mut c.offset.x, limits::OFFSET, 0);
            card.slider_i32("Vertical", &mut c.offset.y, limits::OFFSET, 0);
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
