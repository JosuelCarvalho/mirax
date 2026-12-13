//! Ícones próprios de traço, desenhados direto no `Painter` (nada de
//! emojis nem de glifos da fonte). Cada um nasce numa grade de 20 × 20 com
//! traço de 1,5 px e pontas arredondadas, e escala para qualquer tamanho.

use std::f32::consts::TAU;

use eframe::egui::{
    vec2, Color32, Painter, Pos2, Rect, Response, Rounding, Sense, Shape, Stroke, Ui,
};

/// Lado da grade de desenho.
const GRID: f32 = 20.0;
/// Espessura do traço (em pontos, para os tamanhos usados na interface).
const STROKE: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Crosshair,
    Palette,
    Position,
    Grid,
    Trophy,
    Share,
    Gear,
    Check,
    Alert,
    Info,
    Arrow,
    Clock,
    Pulse,
    Keyboard,
    Window,
    Game,
    ChevronDown,
    ChevronRight,
}

#[cfg(test)]
impl Icon {
    pub const ALL: [Icon; 18] = [
        Self::Crosshair,
        Self::Palette,
        Self::Position,
        Self::Grid,
        Self::Trophy,
        Self::Share,
        Self::Gear,
        Self::Check,
        Self::Alert,
        Self::Info,
        Self::Arrow,
        Self::Clock,
        Self::Pulse,
        Self::Keyboard,
        Self::Window,
        Self::Game,
        Self::ChevronDown,
        Self::ChevronRight,
    ];
}

/// Construtor de formas na grade de 20 × 20.
struct Draw {
    center: Pos2,
    scale: f32,
    stroke: Stroke,
    shapes: Vec<Shape>,
}

impl Draw {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x - GRID / 2.0, y - GRID / 2.0) * self.scale
    }

    fn r(&self, v: f32) -> f32 {
        v * self.scale
    }

    /// Dots de 1/2 da espessura nas pontas: traço com pontas arredondadas.
    fn caps(&mut self, a: Pos2, b: Pos2) {
        for end in [a, b] {
            self.shapes.push(Shape::circle_filled(
                end,
                self.stroke.width / 2.0,
                self.stroke.color,
            ));
        }
    }

    fn line(&mut self, pts: &[(f32, f32)]) {
        let points: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        if let (Some(&a), Some(&b)) = (points.first(), points.last()) {
            self.caps(a, b);
        }
        self.shapes.push(Shape::line(points, self.stroke));
    }

    fn closed(&mut self, pts: &[(f32, f32)]) {
        let points: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.shapes.push(Shape::closed_line(points, self.stroke));
    }

    fn circle(&mut self, x: f32, y: f32, r: f32) {
        let (c, r) = (self.p(x, y), self.r(r));
        self.shapes.push(Shape::circle_stroke(c, r, self.stroke));
    }

    fn dot(&mut self, x: f32, y: f32, r: f32) {
        let (c, r) = (self.p(x, y), self.r(r));
        self.shapes
            .push(Shape::circle_filled(c, r, self.stroke.color));
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        let rect = Rect::from_min_max(self.p(x0, y0), self.p(x1, y1));
        self.shapes.push(Shape::rect_stroke(
            rect,
            Rounding::same(self.r(radius)),
            self.stroke,
        ));
    }

    /// Arco de círculo (ângulos em graus, 0° à direita, sentido horário).
    fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32, steps: usize) -> Vec<(f32, f32)> {
        (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    }
}

/// Formas do ícone, centrado em `center`, com `size` de lado.
pub fn shapes(icon: Icon, center: Pos2, size: f32, color: Color32) -> Vec<Shape> {
    let scale = size / GRID;
    let mut d = Draw {
        center,
        scale,
        stroke: Stroke::new(STROKE, color),
        shapes: Vec::new(),
    };
    match icon {
        Icon::Crosshair => {
            d.circle(10.0, 10.0, 5.5);
            d.line(&[(10.0, 1.8), (10.0, 5.0)]);
            d.line(&[(10.0, 15.0), (10.0, 18.2)]);
            d.line(&[(1.8, 10.0), (5.0, 10.0)]);
            d.line(&[(15.0, 10.0), (18.2, 10.0)]);
            d.dot(10.0, 10.0, 1.1);
        }
        Icon::Palette => {
            d.circle(10.0, 10.0, 7.6);
            d.dot(6.8, 8.2, 1.15);
            d.dot(10.2, 6.2, 1.15);
            d.dot(13.6, 8.4, 1.15);
            d.dot(7.4, 12.6, 1.15);
        }
        Icon::Position => {
            let mut pts = Draw::arc(10.0, 8.0, 5.6, 155.0, 385.0, 18);
            pts.push((10.0, 17.8));
            d.closed(&pts);
            d.circle(10.0, 8.0, 1.9);
        }
        Icon::Grid => {
            d.rect(3.0, 3.0, 8.6, 8.6, 1.6);
            d.rect(11.4, 3.0, 17.0, 8.6, 1.6);
            d.rect(3.0, 11.4, 8.6, 17.0, 1.6);
            d.rect(11.4, 11.4, 17.0, 17.0, 1.6);
        }
        Icon::Trophy => {
            d.line(&[
                (5.5, 3.2),
                (5.5, 8.0),
                (7.0, 10.8),
                (10.0, 11.8),
                (13.0, 10.8),
                (14.5, 8.0),
                (14.5, 3.2),
                (5.5, 3.2),
            ]);
            d.line(&[(5.5, 4.8), (3.0, 4.8), (3.0, 7.0), (5.9, 9.2)]);
            d.line(&[(14.5, 4.8), (17.0, 4.8), (17.0, 7.0), (14.1, 9.2)]);
            d.line(&[(10.0, 11.8), (10.0, 15.4)]);
            d.line(&[(6.6, 16.8), (13.4, 16.8)]);
        }
        Icon::Share => {
            d.line(&[
                (7.0, 8.0),
                (4.5, 8.0),
                (4.5, 17.0),
                (15.5, 17.0),
                (15.5, 8.0),
                (13.0, 8.0),
            ]);
            d.line(&[(10.0, 12.5), (10.0, 2.6)]);
            d.line(&[(6.8, 5.6), (10.0, 2.6), (13.2, 5.6)]);
        }
        Icon::Gear => {
            let (r_in, r_out) = (6.2, 8.2);
            let mut pts = Vec::new();
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                for (da, r) in [(-0.30, r_in), (-0.19, r_out), (0.19, r_out), (0.30, r_in)] {
                    pts.push((10.0 + r * (a + da).cos(), 10.0 + r * (a + da).sin()));
                }
            }
            d.closed(&pts);
            d.circle(10.0, 10.0, 2.6);
        }
        Icon::Check => d.line(&[(4.2, 10.6), (8.4, 14.8), (15.8, 5.4)]),
        Icon::Alert => {
            d.closed(&[(10.0, 2.8), (18.0, 16.6), (2.0, 16.6)]);
            d.line(&[(10.0, 8.0), (10.0, 11.6)]);
            d.dot(10.0, 14.0, 0.95);
        }
        Icon::Info => {
            d.circle(10.0, 10.0, 7.6);
            d.dot(10.0, 6.6, 1.0);
            d.line(&[(10.0, 9.4), (10.0, 14.2)]);
        }
        Icon::Arrow => {
            d.line(&[(10.0, 16.4), (10.0, 3.8)]);
            d.line(&[(5.4, 8.4), (10.0, 3.8), (14.6, 8.4)]);
        }
        Icon::Clock => {
            d.circle(10.0, 10.0, 7.6);
            d.line(&[(10.0, 5.6), (10.0, 10.0), (13.2, 12.0)]);
        }
        Icon::Pulse => d.line(&[
            (1.8, 10.0),
            (5.8, 10.0),
            (8.0, 4.6),
            (11.6, 15.4),
            (13.8, 10.0),
            (18.2, 10.0),
        ]),
        Icon::Keyboard => {
            d.rect(2.0, 4.8, 18.0, 15.2, 2.4);
            for x in [5.6, 8.5, 11.5, 14.4] {
                d.dot(x, 8.4, 0.85);
            }
            d.line(&[(6.4, 12.1), (13.6, 12.1)]);
        }
        Icon::Window => {
            d.rect(2.4, 3.6, 17.6, 16.4, 2.6);
            d.line(&[(2.4, 7.6), (17.6, 7.6)]);
            d.dot(5.2, 5.6, 0.7);
        }
        Icon::Game => {
            d.rect(1.8, 5.6, 18.2, 14.4, 4.2);
            d.line(&[(5.0, 10.0), (8.6, 10.0)]);
            d.line(&[(6.8, 8.2), (6.8, 11.8)]);
            d.dot(13.0, 9.0, 0.95);
            d.dot(15.2, 11.2, 0.95);
        }
        Icon::ChevronDown => d.line(&[(5.0, 7.6), (10.0, 12.6), (15.0, 7.6)]),
        Icon::ChevronRight => d.line(&[(7.6, 5.0), (12.6, 10.0), (7.6, 15.0)]),
    }
    d.shapes
}

/// Desenha o ícone centrado em `center`.
pub fn paint(painter: &Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    painter.extend(shapes(icon, center, size, color));
}

/// Ícone como widget (só desenho, sem interação).
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint(ui.painter(), icon, rect.center(), size, color);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn every_icon_draws_inside_its_box() {
        let center = pos2(100.0, 100.0);
        let size = 20.0;
        let bounds = Rect::from_center_size(center, vec2(size, size)).expand(1.0);
        for icon in Icon::ALL {
            let shapes = shapes(icon, center, size, Color32::WHITE);
            assert!(!shapes.is_empty(), "{icon:?} sem formas");
            for shape in &shapes {
                let r = shape.visual_bounding_rect();
                assert!(
                    bounds.contains_rect(r),
                    "{icon:?}: {r:?} fora de {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn icons_scale_with_size() {
        let c = pos2(0.0, 0.0);
        let small =
            Shape::Vec(shapes(Icon::Crosshair, c, 14.0, Color32::WHITE)).visual_bounding_rect();
        let big =
            Shape::Vec(shapes(Icon::Crosshair, c, 28.0, Color32::WHITE)).visual_bounding_rect();
        assert!(big.width() > small.width() * 1.6);
    }
}
