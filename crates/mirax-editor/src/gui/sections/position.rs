//! Seção "Posição e tamanho": escala e deslocamento.
//! (A rotação fica na seção "Mira", junto do estilo.)

use eframe::egui::Ui;
use mirax_domain::{limits, Crosshair, Offset};

use crate::gui::widgets::{self, SliderSpec};

pub fn ui(ui: &mut Ui, c: &mut Crosshair) {
    widgets::page_header(
        ui,
        "Posição e tamanho",
        "Redimensione a mira ou desloque-a em relação ao centro da tela.",
    );
    let d = Crosshair::default();

    widgets::group(ui, "Tamanho", None, |card| {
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
