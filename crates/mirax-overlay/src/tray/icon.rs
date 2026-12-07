//! Ícone da bandeja a partir da mira renderizada (módulo puro: só bytes).
//!
//! O renderizador entrega RGBA **pré-multiplicado** de tamanho variável. O
//! StatusNotifierItem (Linux) espera pixmaps quadrados em ARGB32 na ordem de
//! bytes de rede (**A, R, G, B** por pixel) e, por costume dos hosts, com
//! alfa **não** pré-multiplicado. O `HICON` de 32 bits do Windows usa
//! **B, G, R, A** por pixel, também com alfa não pré-multiplicado.

use mirax_application::RenderedImage;

/// Fração do lado do ícone deixada como margem em cada borda.
const MARGIN_DIVISOR: u32 = 16;
/// Fator aplicado ao ícone quando a mira está oculta (fica "apagado").
const HIDDEN_FADE: f32 = 0.4;

/// Pixmap pronto para o SNI.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgbIcon {
    pub width: i32,
    pub height: i32,
    /// Bytes A,R,G,B por pixel, alfa não pré-multiplicado.
    pub data: Vec<u8>,
}

/// Monta um ícone `size`×`size`: recorta a área visível da mira, ajusta-a
/// ao quadrado (com margem) e converte para ARGB32. Se `faded`, reduz a
/// opacidade (mira oculta).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn crosshair_icon(image: &RenderedImage, size: u32, faded: bool) -> ArgbIcon {
    let mut fitted = fit_square(image, size);
    if faded {
        fade(&mut fitted.rgba, HIDDEN_FADE);
    }
    ArgbIcon {
        width: fitted.width as i32,
        height: fitted.height as i32,
        data: premultiplied_rgba_to_argb32(&fitted.rgba),
    }
}

/// Ícone `size`×`size` para o Windows: bytes B,G,R,A (alfa não
/// pré-multiplicado), linha a linha de cima para baixo.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn crosshair_icon_bgra(image: &RenderedImage, size: u32, faded: bool) -> Vec<u8> {
    let mut fitted = fit_square(image, size);
    if faded {
        fade(&mut fitted.rgba, HIDDEN_FADE);
    }
    premultiplied_rgba_to_bgra(&fitted.rgba)
}

/// Converte RGBA pré-multiplicado → B,G,R,A não pré-multiplicado.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn premultiplied_rgba_to_bgra(rgba: &[u8]) -> Vec<u8> {
    premultiplied_rgba_to_argb32(rgba)
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[a, r, g, b]| [b, g, r, a])
        .collect()
}

/// Converte RGBA pré-multiplicado → A,R,G,B não pré-multiplicado.
pub fn premultiplied_rgba_to_argb32(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len() / 4 * 4);
    for px in rgba.as_chunks::<4>().0 {
        let a = px[3];
        let unpremul = |c: u8| -> u8 {
            if a == 0 {
                0
            } else {
                ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        out.extend_from_slice(&[a, unpremul(px[0]), unpremul(px[1]), unpremul(px[2])]);
    }
    out
}

/// Retângulo `(x, y, largura, altura)` que contém todos os pixels com alfa > 0.
fn opaque_bounds(image: &RenderedImage) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = (image.width, image.height);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4 + 3) as usize;
            if image.rgba.get(i).copied().unwrap_or(0) > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x0 < x1).then(|| (x0, y0, x1 - x0, y1 - y0))
}

/// Recorta a parte visível e a escala (mantendo a proporção) para caber,
/// centralizada, num quadrado `size`×`size`. Usa média por área (box filter)
/// sobre valores pré-multiplicados, o que é correto para alfa.
pub fn fit_square(image: &RenderedImage, size: u32) -> RenderedImage {
    let mut out = RenderedImage::empty(size);
    let Some((bx, by, bw, bh)) = opaque_bounds(image) else {
        return out;
    };
    let inner = size.saturating_sub(2 * (size / MARGIN_DIVISOR)).max(1);
    let scale = inner as f32 / bw.max(bh) as f32;
    let tw = ((bw as f32 * scale).round() as u32).clamp(1, size);
    let th = ((bh as f32 * scale).round() as u32).clamp(1, size);
    let (ox, oy) = ((size - tw) / 2, (size - th) / 2);

    // Faixa de pixels de origem coberta pelo pixel de destino `d`.
    let span = |d: u32, len: u32| -> (u32, u32) {
        let s0 = (d as f32 / scale).floor() as u32;
        let s1 = (((d + 1) as f32 / scale).ceil() as u32).max(s0 + 1);
        (s0.min(len - 1), s1.min(len))
    };

    for dy in 0..th {
        let (sy0, sy1) = span(dy, bh);
        for dx in 0..tw {
            let (sx0, sx1) = span(dx, bw);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = (((by + sy) * image.width + bx + sx) * 4) as usize;
                    if let Some(px) = image.rgba.get(i..i + 4) {
                        for (a, &c) in acc.iter_mut().zip(px) {
                            *a += c as u32;
                        }
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }
            let o = (((oy + dy) * size + ox + dx) * 4) as usize;
            for (k, a) in acc.iter().enumerate() {
                out.rgba[o + k] = ((a + n / 2) / n) as u8;
            }
        }
    }
    out
}

/// Multiplica todos os canais (pré-multiplicados) por `factor`.
fn fade(rgba: &mut [u8], factor: f32) {
    for c in rgba {
        *c = (*c as f32 * factor).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, rgba: Vec<u8>) -> RenderedImage {
        RenderedImage {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn converts_to_network_order_argb() {
        // Vermelho opaco → A,R,G,B = FF,FF,00,00.
        assert_eq!(
            premultiplied_rgba_to_argb32(&[255, 0, 0, 255]),
            vec![255, 255, 0, 0]
        );
        // Azul opaco.
        assert_eq!(
            premultiplied_rgba_to_argb32(&[0, 0, 255, 255]),
            vec![255, 0, 0, 255]
        );
    }

    #[test]
    fn windows_icons_are_bgra_straight_alpha() {
        // Vermelho opaco → B,G,R,A = 00,00,FF,FF.
        assert_eq!(
            premultiplied_rgba_to_bgra(&[255, 0, 0, 255]),
            vec![0, 0, 255, 255]
        );
        // Vermelho a 50% pré-multiplicado (64,0,0,128) → R = 128, A = 128.
        assert_eq!(
            premultiplied_rgba_to_bgra(&[64, 0, 0, 128]),
            vec![0, 0, 128, 128]
        );
        let icon = crosshair_icon_bgra(&RenderedImage::empty(10), 16, false);
        assert_eq!(icon.len(), 16 * 16 * 4);
    }

    #[test]
    fn unpremultiplies_alpha() {
        // Vermelho a 50% pré-multiplicado (64,0,0,128) → R = 128.
        assert_eq!(
            premultiplied_rgba_to_argb32(&[64, 0, 0, 128]),
            vec![128, 128, 0, 0]
        );
        // Transparente fica todo zero.
        assert_eq!(premultiplied_rgba_to_argb32(&[0, 0, 0, 0]), vec![0; 4]);
    }

    #[test]
    fn empty_image_gives_transparent_icon_of_requested_size() {
        let icon = crosshair_icon(&RenderedImage::empty(10), 32, false);
        assert_eq!((icon.width, icon.height), (32, 32));
        assert_eq!(icon.data.len(), 32 * 32 * 4);
        assert!(icon.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn content_is_cropped_scaled_and_centered() {
        // Imagem 8x8 com um único pixel branco opaco fora do centro.
        let mut rgba = vec![0u8; 8 * 8 * 4];
        let i = (2 * 8 + 5) * 4;
        rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
        let fitted = fit_square(&image(8, 8, rgba), 16);

        // Margem de 1 px em cada lado → bloco 14x14 em (1,1).
        let alpha = |x: u32, y: u32| fitted.rgba[((y * 16 + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(1, 1), 255);
        assert_eq!(alpha(14, 14), 255);
        assert_eq!(alpha(15, 15), 0);
    }

    #[test]
    fn downscaling_averages_premultiplied_pixels() {
        // 2x1: metade opaca, metade transparente → um pixel a ~50%.
        let src = image(2, 1, vec![255, 255, 255, 255, 0, 0, 0, 0]);
        // Força o recorte a manter os 2 pixels: o segundo precisa ter alfa.
        let mut src2 = src.clone();
        src2.rgba[7] = 1;
        let fitted = fit_square(&src2, 1);
        assert_eq!(fitted.rgba[3], 128);
    }

    #[test]
    fn faded_icon_is_more_transparent() {
        let src = image(1, 1, vec![255, 0, 0, 255]);
        let normal = crosshair_icon(&src, 4, false);
        let faded = crosshair_icon(&src, 4, true);
        let max_alpha = |i: &ArgbIcon| {
            i.data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[0])
                .max()
                .unwrap()
        };
        assert_eq!(max_alpha(&normal), 255);
        assert!(max_alpha(&faded) < 128);
    }
}
