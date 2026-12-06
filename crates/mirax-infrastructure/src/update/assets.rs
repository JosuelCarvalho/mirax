//! Contrato de nomes dos arquivos anexados a cada release.
//!
//! Gerados por `scripts/package.sh` e `cargo deb -p mirax-editor`, e
//! publicados por `.github/workflows/release.yml`. Se mudar aqui, mude lá.

use mirax_application::PortError;
use mirax_domain::{ReleaseAsset, ReleaseInfo, Version};

/// Lista de SHA-256 de todos os pacotes (formato do `sha256sum`).
pub const CHECKSUMS: &str = "SHA256SUMS";

/// Pacote para instalação em `~/.local` (`install.sh`).
pub fn tarball_name(v: Version) -> String {
    format!("mirax-{v}-x86_64-linux.tar.gz")
}

/// Diretório raiz dentro do `.tar.gz`.
pub fn tarball_root(v: Version) -> String {
    format!("mirax-{v}-x86_64-linux")
}

/// Pacote Debian.
pub fn deb_name(v: Version) -> String {
    format!("mirax_{v}-1_amd64.deb")
}

/// Tipo de pacote a baixar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Tarball,
    Deb,
}

impl PackageKind {
    pub fn file_name(self, v: Version) -> String {
        match self {
            Self::Tarball => tarball_name(v),
            Self::Deb => deb_name(v),
        }
    }
}

/// Pacote + lista de SHA-256 da release, ou erro se faltar algum.
pub fn select(
    release: &ReleaseInfo,
    kind: PackageKind,
) -> Result<(&ReleaseAsset, &ReleaseAsset), PortError> {
    let name = kind.file_name(release.version);
    let package = release.asset(&name).ok_or_else(|| {
        PortError::NotFound(format!(
            "a versão {} não tem o arquivo {name}",
            release.version
        ))
    })?;
    let sums = release.asset(CHECKSUMS).ok_or_else(|| {
        PortError::NotFound(format!(
            "a versão {} não tem o arquivo {CHECKSUMS}",
            release.version
        ))
    })?;
    Ok((package, sums))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(names: &[&str]) -> ReleaseInfo {
        ReleaseInfo {
            version: Version::new(0, 2, 0),
            notes: String::new(),
            page_url: String::new(),
            assets: names
                .iter()
                .map(|n| ReleaseAsset {
                    name: (*n).into(),
                    url: format!("https://x/{n}"),
                })
                .collect(),
        }
    }

    #[test]
    fn names_follow_package_sh_and_cargo_deb() {
        let v = Version::new(0, 2, 0);
        assert_eq!(tarball_name(v), "mirax-0.2.0-x86_64-linux.tar.gz");
        assert_eq!(tarball_root(v), "mirax-0.2.0-x86_64-linux");
        assert_eq!(deb_name(v), "mirax_0.2.0-1_amd64.deb");
    }

    #[test]
    fn selects_package_and_checksums() {
        let r = release(&[
            "mirax-0.2.0-x86_64-linux.tar.gz",
            "mirax_0.2.0-1_amd64.deb",
            "SHA256SUMS",
        ]);
        let (pkg, sums) = select(&r, PackageKind::Tarball).unwrap();
        assert_eq!(pkg.name, "mirax-0.2.0-x86_64-linux.tar.gz");
        assert_eq!(sums.name, "SHA256SUMS");
        let (pkg, _) = select(&r, PackageKind::Deb).unwrap();
        assert_eq!(pkg.url, "https://x/mirax_0.2.0-1_amd64.deb");
    }

    #[test]
    fn missing_assets_are_errors() {
        // Pacote de outra versão não serve.
        let r = release(&["mirax-0.1.0-x86_64-linux.tar.gz", "SHA256SUMS"]);
        assert!(matches!(
            select(&r, PackageKind::Tarball),
            Err(PortError::NotFound(_))
        ));
        // Sem SHA256SUMS não instala.
        let r = release(&["mirax_0.2.0-1_amd64.deb"]);
        assert!(matches!(
            select(&r, PackageKind::Deb),
            Err(PortError::NotFound(_))
        ));
    }
}
