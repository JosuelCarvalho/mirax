/// Formato base da mira.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CrosshairStyle {
    Cross,
    T,
    X,
    Dot,
    Circle,
    Chevron,
    Triangle,
    Square,
    Diamond,
    Brackets,
    /// Anel dividido em arcos com espaço angular entre eles.
    Segmented,
    /// Pontos distribuídos em círculo em volta do centro.
    Scatter,
    Image,
}

/// Parâmetros editáveis da mira. Usado para saber quais controles fazem
/// sentido para cada estilo (a interface só mostra o que é relevante).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Param {
    Thickness,
    Length,
    Gap,
    Radius,
    Arms,
    /// Quantidade de arcos / pontos.
    Count,
    /// Espaço angular entre os arcos.
    SegmentGap,
    /// Efeito de pulso (respiração).
    Pulse,
    CenterDot,
    DotSize,
    Outline,
    Color,
    Image,
}

impl CrosshairStyle {
    pub const ALL: [Self; 13] = [
        Self::Cross,
        Self::T,
        Self::X,
        Self::Dot,
        Self::Circle,
        Self::Chevron,
        Self::Triangle,
        Self::Square,
        Self::Diamond,
        Self::Brackets,
        Self::Segmented,
        Self::Scatter,
        Self::Image,
    ];

    /// Identificador estável (usado na persistência e nos códigos de compartilhamento).
    pub fn id(self) -> &'static str {
        match self {
            Self::Cross => "cross",
            Self::T => "t",
            Self::X => "x",
            Self::Dot => "dot",
            Self::Circle => "circle",
            Self::Chevron => "chevron",
            Self::Triangle => "triangle",
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Brackets => "brackets",
            Self::Segmented => "segmented",
            Self::Scatter => "scatter",
            Self::Image => "image",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Nome exibido ao usuário.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cross => "Cruz clássica",
            Self::T => "T",
            Self::X => "X",
            Self::Dot => "Ponto",
            Self::Circle => "Círculo",
            Self::Chevron => "Chevron (^)",
            Self::Triangle => "Triângulo",
            Self::Square => "Quadrado",
            Self::Diamond => "Losango",
            Self::Brackets => "Colchetes",
            Self::Segmented => "Círculo segmentado",
            Self::Scatter => "Pontos de dispersão",
            Self::Image => "Imagem (PNG)",
        }
    }

    /// O estilo usa este parâmetro?
    pub fn uses(self, param: Param) -> bool {
        use CrosshairStyle as S;
        use Param as P;
        match param {
            P::Thickness => !matches!(self, S::Dot | S::Scatter | S::Image),
            P::CenterDot => !matches!(self, S::Dot | S::Image),
            P::Outline | P::Color => !matches!(self, S::Image),
            P::Length => matches!(self, S::Cross | S::T | S::X | S::Chevron | S::Brackets),
            P::Gap => matches!(self, S::Cross | S::T | S::X | S::Chevron),
            P::Radius => matches!(
                self,
                S::Circle
                    | S::Triangle
                    | S::Square
                    | S::Diamond
                    | S::Brackets
                    | S::Segmented
                    | S::Scatter
            ),
            P::Count => matches!(self, S::Segmented | S::Scatter),
            P::SegmentGap => matches!(self, S::Segmented),
            P::Pulse => !matches!(self, S::Dot | S::Image),
            P::Arms => matches!(self, S::Cross | S::X),
            P::DotSize => matches!(self, S::Dot | S::Scatter),
            P::Image => matches!(self, S::Image),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_roundtrip_for_all_styles() {
        for s in CrosshairStyle::ALL {
            assert_eq!(CrosshairStyle::from_id(s.id()), Some(s));
        }
    }

    #[test]
    fn dot_uses_color_but_not_thickness() {
        assert!(CrosshairStyle::Dot.uses(Param::Color));
        assert!(CrosshairStyle::Dot.uses(Param::Outline));
        assert!(!CrosshairStyle::Dot.uses(Param::Thickness));
    }

    #[test]
    fn new_styles_use_their_own_params() {
        use CrosshairStyle as S;
        assert!(S::Segmented.uses(Param::Count) && S::Segmented.uses(Param::SegmentGap));
        assert!(S::Scatter.uses(Param::Count) && !S::Scatter.uses(Param::SegmentGap));
        assert!(S::Scatter.uses(Param::DotSize) && !S::Scatter.uses(Param::Thickness));
        assert!(S::Segmented.uses(Param::Pulse) && !S::Dot.uses(Param::Pulse));
        assert!(!S::Cross.uses(Param::Count));
    }

    #[test]
    fn image_uses_only_image_params() {
        assert!(CrosshairStyle::Image.uses(Param::Image));
        assert!(!CrosshairStyle::Image.uses(Param::Color));
    }
}
