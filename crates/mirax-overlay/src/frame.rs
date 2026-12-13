//! Conversão de pixels: imagem RGBA pré-multiplicada (saída do renderizador)
//! → bytes no formato `wl_shm::Format::Argb8888`.
//!
//! `Argb8888` é um inteiro de 32 bits `0xAARRGGBB` em little-endian, ou seja,
//! na memória os bytes ficam na ordem **B, G, R, A**. O Wayland também espera
//! alfa pré-multiplicado, então basta reordenar os canais.
//!
//! Módulo puro: não conhece Wayland, só bytes.

/// Quadro pronto para ser copiado num buffer `wl_shm` Argb8888.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Bytes B,G,R,A por pixel, linha a linha, sem padding (stride = width * 4).
    pub argb: Vec<u8>,
}

impl Frame {
    /// Converte uma imagem RGBA pré-multiplicada.
    ///
    /// Se o tamanho do vetor não bater com `width * height * 4`, os pixels
    /// faltantes ficam transparentes e os excedentes são ignorados.
    pub fn from_rgba_premultiplied(width: u32, height: u32, rgba: &[u8]) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        let mut argb = vec![0u8; len];
        rgba_to_argb8888(&rgba[..rgba.len().min(len)], &mut argb);
        Self {
            width,
            height,
            argb,
        }
    }

    /// Quadro totalmente transparente (usado quando a mira está oculta).
    pub fn transparent(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            argb: vec![0; (width as usize) * (height as usize) * 4],
        }
    }

    /// Centraliza o quadro numa tela transparente de `width` x `height`.
    /// Se o quadro não couber, ou a diferença for ímpar (o centro deslocaria
    /// meio pixel), devolve o quadro como está.
    pub fn centered_in(self, width: u32, height: u32) -> Self {
        let (dw, dh) = (
            width.checked_sub(self.width),
            height.checked_sub(self.height),
        );
        let (Some(dw), Some(dh)) = (dw, dh) else {
            return self;
        };
        if dw % 2 != 0 || dh % 2 != 0 || (dw == 0 && dh == 0) {
            return self;
        }
        let mut out = Self::transparent(width, height);
        let (x0, y0) = ((dw / 2) as usize, (dh / 2) as usize);
        let row = self.width as usize * 4;
        for y in 0..self.height as usize {
            let dst = ((y + y0) * width as usize + x0) * 4;
            out.argb[dst..dst + row].copy_from_slice(&self.argb[y * row..(y + 1) * row]);
        }
        out
    }

    /// Garante tamanho mínimo 2x2: `set_size(0, 0)` sem âncoras é erro de
    /// protocolo no layer-shell.
    pub fn non_empty(self) -> Self {
        if self.width == 0 || self.height == 0 {
            Self::transparent(2, 2)
        } else {
            self
        }
    }

    pub fn stride(&self) -> u32 {
        self.width * 4
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// Reordena R,G,B,A → B,G,R,A (Argb8888 little-endian).
/// Processa `min(src.len(), dst.len()) / 4` pixels.
pub fn rgba_to_argb8888(src: &[u8], dst: &mut [u8]) {
    let (src_px, _) = src.as_chunks::<4>();
    let (dst_px, _) = dst.as_chunks_mut::<4>();
    for (s, d) in src_px.iter().zip(dst_px) {
        d[0] = s[2]; // B
        d[1] = s[1]; // G
        d[2] = s[0]; // R
        d[3] = s[3]; // A
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorders_channels_to_bgra() {
        let mut dst = [0u8; 8];
        rgba_to_argb8888(&[10, 20, 30, 40, 1, 2, 3, 255], &mut dst);
        assert_eq!(dst, [30, 20, 10, 40, 3, 2, 1, 255]);
    }

    #[test]
    fn bytes_match_le_u32_argb() {
        // Vermelho opaco: 0xFFFF0000 em Argb8888.
        let frame = Frame::from_rgba_premultiplied(1, 1, &[255, 0, 0, 255]);
        assert_eq!(frame.argb, 0xFFFF_0000u32.to_le_bytes());
    }

    #[test]
    fn keeps_premultiplied_values_untouched() {
        // Branco a 50% pré-multiplicado: (128,128,128,128).
        let frame = Frame::from_rgba_premultiplied(1, 1, &[128, 128, 128, 128]);
        assert_eq!(frame.argb, vec![128, 128, 128, 128]);
    }

    #[test]
    fn short_input_is_padded_with_transparency() {
        let frame = Frame::from_rgba_premultiplied(2, 1, &[1, 2, 3, 4]);
        assert_eq!(frame.argb, vec![3, 2, 1, 4, 0, 0, 0, 0]);
    }

    #[test]
    fn empty_frame_becomes_minimal_transparent() {
        assert_eq!(Frame::transparent(0, 0).non_empty().size(), (2, 2));
        assert_eq!(Frame::transparent(4, 6).non_empty().size(), (4, 6));
    }

    #[test]
    fn centered_in_pads_symmetrically() {
        let f = Frame::from_rgba_premultiplied(2, 2, &[255, 255, 255, 255].repeat(4));
        let c = f.centered_in(4, 4);
        assert_eq!(c.size(), (4, 4));
        let px = |x: usize, y: usize| c.argb[(y * 4 + x) * 4 + 3];
        assert_eq!(px(0, 0), 0);
        assert_eq!(px(1, 1), 255);
        assert_eq!(px(2, 2), 255);
        assert_eq!(px(3, 3), 0);
        assert_eq!(px(0, 1), 0);
    }

    #[test]
    fn centered_in_keeps_frame_when_it_cannot_be_centered() {
        let f = Frame::transparent(4, 4);
        assert_eq!(f.clone().centered_in(2, 2), f); // não cabe
        assert_eq!(f.clone().centered_in(5, 5), f); // diferença ímpar
        assert_eq!(f.clone().centered_in(4, 4), f); // já do tamanho
    }

    #[test]
    fn transparent_frame_is_all_zero() {
        let frame = Frame::transparent(4, 4);
        assert_eq!(frame.argb.len(), 64);
        assert!(frame.argb.iter().all(|&b| b == 0));
        assert_eq!(frame.stride(), 16);
    }
}
