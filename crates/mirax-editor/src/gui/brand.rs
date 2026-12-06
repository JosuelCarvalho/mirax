//! Identidade visual do Mirax embutida no binário (ícone da janela e marca
//! da barra superior). Os PNGs vêm de `assets/brand/png/` e são
//! decodificados pelo próprio eframe (`icon_data::from_png_bytes`), sem
//! dependências extras.

use std::sync::Arc;

use eframe::egui::{self, ColorImage, IconData, TextureHandle, TextureOptions};

/// Ícone completo, usado como ícone da janela.
const ICON_256: &[u8] = include_bytes!("../../../../assets/brand/png/mirax-icon-256.png");
/// Ícone em 64 px: nítido na barra superior (26 pt) até escala 2×.
const ICON_64: &[u8] = include_bytes!("../../../../assets/brand/png/mirax-icon-64.png");

/// Ícone da janela (o compositor pode preferir o do arquivo `.desktop`).
pub fn window_icon() -> Option<Arc<IconData>> {
    decode(ICON_256).map(Arc::new)
}

/// Carrega a marca do Mirax como textura da interface.
pub fn load_mark(ctx: &egui::Context) -> Option<TextureHandle> {
    let icon = decode(ICON_64)?;
    let image =
        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    Some(ctx.load_texture("mirax-marca", image, TextureOptions::LINEAR))
}

fn decode(png: &[u8]) -> Option<IconData> {
    match eframe::icon_data::from_png_bytes(png) {
        Ok(icon) => Some(icon),
        Err(e) => {
            eprintln!("mirax: ícone embutido inválido ({e})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icons_decode() {
        let big = decode(ICON_256).expect("ícone 256");
        assert_eq!((big.width, big.height), (256, 256));
        let small = decode(ICON_64).expect("ícone 64");
        assert_eq!((small.width, small.height), (64, 64));
        assert_eq!(small.rgba.len(), 64 * 64 * 4);
    }
}
