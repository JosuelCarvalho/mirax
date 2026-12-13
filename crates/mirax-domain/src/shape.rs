/// Ponto em coordenadas locais da mira (origem = centro, y para baixo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Primitiva vetorial, independente de qualquer biblioteca gráfica.
/// Os adaptadores de renderização traduzem estas formas em pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Retângulo preenchido.
    Rect { x: f32, y: f32, w: f32, h: f32 },
    /// Círculo preenchido centrado na origem.
    Disc { radius: f32 },
    /// Círculo preenchido com centro em `(x, y)`.
    DiscAt { x: f32, y: f32, radius: f32 },
    /// Circunferência (traço) centrada na origem.
    Ring { radius: f32 },
    /// Linha poligonal (traço).
    Polyline { points: Vec<Point>, closed: bool },
}

impl Shape {
    /// `true` = preenchido; `false` = traço com a espessura da mira.
    pub fn is_filled(&self) -> bool {
        matches!(
            self,
            Self::Rect { .. } | Self::Disc { .. } | Self::DiscAt { .. }
        )
    }

    /// Maior distância de um ponto da forma até a origem.
    pub fn reach(&self) -> f32 {
        match self {
            Self::Rect { x, y, w, h } => {
                let fx = x.abs().max((x + w).abs());
                let fy = y.abs().max((y + h).abs());
                (fx * fx + fy * fy).sqrt()
            }
            Self::DiscAt { x, y, radius } => (x * x + y * y).sqrt() + radius,
            Self::Disc { radius } | Self::Ring { radius } => *radius,
            Self::Polyline { points, .. } => points
                .iter()
                .map(|p| (p.x * p.x + p.y * p.y).sqrt())
                .fold(0.0, f32::max),
        }
    }
}
