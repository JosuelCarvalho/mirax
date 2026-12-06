//! Uma versão publicada do Mirax (ex.: uma GitHub Release).

use crate::Version;

/// Arquivo anexado a uma release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
}

/// Release publicada: versão, notas e arquivos para download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: Version,
    /// Notas da versão (texto livre, geralmente Markdown).
    pub notes: String,
    /// Página da release, para quem não puder instalar automaticamente.
    pub page_url: String,
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// Arquivo anexado com exatamente este nome.
    pub fn asset(&self, name: &str) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|a| a.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_asset_by_exact_name() {
        let r = ReleaseInfo {
            version: Version::new(0, 2, 0),
            notes: String::new(),
            page_url: String::new(),
            assets: vec![ReleaseAsset {
                name: "SHA256SUMS".into(),
                url: "u".into(),
            }],
        };
        assert_eq!(r.asset("SHA256SUMS").unwrap().url, "u");
        assert!(r.asset("sha256sums").is_none());
    }
}
