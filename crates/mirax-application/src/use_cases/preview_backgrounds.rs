use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{
    error::AppResult,
    ports::{DecodedImage, ImageLoader, ScreenshotFinder},
};

/// Caso de uso: imagens de fundo da prévia — a cena embutida, as capturas
/// do jogo do usuário e imagens escolhidas por ele.
pub struct PreviewBackgrounds {
    finder: Arc<dyn ScreenshotFinder>,
    loader: Arc<dyn ImageLoader>,
}

impl PreviewBackgrounds {
    pub fn new(finder: Arc<dyn ScreenshotFinder>, loader: Arc<dyn ImageLoader>) -> Self {
        Self { finder, loader }
    }

    /// Até `limit` capturas, das mais recentes para as mais antigas.
    pub fn screenshots(&self, limit: usize) -> Vec<PathBuf> {
        let mut found = self.finder.find();
        found.truncate(limit);
        found
    }

    pub fn load(&self, path: &Path, max_side: Option<u32>) -> AppResult<DecodedImage> {
        Ok(self.loader.load_file(path, max_side)?)
    }

    pub fn decode(&self, bytes: &[u8], max_side: Option<u32>) -> AppResult<DecodedImage> {
        Ok(self.loader.decode(bytes, max_side)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::PortError;

    struct Finder(Vec<PathBuf>);
    impl ScreenshotFinder for Finder {
        fn find(&self) -> Vec<PathBuf> {
            self.0.clone()
        }
    }

    struct Loader;
    impl ImageLoader for Loader {
        fn load_file(&self, p: &Path, _: Option<u32>) -> Result<DecodedImage, PortError> {
            Err(PortError::NotFound(p.display().to_string()))
        }
        fn decode(&self, bytes: &[u8], _: Option<u32>) -> Result<DecodedImage, PortError> {
            Ok(DecodedImage {
                width: 1,
                height: 1,
                rgba: bytes.to_vec(),
            })
        }
    }

    #[test]
    fn limits_screenshots_and_delegates() {
        let all: Vec<PathBuf> = (0..5).map(|i| PathBuf::from(format!("{i}.jpg"))).collect();
        let uc = PreviewBackgrounds::new(Arc::new(Finder(all.clone())), Arc::new(Loader));
        assert_eq!(uc.screenshots(3), all[..3]);
        assert_eq!(uc.screenshots(10).len(), 5);
        assert!(uc.load(Path::new("x.jpg"), None).is_err());
        assert_eq!(uc.decode(&[1, 2, 3, 4], None).unwrap().rgba, [1, 2, 3, 4]);
    }
}
