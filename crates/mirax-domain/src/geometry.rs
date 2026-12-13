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
    /// Quantidade de arcos / pontos.
    pub count: u32,
    /// Espaço angular entre arcos, em graus.
    pub segment_gap: f32,
    /// Medidas arredondadas para a grade de pixels (sem suavização).
    pub snap: bool,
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
            count: c.count,
            segment_gap: c.segment_gap,
            snap: false,
        }
    }

    /// Afasta a mira do centro: braços ganham espaço central e as formas
    /// com raio, raio. Único ponto onde uma expansão (pulso ou qualquer
    /// outra fonte) entra na geometria. Sem suavização o valor é
    /// arredondado, para a mira continuar simétrica na grade de pixels.
    fn expanded(mut self, expansion: f32) -> Self {
        if !expansion.is_finite() || expansion == 0.0 {
            return self;
        }
        let e = if self.snap {
            expansion.round()
        } else {
            expansion
        };
        self.gap += e;
        self.radius = (self.radius + e).max(0.0);
        self
    }

    /// Medidas em pixels inteiros para estilos feitos de retângulos
    /// desenhados sem suavização. Com valores fracionários (escala ≠ 1),
    /// cada borda cairia num ponto diferente da grade de pixels e os braços
    /// sairiam com tamanhos e distâncias diferentes de cada lado.
    ///
    /// - Espessura e comprimento são arredondados (mínimo 1 px se > 0).
    /// - O gap é arredondado no espaço livre além da metade da espessura,
    ///   então as bordas dos braços sempre caem em bordas de pixel, seja a
    ///   espessura par (centro entre pixels) ou ímpar (centro num pixel).
    /// - O ponto central fica com a mesma paridade da espessura, para ser
    ///   centrado no mesmo ponto que os braços.
    ///
    /// Medidas já inteiras e coerentes (o caso de escala 1) não mudam.
    fn snapped(c: &Crosshair) -> Self {
        let raw = Self::from(c);
        let s = c.scale;
        let px = |v: f32| if v > 0.0 { v.round().max(1.0) } else { 0.0 };
        let thickness = px(raw.thickness);
        let free = ((c.gap - c.thickness / 2.0) * s).round();
        let mut dot = px(raw.dot).max(1.0);
        if !matches!(c.style, CrosshairStyle::Dot | CrosshairStyle::Scatter)
            && dot % 2.0 != thickness % 2.0
        {
            dot += 1.0;
        }
        Self {
            thickness,
            length: px(raw.length),
            gap: thickness / 2.0 + free,
            dot,
            snap: true,
            ..raw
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

/// Anel dividido em `count` arcos. Os espaços ficam centrados nos ângulos
/// `-90° + i·(360°/count)` (o primeiro, no topo), então a mira é simétrica
/// em relação ao eixo vertical. A rotação da mira gira o conjunto.
struct SegmentedStrategy;

impl ShapeStrategy for SegmentedStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        let r = d.radius;
        if r <= 0.0 || d.count == 0 {
            return Vec::new();
        }
        let n = d.count as f32;
        let slot = 360.0 / n;
        // Os arcos nunca somem por completo, mesmo com espaço máximo.
        let gap = d.segment_gap.clamp(0.0, slot * 0.9);
        // A ponta do traço é quadrada e avança meia espessura além do arco:
        // recuar essa folga faz o espaço visível ser o pedido.
        let trim = (d.thickness / 2.0 / r).to_degrees();
        let sweep = (slot - gap - 2.0 * trim).max(1.0);
        let steps = ((sweep.to_radians() * r / 1.5).ceil() as usize).clamp(2, 180);
        (0..d.count)
            .map(|i| {
                let center = -90.0 + slot * (i as f32 + 0.5);
                let points = (0..=steps)
                    .map(|k| {
                        let a = (center + sweep * (k as f32 / steps as f32 - 0.5)).to_radians();
                        Point::new(r * a.cos(), r * a.sin())
                    })
                    .collect();
                Shape::Polyline {
                    points,
                    closed: false,
                }
            })
            .collect()
    }
}

/// `count` pontos em círculo de raio `radius`, o primeiro no topo.
/// Sem suavização, as posições caem em pixels inteiros.
struct ScatterStrategy;

impl ShapeStrategy for ScatterStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape> {
        (0..d.count)
            .map(|i| {
                let a = (-90.0 + 360.0 * i as f32 / d.count as f32).to_radians();
                let (mut x, mut y) = (d.radius * a.cos(), d.radius * a.sin());
                if d.snap {
                    // O arredondamento prévio absorve o ruído de ponto
                    // flutuante em empates (ex.: 4,4999997 vs 4,5000001),
                    // que de outro modo quebraria a simetria.
                    let snap = |v: f32| ((v * 1000.0).round() / 1000.0).round();
                    (x, y) = (snap(x), snap(y));
                }
                if d.round_dot {
                    Shape::DiscAt {
                        x,
                        y,
                        radius: d.dot / 2.0,
                    }
                } else {
                    Shape::Rect {
                        x: x - d.dot / 2.0,
                        y: y - d.dot / 2.0,
                        w: d.dot,
                        h: d.dot,
                    }
                }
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
        S::Segmented => Box::new(SegmentedStrategy),
        S::Scatter => Box::new(ScatterStrategy),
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
    /// Espessura do contorno em pixels (0 = sem contorno).
    pub outline_width: f32,
    /// Raio que envolve todo o desenho, incluindo traço e contorno.
    pub extent: f32,
}

impl Geometry {
    pub fn build(c: &Crosshair) -> Self {
        Self::build_expanded(c, 0.0)
    }

    /// Como [`Geometry::build`], com a mira afastada do centro em
    /// `expansion` pixels reais (já com a escala; ver [`crate::pulse`]).
    pub fn build_expanded(c: &Crosshair, expansion: f32) -> Self {
        let strategy = strategy_for(c.style);
        // Sem suavização, a expansão cai em pixels inteiros: um raio ou gap
        // fracionário põe a borda exatamente no centro de um pixel, e o
        // rasterizador desempata para um lado só (mira assimétrica).
        let expansion = if !c.antialias && expansion.is_finite() {
            expansion.round()
        } else {
            expansion
        };
        let rotation_deg = (c.rotation + strategy.base_rotation()).rem_euclid(360.0);
        let axis_aligned = rotation_deg % 90.0 == 0.0;
        let pixel_aligned = !c.antialias && axis_aligned;
        // Só estilos feitos de retângulos têm medidas forçadas para a grade.
        let rect_based = matches!(
            c.style,
            CrosshairStyle::Cross
                | CrosshairStyle::T
                | CrosshairStyle::Dot
                | CrosshairStyle::Scatter
        );
        let snap = pixel_aligned && rect_based;

        let d = if snap {
            Dimensions::snapped(c)
        } else {
            Dimensions::from(c)
        }
        .expanded(expansion);
        let mut shapes = strategy.shapes(&d);

        if c.center_dot && c.style.uses(crate::Param::CenterDot) {
            shapes.push(d.dot_shape());
        }

        // Largura que define onde fica o centro: a do ponto no estilo
        // `Dot` (que não usa espessura), a do traço nos demais.
        let width = if matches!(c.style, CrosshairStyle::Dot | CrosshairStyle::Scatter) {
            d.dot
        } else {
            d.thickness
        };
        let odd_width = (width.round() as i32) % 2 == 1;
        let pixel_snap = if pixel_aligned && odd_width { 0.5 } else { 0.0 };

        let outline_width = match (c.outline.enabled, snap) {
            (false, _) => 0.0,
            // Contorno inteiro: as bordas continuam na grade de pixels.
            (true, true) => c.outline.thickness.round().max(1.0),
            (true, false) => c.outline.thickness,
        };
        let reach = shapes.iter().map(Shape::reach).fold(0.0, f32::max);
        let extent = reach + d.thickness + outline_width * 2.0 + 1.0;

        Self {
            shapes,
            stroke_width: d.thickness,
            rotation_deg,
            pixel_snap,
            outline_width,
            extent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{limits, Crosshair};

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
    fn fractional_scale_snaps_cross_to_whole_pixels() {
        // 2 px de espessura, 1 px de espaço livre, braço de 2 px, escala 1,125
        // (mira de 1080p numa tela de 960 px).
        let c = Crosshair {
            thickness: 2.0,
            gap: 2.0,
            length: 2.0,
            scale: 1.125,
            center_dot: true,
            dot_size: 3.0,
            antialias: false,
            ..Default::default()
        };
        let g = Geometry::build(&c);
        assert_eq!(g.stroke_width, 2.0);
        assert_eq!(g.pixel_snap, 0.0);
        assert_eq!(
            g.shapes[0],
            Shape::Rect {
                x: 2.0,
                y: -1.0,
                w: 2.0,
                h: 2.0
            }
        );
        // Ponto com a mesma paridade da espessura (3,375 → 3 → 4).
        assert_eq!(
            g.shapes[4],
            Shape::Rect {
                x: -2.0,
                y: -2.0,
                w: 4.0,
                h: 4.0
            }
        );
    }

    #[test]
    fn whole_pixel_cross_is_unchanged() {
        let c = Crosshair {
            antialias: false,
            ..Default::default()
        };
        let snapped = Geometry::build(&c);
        let smooth = Geometry::build(&Crosshair {
            antialias: true,
            ..c
        });
        assert_eq!(snapped.shapes, smooth.shapes);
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

    fn polyline_points(g: &Geometry) -> Vec<Point> {
        g.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Polyline { points, .. } => Some(points.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    fn has_point(points: &[Point], x: f32, y: f32) -> bool {
        points
            .iter()
            .any(|p| (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3)
    }

    fn segmented(count: u32, gap: f32) -> Crosshair {
        Crosshair {
            style: CrosshairStyle::Segmented,
            count,
            segment_gap: gap,
            radius: 12.0,
            thickness: 2.0,
            center_dot: false,
            ..Default::default()
        }
    }

    #[test]
    fn segmented_makes_one_arc_per_count() {
        for n in *limits::COUNT.start()..=*limits::COUNT.end() {
            let g = Geometry::build(&segmented(n, 20.0));
            assert_eq!(g.shapes.len(), n as usize);
            assert!(g.extent.is_finite() && g.extent > 12.0);
        }
    }

    #[test]
    fn segmented_arcs_lie_on_the_radius_and_respect_the_gap() {
        // 4 arcos de 90°, espaço de 30°, espessura 2, raio 12.
        let g = Geometry::build(&segmented(4, 30.0));
        for p in polyline_points(&g) {
            assert!(((p.x * p.x + p.y * p.y).sqrt() - 12.0).abs() < 1e-3);
        }
        // O espaço do topo (-90°) fica vazio: nenhum ponto perto de (0, -r).
        let near_top = polyline_points(&g)
            .into_iter()
            .any(|p| p.y < 0.0 && p.x.abs() < 12.0 * (15.0_f32).to_radians().sin() - 1.0);
        assert!(!near_top);
        // Pontas recuadas pela folga do traço: distância angular entre
        // arcos vizinhos (pontas incluídas) = espaço + 2 * trim.
        let trim = (1.0_f32 / 12.0).to_degrees();
        let first = match &g.shapes[0] {
            Shape::Polyline { points, .. } => points.clone(),
            _ => unreachable!(),
        };
        let a = |p: Point| p.y.atan2(p.x).to_degrees();
        let start = a(first[0]);
        let end = a(*first.last().unwrap());
        assert!((end - start - (90.0 - 30.0 - 2.0 * trim)).abs() < 0.1);
    }

    #[test]
    fn segmented_is_mirror_symmetric_at_any_scale() {
        for scale in [1.0, 1.125, 2.7] {
            for n in [2, 3, 5, 8, 12] {
                let g = Geometry::build(&Crosshair {
                    scale,
                    ..segmented(n, 17.0)
                });
                let pts = polyline_points(&g);
                for p in &pts {
                    assert!(has_point(&pts, -p.x, p.y), "n={n} scale={scale}");
                }
            }
        }
    }

    #[test]
    fn segmented_gap_is_limited_so_arcs_never_vanish() {
        let g = Geometry::build(&segmented(12, 60.0));
        assert_eq!(g.shapes.len(), 12);
        assert!(polyline_points(&g).iter().all(|p| p.x.is_finite()));
    }

    #[test]
    fn segmented_rotation_is_the_start_angle() {
        let c = Crosshair {
            rotation: 33.0,
            ..segmented(4, 20.0)
        };
        assert_eq!(Geometry::build(&c).rotation_deg, 33.0);
    }

    fn scatter(count: u32, antialias: bool) -> Crosshair {
        Crosshair {
            style: CrosshairStyle::Scatter,
            count,
            radius: 8.0,
            dot_size: 3.0,
            antialias,
            ..Default::default()
        }
    }

    #[test]
    fn scatter_places_count_dots_on_the_circle_first_at_top() {
        let g = Geometry::build(&scatter(6, true));
        assert_eq!(g.shapes.len(), 6);
        match &g.shapes[0] {
            Shape::DiscAt { x, y, radius } => {
                assert!(x.abs() < 1e-4);
                assert!((y + 8.0).abs() < 1e-4);
                assert_eq!(*radius, 1.5);
            }
            other => panic!("esperava ponto, veio {other:?}"),
        }
        for s in &g.shapes {
            if let Shape::DiscAt { x, y, .. } = s {
                assert!(((x * x + y * y).sqrt() - 8.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn scatter_center_dot_adds_one_shape() {
        let c = Crosshair {
            center_dot: true,
            ..scatter(4, true)
        };
        assert_eq!(Geometry::build(&c).shapes.len(), 5);
    }

    fn centers(g: &Geometry) -> Vec<(f32, f32)> {
        g.shapes
            .iter()
            .map(|s| match s {
                Shape::Rect { x, y, w, h } => (x + w / 2.0, y + h / 2.0),
                Shape::DiscAt { x, y, .. } => (*x, *y),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn scatter_without_antialias_snaps_symmetrically_with_fractional_scale() {
        for scale in [1.0, 1.125, 1.3, 2.7] {
            for n in [2, 4, 6, 8] {
                let c = Crosshair {
                    scale,
                    center_dot: true,
                    ..scatter(n, false)
                };
                let g = Geometry::build(&c);
                let pts = centers(&g);
                // Espelho em x (sempre simétrico), com posições inteiras.
                for &(x, y) in &pts {
                    assert!(x.fract() == 0.0 || (x.abs() - x.abs().floor() - 0.5).abs() < 1e-6);
                    assert!(
                        pts.iter()
                            .any(|&(px, py)| (px + x).abs() < 1e-4 && (py - y).abs() < 1e-4),
                        "n={n} scale={scale}"
                    );
                }
                // Todos os pontos têm o mesmo tamanho inteiro.
                let sizes: Vec<_> = g
                    .shapes
                    .iter()
                    .map(|s| match s {
                        Shape::Rect { w, h, .. } => (*w, *h),
                        _ => unreachable!(),
                    })
                    .collect();
                assert!(sizes
                    .iter()
                    .all(|&(w, h)| w == h && w.fract() == 0.0 && w == sizes[0].0));
                // Borda de cada ponto na grade (considerando o deslocamento de meio pixel).
                for s in &g.shapes {
                    if let Shape::Rect { x, y, .. } = s {
                        assert_eq!((x + g.pixel_snap).fract(), 0.0);
                        assert_eq!((y + g.pixel_snap).fract(), 0.0);
                    }
                }
            }
        }
    }

    #[test]
    fn scatter_odd_dot_size_snaps_to_pixel_center() {
        let g = Geometry::build(&scatter(4, false));
        assert_eq!(g.pixel_snap, 0.5);
        let g = Geometry::build(&Crosshair {
            dot_size: 4.0,
            ..scatter(4, false)
        });
        assert_eq!(g.pixel_snap, 0.0);
    }

    #[test]
    fn expansion_moves_arms_and_radius_outward() {
        let base = Geometry::build(&Crosshair::default());
        let out = Geometry::build_expanded(&Crosshair::default(), 2.0);
        match (&base.shapes[0], &out.shapes[0]) {
            (Shape::Rect { x: a, .. }, Shape::Rect { x: b, .. }) => assert_eq!(b - a, 2.0),
            _ => unreachable!(),
        }
        let ring = Crosshair {
            style: CrosshairStyle::Circle,
            antialias: true,
            ..Default::default()
        };
        assert_eq!(
            Geometry::build_expanded(&ring, 2.5).shapes[0],
            Shape::Ring { radius: 12.5 }
        );
        // Sem suavização a expansão vira pixels inteiros (simetria).
        let hard = Crosshair {
            antialias: false,
            ..ring
        };
        assert_eq!(
            Geometry::build_expanded(&hard, 2.4).shapes[0],
            Shape::Ring { radius: 12.0 }
        );
        assert!(out.extent > base.extent);
    }

    #[test]
    fn expansion_grows_the_radius_of_round_shapes_exactly() {
        use CrosshairStyle as S;
        let ring = |style, scale| Crosshair {
            style,
            scale,
            radius: 10.0,
            antialias: true,
            ..Default::default()
        };
        for style in [S::Circle, S::Triangle, S::Square, S::Diamond, S::Brackets] {
            let base = Geometry::build(&ring(style, 1.0));
            let out = Geometry::build_expanded(&ring(style, 1.0), 6.0);
            // O alcance cresce a expansão inteira (até 6 * raiz de 2 nas
            // formas de canto, cujo alcance é a diagonal).
            let grown = out.extent - base.extent;
            assert!(
                (6.0 - 1e-3..=6.0 * 2f32.sqrt() + 1e-3).contains(&grown),
                "{style:?}: {} -> {}",
                base.extent,
                out.extent
            );
        }
        // Com escala fracionária o raio em pixels cresce exatamente 6.
        let c = ring(S::Circle, 1.125);
        let (Shape::Ring { radius: a }, Shape::Ring { radius: b }) = (
            Geometry::build(&c).shapes[0].clone(),
            Geometry::build_expanded(&c, 6.0).shapes[0].clone(),
        ) else {
            unreachable!()
        };
        assert!((b - a - 6.0).abs() < 1e-4);
    }

    #[test]
    fn dot_and_image_ignore_the_expansion_of_the_radius() {
        for style in [CrosshairStyle::Dot, CrosshairStyle::Image] {
            let c = Crosshair {
                style,
                ..Default::default()
            };
            assert_eq!(
                Geometry::build_expanded(&c, 5.0).shapes.len(),
                Geometry::build(&c).shapes.len()
            );
        }
    }

    #[test]
    fn expansion_zero_or_invalid_changes_nothing() {
        let c = Crosshair::default();
        let base = Geometry::build(&c);
        assert_eq!(Geometry::build_expanded(&c, 0.0), base);
        assert_eq!(Geometry::build_expanded(&c, f32::NAN), base);
    }

    #[test]
    fn expansion_without_antialias_keeps_the_cross_symmetric() {
        let c = Crosshair {
            scale: 1.125,
            antialias: false,
            ..Default::default()
        };
        for e in [0.4, 0.5, 1.3, 2.6] {
            let g = Geometry::build_expanded(&c, e);
            let (r, l) = match (&g.shapes[0], &g.shapes[1]) {
                (Shape::Rect { x: r, w, .. }, Shape::Rect { x: l, w: w2, .. }) => {
                    assert_eq!(w, w2);
                    (*r, *l + *w2)
                }
                _ => unreachable!(),
            };
            assert_eq!(r, -l, "e={e}");
            assert_eq!(r.fract(), 0.0);
        }
    }

    #[test]
    fn every_new_style_survives_expansion_and_extremes() {
        use crate::pulse::Pulse;
        for style in [CrosshairStyle::Segmented, CrosshairStyle::Scatter] {
            for antialias in [false, true] {
                let c = Crosshair {
                    style,
                    antialias,
                    count: 12,
                    radius: 2.0,
                    scale: 0.25,
                    center_dot: true,
                    pulse: Pulse {
                        enabled: true,
                        ..Default::default()
                    },
                    ..Default::default()
                }
                .sanitized();
                assert!(Geometry::build_expanded(&c, 20.0).extent.is_finite());
            }
        }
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
