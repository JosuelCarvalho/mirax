//! Enquadramento do cenário atrás da mira na prévia: escala inicial,
//! arrastar (pan), aproximar (zoom) e limites. Lógica pura, sem egui —
//! tudo em pontos da interface, com o centro da prévia como origem.
//!
//! A mira fica sempre no centro (como no jogo); quem se move é o cenário.
//! O zoom do cenário (roda do mouse) é **independente** do zoom de pixels
//! da mira (1×–8× na barra): ele só aproxima o fundo, para escolher um
//! ponto de teste. O mínimo (1) é o enquadramento inicial, e o cenário
//! nunca deixa buracos nas bordas quando é maior que a prévia.

/// Largura × altura.
pub type Size = (f32, f32);

/// Limites do zoom do cenário.
pub const MIN_ZOOM: f32 = 1.0;
pub const MAX_ZOOM: f32 = 4.0;

/// Escala que **cobre** a prévia inteira (como `background-size: cover`):
/// a imagem é recortada no centro, sem faixas vazias.
pub fn cover_size(image: Size, view: Size) -> Size {
    if image.0 <= 0.0 || image.1 <= 0.0 {
        return (0.0, 0.0);
    }
    let s = (view.0 / image.0).max(view.1 / image.1);
    (image.0 * s, image.1 * s)
}

/// Escala real de uma captura de tela: 1 pixel da captura = 1 pixel da
/// tela, multiplicado pelo mesmo zoom da mira (`pixel_zoom`), convertido
/// para pontos (`pixels_per_point`). Assim o tamanho relativo mira × cena é
/// o mesmo do jogo.
pub fn true_scale_size(image: Size, pixel_zoom: f32, pixels_per_point: f32) -> Size {
    let k = pixel_zoom / pixels_per_point.max(0.01);
    (image.0 * k, image.1 * k)
}

/// Enquadramento atual: zoom do cenário e deslocamento do centro da imagem
/// em relação ao centro da prévia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneView {
    pub zoom: f32,
    pub offset: (f32, f32),
}

impl Default for SceneView {
    fn default() -> Self {
        Self {
            zoom: MIN_ZOOM,
            offset: (0.0, 0.0),
        }
    }
}

impl SceneView {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Tamanho da imagem na tela com o zoom do cenário.
    pub fn scaled(&self, base: Size) -> Size {
        (base.0 * self.zoom, base.1 * self.zoom)
    }

    /// Arrasta o cenário (o fundo acompanha o mouse).
    pub fn drag(&mut self, delta: (f32, f32), base: Size, view: Size) {
        self.offset.0 += delta.0;
        self.offset.1 += delta.1;
        self.clamp(base, view);
    }

    /// Multiplica o zoom por `factor`, mantendo parado o ponto do cenário
    /// sob o cursor (`cursor` relativo ao centro da prévia).
    pub fn zoom_at(&mut self, factor: f32, cursor: (f32, f32), base: Size, view: Size) {
        let new_zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let k = new_zoom / self.zoom;
        self.offset.0 = cursor.0 - (cursor.0 - self.offset.0) * k;
        self.offset.1 = cursor.1 - (cursor.1 - self.offset.1) * k;
        self.zoom = new_zoom;
        self.clamp(base, view);
    }

    /// Mantém a imagem cobrindo a prévia: no máximo até a borda. Num eixo
    /// em que a imagem é menor que a prévia, ela fica centralizada.
    pub fn clamp(&mut self, base: Size, view: Size) {
        self.zoom = self.zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let (w, h) = self.scaled(base);
        let limit = |img: f32, v: f32| ((img - v) / 2.0).max(0.0);
        let (lx, ly) = (limit(w, view.0), limit(h, view.1));
        self.offset.0 = self.offset.0.clamp(-lx, lx);
        self.offset.1 = self.offset.1.clamp(-ly, ly);
    }

    /// Retângulo da imagem (mínimo e tamanho) relativo ao centro da prévia.
    pub fn image_rect(&self, base: Size) -> ((f32, f32), Size) {
        let (w, h) = self.scaled(base);
        ((self.offset.0 - w / 2.0, self.offset.1 - h / 2.0), (w, h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Size = (400.0, 300.0);

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn cover_fills_view_and_crops_center() {
        // 16:9 numa prévia 4:3: altura manda, sobra largura para recortar.
        let (w, h) = cover_size((1600.0, 900.0), VIEW);
        assert!(approx(h, 300.0) && approx(w, 533.333));
        // Imagem alta: largura manda.
        let (w, h) = cover_size((100.0, 400.0), VIEW);
        assert!(approx(w, 400.0) && approx(h, 1600.0));
        let ((x, y), _) = SceneView::default().image_rect((w, h));
        assert!(approx(x, -200.0) && approx(y, -800.0));
        assert_eq!(cover_size((0.0, 10.0), VIEW), (0.0, 0.0));
    }

    #[test]
    fn true_scale_matches_crosshair_zoom() {
        // 1920 px em zoom 4× numa tela com escala 2: 3840 pontos.
        assert_eq!(
            true_scale_size((1920.0, 1080.0), 4.0, 2.0),
            (3840.0, 2160.0)
        );
        assert_eq!(true_scale_size((10.0, 10.0), 1.0, 1.0), (10.0, 10.0));
    }

    #[test]
    fn drag_is_clamped_to_image_edges() {
        let base = cover_size((1600.0, 900.0), VIEW); // 533×300
        let mut v = SceneView::default();
        v.drag((1000.0, 1000.0), base, VIEW);
        // Só sobra largura: x vai até a borda, y fica centralizado.
        assert!(approx(v.offset.0, 66.666) && approx(v.offset.1, 0.0));
        v.drag((-5000.0, 0.0), base, VIEW);
        assert!(approx(v.offset.0, -66.666));
    }

    #[test]
    fn smaller_image_stays_centered() {
        let base = (100.0, 100.0);
        let mut v = SceneView::default();
        v.drag((50.0, -50.0), base, VIEW);
        assert_eq!(v.offset, (0.0, 0.0));
    }

    #[test]
    fn zoom_is_limited_and_keeps_point_under_cursor() {
        let base = cover_size((1600.0, 900.0), VIEW);
        let mut v = SceneView::default();
        v.zoom_at(2.0, (100.0, 50.0), base, VIEW);
        assert!(approx(v.zoom, 2.0));
        // O ponto sob o cursor continua sob o cursor.
        assert!(approx(v.offset.0, -100.0) && approx(v.offset.1, -50.0));

        v.zoom_at(100.0, (0.0, 0.0), base, VIEW);
        assert!(approx(v.zoom, MAX_ZOOM));
        v.zoom_at(0.001, (0.0, 0.0), base, VIEW);
        assert!(approx(v.zoom, MIN_ZOOM));
        // Voltando ao mínimo, o deslocamento cabe de novo nos limites.
        assert!(v.offset.0.abs() <= 66.67 && approx(v.offset.1, 0.0));
    }

    #[test]
    fn reset_returns_to_initial_framing() {
        let base = cover_size((1600.0, 900.0), VIEW);
        let mut v = SceneView::default();
        v.zoom_at(3.0, (10.0, 10.0), base, VIEW);
        assert!(!v.is_default());
        v.reset();
        assert!(v.is_default());
    }
}
