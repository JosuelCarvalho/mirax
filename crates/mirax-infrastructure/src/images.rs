//! Decodificação de PNG/JPG para os fundos da prévia (crate `image`, só
//! com os formatos PNG e JPEG).

use std::path::Path;

use image::DynamicImage;
use mirax_application::{DecodedImage, ImageLoader, PortError};

/// Maior lado aceito antes de reduzir (protege contra imagens enormes).
const HARD_LIMIT: u32 = 8192;

pub struct ImageCrateLoader;

impl ImageLoader for ImageCrateLoader {
    fn load_file(&self, path: &Path, max_side: Option<u32>) -> Result<DecodedImage, PortError> {
        let img = image::ImageReader::open(path)
            .map_err(|e| PortError::Io(e.to_string()))?
            .with_guessed_format()
            .map_err(|e| PortError::Io(e.to_string()))?
            .decode()
            .map_err(|e| PortError::Format(e.to_string()))?;
        Ok(convert(img, max_side))
    }

    fn decode(&self, bytes: &[u8], max_side: Option<u32>) -> Result<DecodedImage, PortError> {
        let img = image::load_from_memory(bytes).map_err(|e| PortError::Format(e.to_string()))?;
        Ok(convert(img, max_side))
    }
}

fn convert(img: DynamicImage, max_side: Option<u32>) -> DecodedImage {
    let limit = max_side.unwrap_or(HARD_LIMIT).min(HARD_LIMIT);
    let img = if img.width() > limit || img.height() > limit {
        // `thumbnail` é rápido e mantém a proporção.
        img.thumbnail(limit, limit)
    } else {
        img
    };
    let rgba = img.into_rgba8();
    DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    fn encoded(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
        let img = RgbImage::from_pixel(w, h, Rgb([200, 100, 50]));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_png_and_jpeg() {
        let png = ImageCrateLoader
            .decode(&encoded(4, 3, ImageFormat::Png), None)
            .unwrap();
        assert_eq!((png.width, png.height), (4, 3));
        assert_eq!(&png.rgba[..4], &[200, 100, 50, 255]);
        let jpg = ImageCrateLoader
            .decode(&encoded(8, 8, ImageFormat::Jpeg), None)
            .unwrap();
        assert_eq!(jpg.rgba.len(), 8 * 8 * 4);
    }

    #[test]
    fn shrinks_to_max_side_keeping_aspect() {
        let img = ImageCrateLoader
            .decode(&encoded(400, 200, ImageFormat::Png), Some(100))
            .unwrap();
        assert_eq!((img.width, img.height), (100, 50));
    }

    #[test]
    fn errors_on_garbage_and_missing_files() {
        assert!(ImageCrateLoader.decode(b"nada", None).is_err());
        assert!(ImageCrateLoader
            .load_file(Path::new("/caminho/inexistente.png"), None)
            .is_err());
    }

    #[test]
    fn embedded_scene_decodes() {
        let bytes = include_bytes!("../../../assets/scene/cena.jpg");
        let img = ImageCrateLoader.decode(bytes, None).unwrap();
        assert_eq!((img.width, img.height), (1672, 941));
    }
}
