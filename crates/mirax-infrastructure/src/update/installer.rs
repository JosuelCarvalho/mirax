//! [`SelfUpdater`]: implementa a porta `UpdateInstaller` escolhendo o
//! pacote pelo tipo de instalação, baixando, conferindo e instalando.

use std::path::PathBuf;

use mirax_application::{InstallOutcome, PortError, UpdateInstaller};
use mirax_domain::ReleaseInfo;

use super::{
    assets::{self, PackageKind},
    checksum,
    deb::DebInstaller,
    github,
    install_kind::InstallKind,
    windows_setup::WindowsSetupInstaller,
};

pub struct SelfUpdater {
    kind: InstallKind,
    /// `~/.cache/mirax/updates`
    cache_dir: PathBuf,
    /// `~/.local/share` (só a instalação em `~/.local` usa)
    #[cfg_attr(windows, allow(dead_code))]
    data_dir: PathBuf,
}

impl SelfUpdater {
    pub fn new(kind: InstallKind, cache_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self {
            kind,
            cache_dir,
            data_dir,
        }
    }

    /// Para o processo atual (tipo detectado por `current_exe`).
    pub fn for_current_process(cache_dir: PathBuf) -> Self {
        let data_dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from(".local/share"));
        Self::new(InstallKind::current(), cache_dir, data_dir)
    }

    pub fn kind(&self) -> &InstallKind {
        &self.kind
    }
}

impl UpdateInstaller for SelfUpdater {
    fn install(&self, release: &ReleaseInfo) -> Result<InstallOutcome, PortError> {
        let Some(package) = self.kind.package() else {
            return Ok(InstallOutcome::Manual {
                page_url: release.page_url.clone(),
            });
        };
        let (pkg_asset, sums_asset) = assets::select(release, package)?;

        let dir = self.cache_dir.join(release.version.to_string());
        let sums = github::download_text(&sums_asset.url, &dir.join(assets::CHECKSUMS))?;
        let file = dir.join(&pkg_asset.name);
        github::download(&pkg_asset.url, &file)?;
        if let Err(e) = checksum::verify(&file, &pkg_asset.name, &sums) {
            let _ = std::fs::remove_file(&file);
            return Err(e);
        }

        match (&self.kind, package) {
            #[cfg(unix)]
            (InstallKind::Local { bin_dir }, PackageKind::Tarball) => {
                super::local::LocalTarballInstaller {
                    bin_dir: bin_dir.clone(),
                    data_dir: self.data_dir.clone(),
                    work_dir: dir.clone(),
                }
                .install(&file, release.version)?
            }
            (_, PackageKind::Deb) => DebInstaller.install(&file)?,
            // O setup.exe ainda vai rodar a partir de `dir`: não apagar.
            (_, PackageKind::WindowsSetup) => {
                WindowsSetupInstaller.launch(&file)?;
                return Ok(InstallOutcome::Handoff(release.version));
            }
            _ => {
                return Err(PortError::Format(format!(
                    "pacote {} não é suportado nesta plataforma",
                    pkg_asset.name
                )))
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        Ok(InstallOutcome::Installed(release.version))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::Version;

    #[test]
    fn unsupported_install_points_to_release_page() {
        let u = SelfUpdater::new(
            InstallKind::Unsupported,
            PathBuf::from("/nao/usado"),
            PathBuf::new(),
        );
        let r = ReleaseInfo {
            version: Version::new(0, 2, 0),
            notes: String::new(),
            page_url: "https://github.com/JosuelCarvalho/mirax/releases/tag/v0.2.0".into(),
            assets: Vec::new(),
        };
        assert_eq!(
            u.install(&r).unwrap(),
            InstallOutcome::Manual {
                page_url: r.page_url.clone()
            }
        );
    }

    #[test]
    fn missing_assets_abort_before_download() {
        let u = SelfUpdater::new(
            InstallKind::Deb,
            PathBuf::from("/nao/usado"),
            PathBuf::new(),
        );
        let r = ReleaseInfo {
            version: Version::new(0, 2, 0),
            notes: String::new(),
            page_url: String::new(),
            assets: Vec::new(),
        };
        assert!(matches!(u.install(&r), Err(PortError::NotFound(_))));
    }
}
