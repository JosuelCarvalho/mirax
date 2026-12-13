//! Adaptador de renderização baseado em `tiny-skia` (CPU, sem GPU).
//!
//! Traduz a [`Geometry`] do domínio em pixels RGBA pré-multiplicados.
//! O centro da imagem gerada corresponde ao centro da tela.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::SystemTime,
};

use mirax_application::{CrosshairRenderer, RenderedImage};
use mirax_domain::{pulse, Crosshair, CrosshairStyle, Geometry, Offset, Rgb, Shape};
use tiny_skia::{
    FillRule, FilterQuality, LineCap, LineJoin, Paint, Path as SkPath, PathBuilder, Pixmap,
    PixmapPaint, Rect, Stroke, Transform,
};

/// Lado mínimo da imagem gerada (par).
const MIN_SIZE: u32 = 16;
/// Lado máximo da imagem gerada (par).
const MAX_SIZE: u32 = 2048;

/// PNG carregado mais recentemente (estilo `Image`), para não reler o
/// arquivo a cada quadro. Também guarda falhas de decodificação, para não
/// insistir num arquivo inválido que não mudou.
struct CachedImage {
    path: String,
    mtime: Option<SystemTime>,
    pixmap: Option<Arc<Pixmap>>,
}

/// Renderizador por software usando `tiny-skia`.
pub struct TinySkiaRenderer {
    image_cache: Mutex<Option<CachedImage>>,
}

impl TinySkiaRenderer {
    pub fn new() -> Self {
        Self {
            image_cache: Mutex::new(None),
        }
    }

    /// Carrega (ou reaproveita do cache) o PNG indicado.
    fn load_image(&self, path: &str) -> Option<Arc<Pixmap>> {
        // Arquivo ausente: nada a desenhar (e nada a guardar no cache).
        let mtime = std::fs::metadata(Path::new(path)).ok()?.modified().ok();

        let mut cache = self.image_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = cache.as_ref() {
            if c.path == path && c.mtime == mtime && mtime.is_some() {
                return c.pixmap.clone();
            }
        }

        let pixmap = Pixmap::load_png(path).ok().map(Arc::new);
        *cache = Some(CachedImage {
            path: path.to_owned(),
            mtime,
            pixmap: pixmap.clone(),
        });
        pixmap
    }

    fn render_image(&self, c: &Crosshair) -> RenderedImage {
        let Some(img) = c.image_path.as_deref().and_then(|p| self.load_image(p)) else {
            return RenderedImage::empty(MIN_SIZE);
        };

        let (w, h) = (img.width() as f32, img.height() as f32);
        let scale = if c.scale.is_finite() && c.scale > 0.0 {
            c.scale
        } else {
            1.0
        };
        let extent = (w * w + h * h).sqrt() / 2.0 * scale;
        let size = image_size(extent, c.offset);
        let Some(mut out) = Pixmap::new(size, size) else {
            return RenderedImage::empty(MIN_SIZE);
        };

        let center = size as f32 / 2.0;
        let rotation = Geometry::build(c).rotation_deg;
        let transform =
            Transform::from_translate(center + c.offset.x as f32, center + c.offset.y as f32)
                .pre_rotate(rotation)
                .pre_scale(scale, scale)
                .pre_translate(-w / 2.0, -h / 2.0);

        let paint = PixmapPaint {
            opacity: clamp_opacity(c.opacity),
            quality: if c.antialias {
                FilterQuality::Bilinear
            } else {
                FilterQuality::Nearest
            },
            ..PixmapPaint::default()
        };
        out.draw_pixmap(0, 0, Pixmap::as_ref(&img), &paint, transform, None);
        into_image(out)
    }

    fn render_shapes(&self, c: &Crosshair, expansion: f32) -> RenderedImage {
        let expansion = if expansion.is_finite() {
            expansion.max(0.0)
        } else {
            0.0
        };
        let geometry = Geometry::build_expanded(c, expansion);
        // Tamanho fixo para toda a animação: cobre a expansão máxima.
        let max = expansion.max(pulse::max_expansion_px(c));
        let extent = Geometry::build_expanded(c, max).extent;
        let size = image_size(extent, c.offset);
        let Some(mut layer) = Pixmap::new(size, size) else {
            return RenderedImage::empty(MIN_SIZE);
        };

        let center = size as f32 / 2.0;
        let snap = geometry.pixel_snap;
        let transform = Transform::from_translate(
            center + c.offset.x as f32 + snap,
            center + c.offset.y as f32 + snap,
        )
        .pre_rotate(geometry.rotation_deg);

        let paths: Vec<(SkPath, bool)> = geometry
            .shapes
            .iter()
            .filter_map(|s| to_path(s).map(|p| (p, s.is_filled())))
            .collect();
        let width = geometry.stroke_width;

        // Camada opaca: o contorno sobreposto não "vaza" pela translucidez.
        if geometry.outline_width > 0.0 {
            let extra = 2.0 * geometry.outline_width;
            let paint = solid_paint(c.outline.color, c.antialias);
            for (path, filled) in &paths {
                if *filled {
                    layer.fill_path(path, &paint, FillRule::Winding, transform, None);
                    layer.stroke_path(path, &paint, &stroke(extra), transform, None);
                } else {
                    layer.stroke_path(path, &paint, &stroke(width + extra), transform, None);
                }
            }
        }

        let paint = solid_paint(c.color, c.antialias);
        for (path, filled) in &paths {
            if *filled {
                layer.fill_path(path, &paint, FillRule::Winding, transform, None);
            } else {
                layer.stroke_path(path, &paint, &stroke(width), transform, None);
            }
        }

        let opacity = clamp_opacity(c.opacity);
        if opacity >= 1.0 {
            return into_image(layer);
        }
        let Some(mut out) = Pixmap::new(size, size) else {
            return RenderedImage::empty(MIN_SIZE);
        };
        let paint = PixmapPaint {
            opacity,
            ..PixmapPaint::default()
        };
        out.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        into_image(out)
    }
}

impl Default for TinySkiaRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl CrosshairRenderer for TinySkiaRenderer {
    fn render(&self, crosshair: &Crosshair) -> RenderedImage {
        self.render_expanded(crosshair, 0.0)
    }

    fn render_expanded(&self, crosshair: &Crosshair, expansion_px: f32) -> RenderedImage {
        match crosshair.style {
            CrosshairStyle::Image => self.render_image(crosshair),
            _ => self.render_shapes(crosshair, expansion_px),
        }
    }
}

// ------------------------------------------------------------------ auxiliares

/// Lado da imagem: cobre a mira deslocada, com margem, sempre par
/// (o centro cai exatamente entre pixels) e dentro de [MIN_SIZE, MAX_SIZE].
fn image_size(extent: f32, offset: Offset) -> u32 {
    let shift = offset.x.unsigned_abs().max(offset.y.unsigned_abs()) as f32;
    let raw = (2.0 * (extent.max(0.0) + shift)).ceil();
    let raw = if raw.is_finite() && raw < MAX_SIZE as f32 {
        raw as u32
    } else {
        MAX_SIZE
    };
    let size = raw.saturating_add(4);
    let size = size + size % 2;
    size.clamp(MIN_SIZE, MAX_SIZE)
}

fn clamp_opacity(opacity: f32) -> f32 {
    if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

fn solid_paint(color: Rgb, anti_alias: bool) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, 255);
    paint.anti_alias = anti_alias;
    paint
}

fn stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Square,
        line_join: LineJoin::Miter,
        ..Stroke::default()
    }
}

/// Forma do domínio → caminho do `tiny-skia`. `None` = forma degenerada.
fn to_path(shape: &Shape) -> Option<SkPath> {
    match shape {
        Shape::Rect { x, y, w, h } => Rect::from_xywh(*x, *y, *w, *h).map(PathBuilder::from_rect),
        Shape::Disc { radius } | Shape::Ring { radius } => {
            PathBuilder::from_circle(0.0, 0.0, *radius)
        }
        Shape::DiscAt { x, y, radius } => PathBuilder::from_circle(*x, *y, *radius),
        Shape::Polyline { points, closed } => {
            let (first, rest) = points.split_first()?;
            let mut pb = PathBuilder::new();
            pb.move_to(first.x, first.y);
            for p in rest {
                pb.line_to(p.x, p.y);
            }
            if *closed {
                pb.close();
            }
            pb.finish()
        }
    }
}

fn into_image(pixmap: Pixmap) -> RenderedImage {
    let (width, height) = (pixmap.width(), pixmap.height());
    RenderedImage {
        width,
        height,
        rgba: pixmap.take(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::Outline;

    fn alpha_at(img: &RenderedImage, x: u32, y: u32) -> u8 {
        img.rgba[((y * img.width + x) * 4 + 3) as usize]
    }

    fn max_alpha(img: &RenderedImage) -> u8 {
        let (pixels, _) = img.rgba.as_chunks::<4>();
        pixels.iter().map(|p| p[3]).max().unwrap_or(0)
    }

    #[test]
    fn is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<TinySkiaRenderer>();
    }

    #[test]
    fn default_crosshair_draws_on_center_row() {
        let img = TinySkiaRenderer::new().render(&Crosshair::default());
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
        let row = img.height / 2;
        assert!((0..img.width).any(|x| alpha_at(&img, x, row) > 0));
    }

    #[test]
    fn size_is_even_and_square() {
        let r = TinySkiaRenderer::new();
        for scale in [0.25, 1.0, 1.3, 2.7, 4.0] {
            let c = Crosshair {
                scale,
                offset: Offset { x: 7, y: -3 },
                ..Default::default()
            };
            let img = r.render(&c);
            assert_eq!(img.width, img.height);
            assert_eq!(img.width % 2, 0);
            assert!((MIN_SIZE..=MAX_SIZE).contains(&img.width));
        }
    }

    #[test]
    fn offset_moves_pixels() {
        let c = Crosshair {
            offset: Offset { x: 50, y: 0 },
            ..Default::default()
        };
        let img = TinySkiaRenderer::new().render(&c);
        let center = img.width / 2;
        // Braço direito: de gap (3) a gap + length (9) à direita do centro deslocado.
        assert!(alpha_at(&img, center + 50 + 5, center) > 0);
        // No centro original da tela não há nada.
        assert_eq!(alpha_at(&img, center + 5, center), 0);
    }

    #[test]
    fn low_opacity_yields_low_alpha() {
        let c = Crosshair {
            opacity: 0.05,
            ..Default::default()
        };
        let a = max_alpha(&TinySkiaRenderer::new().render(&c));
        assert!(a > 0 && a <= 20, "alfa máximo = {a}");
    }

    #[test]
    fn image_style_with_missing_file_is_empty() {
        let r = TinySkiaRenderer::new();
        for path in [None, Some("/caminho/que/nao/existe/mira.png".to_owned())] {
            let c = Crosshair {
                style: CrosshairStyle::Image,
                image_path: path,
                ..Default::default()
            };
            let img = r.render(&c);
            assert_eq!(img, RenderedImage::empty(MIN_SIZE));
        }
    }

    #[test]
    fn image_style_with_invalid_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-png", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("invalido.png");
        std::fs::write(&path, b"isto nao e um png").unwrap();
        let c = Crosshair {
            style: CrosshairStyle::Image,
            image_path: Some(path.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let r = TinySkiaRenderer::new();
        assert_eq!(r.render(&c), RenderedImage::empty(MIN_SIZE));
        // Segunda chamada usa o cache e continua sem pânico.
        assert_eq!(r.render(&c), RenderedImage::empty(MIN_SIZE));
    }

    fn pixel(img: &RenderedImage, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        [
            img.rgba[i],
            img.rgba[i + 1],
            img.rgba[i + 2],
            img.rgba[i + 3],
        ]
    }

    /// Confere, pixel a pixel, que a mira rasterizada é simétrica em torno
    /// do seu centro: espelho esquerda/direita e, para a cruz completa,
    /// também cima/baixo e a diagonal (braços horizontais = verticais).
    fn assert_symmetric(c: &Crosshair, name: &str) {
        assert_symmetric_expanded(c, 0.0, 0, name);
    }

    /// Como [`assert_symmetric`], com a expansão (pulso ou mira dinâmica) e
    /// uma tolerância por canal (curvas suavizadas variam alguns níveis).
    fn assert_symmetric_expanded(c: &Crosshair, expansion: f32, tol: u8, name: &str) {
        let img = TinySkiaRenderer::new().render_expanded(c, expansion);
        let n = img.width;
        let geometry = Geometry::build_expanded(c, expansion);
        // Centro em coordenadas de pixel ×2 (ímpar = no meio de um pixel).
        let center2 = n as i64 + (2.0 * geometry.pixel_snap) as i64 - 1;
        let full = c.style == CrosshairStyle::Cross;
        // Com gap negativo os braços laterais passam do centro e a
        // comparação com o de baixo deixa de valer.
        let t_style = c.style == CrosshairStyle::T && c.gap >= c.thickness / 2.0;
        let mirror = |v: u32| (center2 - v as i64) as u32;
        for y in 0..n {
            for x in 0..n {
                let p = pixel(&img, x, y);
                // Fora da imagem conta como transparente.
                let at = |x: u32, y: u32| {
                    if x < n && y < n {
                        pixel(&img, x, y)
                    } else {
                        [0; 4]
                    }
                };
                let q = at(mirror(x), y);
                assert!(
                    (0..4).all(|i| p[i].abs_diff(q[i]) <= tol),
                    "{name}: esquerda/direita em ({x}, {y}): {p:?} x {q:?}"
                );
                if full {
                    assert_eq!(p, at(x, mirror(y)), "{name}: cima/baixo em ({x}, {y})");
                    assert_eq!(p, at(y, x), "{name}: diagonal em ({x}, {y})");
                }
                // No T, braço de baixo = braço direito (a metade abaixo da
                // antidiagonal é preservada pela transposição).
                if t_style && i64::from(x + y) >= center2 {
                    assert_eq!(p, at(y, x), "{name}: braço de baixo em ({x}, {y})");
                }
            }
        }
        assert!(max_alpha(&img) > 0, "{name}: nada desenhado");
    }

    #[test]
    fn cs2_pros_and_builtins_are_pixel_symmetric() {
        for pro in mirax_domain::cs2_pros() {
            let c = pro.to_crosshair();
            assert_symmetric(&c, pro.nick);
            // Também em resoluções/zoom diferentes (miniaturas, prévia).
            for scale in [0.5, 1.0, 1.25, 1.5, 2.0, 3.0, 3.375, 4.0] {
                assert_symmetric(&Crosshair { scale, ..c.clone() }, pro.nick);
            }
        }
        // Combinações sintéticas: paridades, gap negativo, ponto, contorno.
        for style in [CrosshairStyle::Cross, CrosshairStyle::T] {
            for thickness in [0.5, 1.0, 1.5, 2.0, 3.0, 4.5] {
                for gap in [-2.0, 0.0, 0.5, 1.0, 2.5, 3.0] {
                    for (scale, dot, outline) in [
                        (1.0, 3.0, 1.0),
                        (1.125, 2.0, 1.5),
                        (1.40625, 5.0, 0.5),
                        (2.7, 1.0, 2.0),
                    ] {
                        let c = Crosshair {
                            style,
                            thickness,
                            gap,
                            length: 4.0,
                            scale,
                            center_dot: true,
                            dot_size: dot,
                            outline: Outline {
                                enabled: true,
                                thickness: outline,
                                color: Rgb::BLACK,
                            },
                            antialias: false,
                            ..Default::default()
                        };
                        assert_symmetric(&c, &format!("{c:?}"));
                    }
                }
            }
        }
        for p in mirax_domain::builtin_presets() {
            let c = p.crosshair;
            let rect_based = matches!(
                c.style,
                CrosshairStyle::Cross
                    | CrosshairStyle::T
                    | CrosshairStyle::Dot
                    | CrosshairStyle::Scatter
            );
            if rect_based && !c.antialias {
                for scale in [1.0, 1.125, 1.3, 2.0, 2.7] {
                    assert_symmetric(&Crosshair { scale, ..c.clone() }, &p.name);
                }
            }
        }
    }

    #[test]
    fn scatter_without_antialias_is_pixel_symmetric_at_fractional_scales() {
        for scale in [1.0, 1.125, 1.3, 2.7] {
            for count in [2, 4, 6, 8] {
                for dot_size in [1.0, 2.0, 3.0] {
                    let c = Crosshair {
                        style: CrosshairStyle::Scatter,
                        count,
                        dot_size,
                        radius: 9.0,
                        scale,
                        center_dot: true,
                        antialias: false,
                        ..Default::default()
                    };
                    assert_symmetric(&c, &format!("{c:?}"));
                }
            }
        }
    }

    #[test]
    fn round_shapes_stay_symmetric_when_the_dynamic_crosshair_expands() {
        use CrosshairStyle as S;
        for style in [S::Circle, S::Segmented, S::Scatter, S::Square] {
            for scale in [1.0, 1.125, 1.3] {
                // Curvas (com ou sem expansão) saem do tiny-skia com pequenas
                // diferenças entre os lados: suavizadas, toleram alguns níveis;
                // sem suavização só o Pontos de dispersão (retângulos na grade)
                // é exatamente simétrico.
                for antialias in [false, true] {
                    if !antialias && style != S::Scatter {
                        continue;
                    }
                    let tol = if style == S::Scatter && !antialias {
                        0
                    } else {
                        40
                    };
                    for outline in [false, true] {
                        for e in [0.0, 0.4, 1.5, 7.3, 15.0] {
                            let mut c = Crosshair {
                                style,
                                scale,
                                antialias,
                                radius: 9.0,
                                count: 4,
                                ..Default::default()
                            };
                            c.outline.enabled = outline;
                            assert_symmetric_expanded(
                                &c,
                                e,
                                tol,
                                &format!("{style:?} e={e} {c:?}"),
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn circle_grows_with_the_expansion_and_keeps_the_size_budget() {
        let r = TinySkiaRenderer::new();
        let c = Crosshair {
            style: CrosshairStyle::Circle,
            radius: 6.0,
            antialias: true,
            ..Default::default()
        };
        let rest = r.render_expanded(&c, 0.0);
        let wide = r.render_expanded(&c, 8.0);
        let mid = rest.width / 2;
        // Em repouso o anel está em 6 px do centro; expandido, em 14 px.
        assert!(alpha_at(&rest, mid + 6, mid) > 0);
        assert_eq!(alpha_at(&wide, mid + 6, mid), 0);
        assert!(wide.width > rest.width, "a imagem cobre a expansão pedida");
    }

    #[test]
    fn segmented_and_scatter_respect_antialias() {
        let r = TinySkiaRenderer::new();
        let partial = |img: &RenderedImage| {
            let (px, _) = img.rgba.as_chunks::<4>();
            px.iter().any(|p| p[3] != 0 && p[3] != 255)
        };
        for style in [CrosshairStyle::Segmented, CrosshairStyle::Scatter] {
            let base = Crosshair {
                style,
                radius: 12.0,
                dot_size: 5.0,
                outline: Outline {
                    enabled: false,
                    ..Crosshair::default().outline
                },
                ..Default::default()
            };
            let hard = r.render(&Crosshair {
                antialias: false,
                ..base.clone()
            });
            let soft = r.render(&Crosshair {
                antialias: true,
                ..base
            });
            assert!(!partial(&hard), "{style:?}: sem suavização há alfa parcial");
            assert!(
                partial(&soft),
                "{style:?}: com suavização falta alfa parcial"
            );
        }
    }

    #[test]
    fn segmented_is_left_right_symmetric() {
        // Com suavização, o ruído de ponto flutuante pode mudar a cobertura
        // de um pixel de borda em alguns níveis; mais que isso é assimetria.
        for n in [2, 4, 6, 12] {
            let img = TinySkiaRenderer::new().render(&Crosshair {
                style: CrosshairStyle::Segmented,
                count: n,
                radius: 14.0,
                antialias: true,
                ..Default::default()
            });
            let w = img.width;
            for y in 0..w {
                for x in 0..w {
                    let (a, b) = (pixel(&img, x, y), pixel(&img, w - 1 - x, y));
                    for k in 0..4 {
                        assert!(
                            a[k].abs_diff(b[k]) <= 32,
                            "segmentado {n}: ({x}, {y}) {a:?} vs {b:?}"
                        );
                    }
                }
            }
            assert!(max_alpha(&img) > 0);
        }
    }

    #[test]
    fn expansion_keeps_the_image_size_and_moves_pixels() {
        let r = TinySkiaRenderer::new();
        let c = Crosshair {
            pulse: mirax_domain::Pulse {
                enabled: true,
                period: 2.0,
                amplitude: 6.0,
            },
            ..Default::default()
        };
        let rest = r.render(&c);
        let wide = r.render_expanded(&c, 6.0);
        assert_eq!((rest.width, rest.height), (wide.width, wide.height));
        assert_ne!(rest.rgba, wide.rgba);
        let row = rest.height / 2;
        let center = rest.width / 2;
        // Em repouso o braço direito começa em gap (3); expandido, em 9.
        assert!(alpha_at(&rest, center + 4, row) > 0);
        assert_eq!(alpha_at(&wide, center + 4, row), 0);
        assert!(alpha_at(&wide, center + 10, row) > 0);
        // Sem expansão é igual ao render normal.
        assert_eq!(r.render_expanded(&c, 0.0), rest);
        // Valores inválidos não quebram.
        assert_eq!(r.render_expanded(&c, f32::NAN), rest);
    }

    #[test]
    fn every_style_renders() {
        let r = TinySkiaRenderer::new();
        for style in CrosshairStyle::ALL {
            let c = Crosshair {
                style,
                antialias: true,
                ..Default::default()
            };
            let img = r.render(&c);
            assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
            if style != CrosshairStyle::Image {
                assert!(max_alpha(&img) > 0, "{style:?} não desenhou nada");
            }
        }
    }
}
