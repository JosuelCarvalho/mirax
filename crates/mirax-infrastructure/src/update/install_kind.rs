//! De onde o Mirax está rodando — define como ele pode ser atualizado.

use std::path::{Path, PathBuf};

use super::assets::PackageKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    /// Instalado pelo `install.sh` em `~/.local/bin`: atualiza com o `.tar.gz`.
    Local { bin_dir: PathBuf },
    /// Instalado pelo pacote `.deb` em `/usr/bin`: atualiza com o `.deb`.
    Deb,
    /// Qualquer outro lugar (ex.: `target/` de desenvolvimento): não
    /// atualiza sozinho.
    Unsupported,
}

impl InstallKind {
    /// Classifica pelo caminho do executável atual.
    pub fn detect(exe: &Path, home: &Path) -> Self {
        // Depois de trocado, /proc/self/exe aponta para "<caminho> (deleted)".
        let exe = exe
            .to_str()
            .and_then(|s| s.strip_suffix(" (deleted)"))
            .map(Path::new)
            .unwrap_or(exe);
        let Some(dir) = exe.parent() else {
            return Self::Unsupported;
        };
        let local_bin = home.join(".local").join("bin");
        if dir == local_bin {
            Self::Local { bin_dir: local_bin }
        } else if dir == Path::new("/usr/bin") {
            Self::Deb
        } else {
            Self::Unsupported
        }
    }

    /// Detecta a partir do processo atual.
    pub fn current() -> Self {
        match (std::env::current_exe(), dirs::home_dir()) {
            (Ok(exe), Some(home)) => Self::detect(&exe, &home),
            _ => Self::Unsupported,
        }
    }

    pub fn package(&self) -> Option<PackageKind> {
        match self {
            Self::Local { .. } => Some(PackageKind::Tarball),
            Self::Deb => Some(PackageKind::Deb),
            Self::Unsupported => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_install_kind_from_exe_path() {
        let home = Path::new("/home/ana");
        assert_eq!(
            InstallKind::detect(Path::new("/home/ana/.local/bin/mirax"), home),
            InstallKind::Local {
                bin_dir: PathBuf::from("/home/ana/.local/bin")
            }
        );
        assert_eq!(
            InstallKind::detect(
                Path::new("/home/ana/.local/bin/mirax-overlay (deleted)"),
                home
            ),
            InstallKind::Local {
                bin_dir: PathBuf::from("/home/ana/.local/bin")
            }
        );
        assert_eq!(
            InstallKind::detect(Path::new("/usr/bin/mirax"), home),
            InstallKind::Deb
        );
        assert_eq!(
            InstallKind::detect(Path::new("/home/ana/mirax/target/release/mirax"), home),
            InstallKind::Unsupported
        );
        assert_eq!(
            InstallKind::detect(Path::new("/home/bia/.local/bin/mirax"), home),
            InstallKind::Unsupported
        );
        assert_eq!(
            InstallKind::detect(Path::new("/usr/local/bin/mirax"), home),
            InstallKind::Unsupported
        );
    }

    #[test]
    fn package_per_kind() {
        assert_eq!(InstallKind::Deb.package(), Some(PackageKind::Deb));
        assert_eq!(
            InstallKind::Local {
                bin_dir: PathBuf::new()
            }
            .package(),
            Some(PackageKind::Tarball)
        );
        assert_eq!(InstallKind::Unsupported.package(), None);
    }
}
