//! Converte uma [`Crosshair`] em primitivas vetoriais ([`Shape`]).
//!
//! Cada estilo é uma estratégia ([`ShapeStrategy`]). Para criar um novo
//! estilo basta implementar a trait e registrá-la em [`strategy_for`]:
//! nenhuma estratégia existente precisa mudar (Aberto/Fechado).

use crate::{
    crosshair::{Arms, Crosshair},
    shape::{Point, Shape},
    style::CrosshairStyle,
};

/// Medidas já multiplicadas pela escala.
#[derive(Debug, Clone, Copy)]
pub struct Dimensions {
    pub thickness: f32,
    pub length: f32,
    pub gap: f32,
    pub radius: f32,
    pub dot: f32,
    pub arms: Arms,
    pub round_dot: bool,
}

impl Dimensions {
    fn from(c: &Crosshair) -> Self {
        let s = c.scale;
        Self {
            thickness: c.thickness * s,
            length: c.length * s,
            gap: c.gap * s,
            radius: c.radius * s,
            dot: c.dot_size * s,
            arms: c.arms,
            round_dot: c.antialias,
        }
    }

    fn dot_shape(&self) -> Shape {
        if self.round_dot {
            Shape::Disc {
                radius: self.dot / 2.0,
            }
        } else {
            Shape::Rect {
                x: -self.dot / 2.0,
                y: -self.dot / 2.0,
                w: self.dot,
                h: self.dot,
            }
        }
    }
}

/// Estratégia de geração de formas de um estilo.
pub trait ShapeStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape>;

    /// Rotação extra própria do estilo (ex.: o X é uma cruz a 45°).
    fn base_rotation(&self) -> f32 {
        0.0
    }
}

// ---------------------------------------------------------------- estratégias

struct CrossStrategy {
    with_top: bool,
    base_rotation: f32,
}

impl ShapeStrategy for CrossStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let (t, l, g) = (d.thickness, d.length, d.gap);
        let mut v = Vec::with_capacity(4);
        if l <= 0.0 {
            return v;
        }
        if d.arms.right {
            v.push(Shape::Rect {
                x: g,
                y: -t / 2.0,
                w: l,
                h: t,
            });
        }
        if d.arms.left {
            v.push(Shape::Rect {
                x: -g - l,
                y: -t / 2.0,
                w: l,
                h: t,
            });
        }
        if d.arms.top && self.with_top {
            v.push(Shape::Rect {
                x: -t / 2.0,
                y: -g - l,
                w: t,
                h: l,
            });
        }
        if d.arms.bottom {
            v.push(Shape::Rect {
                x: -t / 2.0,
                y: g,
                w: t,
                h: l,
            });
        }
        v
    }

    fn base_rotation(&self) -> f32 {
        self.base_rotation
    }
}

struct DotStrategy;

impl ShapeStrategy for DotStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        vec![d.dot_shape()]
    }
}

struct RingStrategy;

impl ShapeStrategy for RingStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        vec![Shape::Ring { radius: d.radius }]
    }
}

struct ChevronStrategy;

impl ShapeStrategy for ChevronStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let (l, g) = (d.length.max(1.0), d.gap);
        vec![Shape::Polyline {
            points: vec![
                Point::new(-l, g + l * 0.75),
                Point::new(0.0, g),
                Point::new(l, g + l * 0.75),
            ],
            closed: false,
        }]
    }
}

/// Polígono regular fechado de `sides` lados, com o primeiro vértice
/// no ângulo `start_deg` (0° = direita, 90° = baixo).
struct PolygonStrategy {
    sides: u32,
    start_deg: f32,
}

impl ShapeStrategy for PolygonStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let points = (0..self.sides)
            .map(|i| {
                let a = (self.start_deg + 360.0 * i as f32 / self.sides as f32).to_radians();
                Point::new(d.radius * a.cos(), d.radius * a.sin())
            })
            .collect();
        vec![Shape::Polyline {
            points,
            closed: true,
        }]
    }
}

struct SquareStrategy;

impl ShapeStrategy for SquareStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let r = d.radius;
        vec![Shape::Polyline {
            points: vec![
                Point::new(-r, -r),
                Point::new(r, -r),
                Point::new(r, r),
                Point::new(-r, r),
            ],
            closed: true,
        }]
    }
}

struct BracketsStrategy;

impl ShapeStrategy for BracketsStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let r = d.radius;
        let l = d.length.clamp(1.0, r);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .map(|(sx, sy): (f32, f32)| Shape::Polyline {
                points: vec![
                    Point::new(sx * r, sy * (r - l)),
                    Point::new(sx * r, sy * r),
                    Point::new(sx * (r - l), sy * r),
                ],
                closed: false,
            })
            .collect()
    }
}

/// Imagem: não há formas vetoriais, o adaptador de renderização desenha o PNG.
struct ImageStrategy;

impl ShapeStrategy for ImageStrategy {
    fn shapes(&self, _: &Dimensions) -> Vec<Shape> {
        Vec::new()
    }
}

/// Fábrica: estilo → estratégia.
pub fn strategy_for(style: CrosshairStyle) -> Box<dyn ShapeStrategy> {
    use CrosshairStyle as S;
    match style {
        S::Cross => Box::new(CrossStrategy {
            with_top: true,
            base_rotation: 0.0,
        }),
        S::T => Box::new(CrossStrategy {
            with_top: false,
            base_rotation: 0.0,
        }),
        S::X => Box::new(CrossStrategy {
            with_top: true,
            base_rotation: 45.0,
        }),
        S::Dot => Box::new(DotStrategy),
        S::Circle => Box::new(RingStrategy),
        S::Chevron => Box::new(ChevronStrategy),
        S::Triangle => Box::new(PolygonStrategy {
            sides: 3,
            start_deg: -90.0,
        }),
        S::Square => Box::new(SquareStrategy),
        S::Diamond => Box::new(PolygonStrategy {
            sides: 4,
            start_deg: -90.0,
        }),
        S::Brackets => Box::new(BracketsStrategy),
        S::Image => Box::new(ImageStrategy),
    }
}

// ------------------------------------------------------------------ geometria

/// Resultado final, pronto para qualquer adaptador de renderização.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub shapes: Vec<Shape>,
    /// Espessura do traço para formas não preenchidas.
    pub stroke_width: f32,
    /// Rotação total em graus (usuário + estilo).
    pub rotation_deg: f32,
    /// Deslocamento de meio pixel para manter linhas ímpares nítidas sem
    /// suavização (0.0 ou 0.5).
    pub pixel_snap: f32,
    /// Raio que envolve todo o desenho, incluindo traço e contorno.
    pub extent: f32,
}

impl Geometry {
    pub fn build(c: &Crosshair) -> Self {
        let d = Dimensions::from(c);
        let strategy = strategy_for(c.style);
        let mut shapes = strategy.shapes(&d);

        if c.center_dot && c.style.uses(crate::Param::CenterDot) {
            shapes.push(d.dot_shape());
        }

        let rotation_deg = (c.rotation + strategy.base_rotation()).rem_euclid(360.0);
        let axis_aligned = rotation_deg % 90.0 == 0.0;
        let odd_width = (d.thickness.round() as i32) % 2 == 1;
        let pixel_snap = if !c.antialias && axis_aligned && odd_width {
            0.5
        } else {
            0.0
        };

        let outline = if c.outline.enabled {
            c.outline.thickness
        } else {
            0.0
        };
        let reach = shapes.iter().map(Shape::reach).fold(0.0, f32::max);
        let extent = reach + d.thickness + outline * 2.0 + 1.0;

        Self {
            shapes,
            stroke_width: d.thickness,
            rotation_deg,
            pixel_snap,
            extent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Crosshair;

    #[test]
    fn classic_cross_has_four_arms() {
        let g = Geometry::build(&Crosshair::default());
        assert_eq!(g.shapes.len(), 4);
    }

    #[test]
    fn t_style_has_no_top_arm() {
        let c = Crosshair {
            style: CrosshairStyle::T,
            ..Default::default()
        };
        let g = Geometry::build(&c);
        assert_eq!(g.shapes.len(), 3);
        let has_top = g
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rect { y, h, .. } if y + h <= 0.0));
        assert!(!has_top);
    }

    #[test]
    fn x_style_is_rotated_45_degrees() {
        let c = Crosshair {
            style: CrosshairStyle::X,
            rotation: 10.0,
            ..Default::default()
        };
        assert_eq!(Geometry::build(&c).rotation_deg, 55.0);
    }

    #[test]
    fn center_dot_adds_a_shape() {
        let c = Crosshair {
            center_dot: true,
            ..Default::default()
        };
        assert_eq!(Geometry::build(&c).shapes.len(), 5);
    }

    #[test]
    fn disabled_arms_are_skipped() {
        let mut c = Crosshair::default();
        c.arms.left = false;
        c.arms.right = false;
        assert_eq!(Geometry::build(&c).shapes.len(), 2);
    }

    #[test]
    fn odd_thickness_without_antialias_snaps_to_pixel_center() {
        let c = Crosshair {
            thickness: 1.0,
            ..Default::default()
        };
        assert_eq!(Geometry::build(&c).pixel_snap, 0.5);
        let c = Crosshair {
            thickness: 2.0,
            ..Default::default()
        };
        assert_eq!(Geometry::build(&c).pixel_snap, 0.0);
    }

    #[test]
    fn extent_grows_with_scale() {
        let small = Geometry::build(&Crosshair::default()).extent;
        let big = Geometry::build(&Crosshair {
            scale: 3.0,
            ..Default::default()
        })
        .extent;
        assert!(big > small * 2.0);
    }

    #[test]
    fn every_style_builds() {
        for style in CrosshairStyle::ALL {
            let g = Geometry::build(&Crosshair {
                style,
                ..Default::default()
            });
            assert!(g.extent.is_finite());
        }
    }
}
