//! De onde o Mirax está rodando — define como ele pode ser atualizado.

use std::path::{Path, PathBuf};

use super::assets::PackageKind;

/// Desinstalador criado pelo Inno Setup na pasta do programa.
const WINDOWS_UNINSTALLER: &str = "unins000.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallKind {
    /// Instalado pelo `install.sh` em `~/.local/bin`: atualiza com o `.tar.gz`.
    Local { bin_dir: PathBuf },
    /// Instalado pelo pacote `.deb` em `/usr/bin`: atualiza com o `.deb`.
    Deb,
    /// Instalado pelo instalador do Windows (Inno Setup): atualiza com o
    /// `setup.exe` da release.
    WindowsSetup,
    /// Qualquer outro lugar (no Windows, inclusive a versão portátil `.zip`) (ex.: `target/` de desenvolvimento): não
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

    /// Classifica uma instalação no Windows: foi o instalador se o
    /// desinstalador do Inno Setup (`unins000.exe`) está ao lado do
    /// executável; sem ele (ex.: `.zip` portátil), não se atualiza sozinho.
    /// `exists` é injetado para o teste rodar em qualquer sistema.
    pub fn detect_windows(exe: &Path, exists: impl Fn(&Path) -> bool) -> Self {
        match exe.parent() {
            Some(dir) if exists(&dir.join(WINDOWS_UNINSTALLER)) => Self::WindowsSetup,
            _ => Self::Unsupported,
        }
    }

    /// Detecta a partir do processo atual.
    pub fn current() -> Self {
        if cfg!(windows) {
            return match std::env::current_exe() {
                Ok(exe) => Self::detect_windows(&exe, Path::is_file),
                Err(_) => Self::Unsupported,
            };
        }
        match (std::env::current_exe(), dirs::home_dir()) {
            (Ok(exe), Some(home)) => Self::detect(&exe, &home),
            _ => Self::Unsupported,
        }
    }

    pub fn package(&self) -> Option<PackageKind> {
        match self {
            Self::Local { .. } => Some(PackageKind::Tarball),
            Self::Deb => Some(PackageKind::Deb),
            Self::WindowsSetup => Some(PackageKind::WindowsSetup),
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
    fn detects_windows_install_by_the_uninstaller() {
        let dir = Path::new("C:/Users/Ana/AppData/Local/Programs/Mirax");
        let exe = dir.join("mirax-overlay.exe");
        let installed = |p: &Path| p == dir.join("unins000.exe");
        assert_eq!(
            InstallKind::detect_windows(&exe, installed),
            InstallKind::WindowsSetup
        );
        // Versão portátil (.zip): sem desinstalador ao lado.
        assert_eq!(
            InstallKind::detect_windows(Path::new("D:/Jogos/mirax/mirax.exe"), installed),
            InstallKind::Unsupported
        );
        assert_eq!(
            InstallKind::WindowsSetup.package(),
            Some(PackageKind::WindowsSetup)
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
