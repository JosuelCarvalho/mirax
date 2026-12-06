//! Instala o `.tar.gz` da release em `~/.local` (mesmo layout do
//! `install.sh`), trocando os binários de forma atômica.

use std::{
    fs::{self, File},
    io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use flate2::read::GzDecoder;
use mirax_application::PortError;
use mirax_domain::Version;

use super::assets::tarball_root;

const BINARIES: [&str; 2] = ["mirax", "mirax-overlay"];
const PNG_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Destinos de uma instalação em `~/.local`.
#[derive(Debug, Clone)]
pub struct LocalTarballInstaller {
    /// `~/.local/bin`
    pub bin_dir: PathBuf,
    /// `~/.local/share` (ícones e atalho do menu)
    pub data_dir: PathBuf,
    /// Onde extrair temporariamente (ex.: `~/.cache/mirax/updates`).
    pub work_dir: PathBuf,
}

impl LocalTarballInstaller {
    /// Extrai `tarball` e instala binários, ícones e atalho.
    pub fn install(&self, tarball: &Path, version: Version) -> Result<(), PortError> {
        let io_err = |e: io::Error| PortError::Io(e.to_string());
        let stage = self.work_dir.join(format!("extrair-{version}"));
        let _ = fs::remove_dir_all(&stage);
        fs::create_dir_all(&stage).map_err(io_err)?;

        let result = self.install_from_stage(tarball, &stage, version);
        let _ = fs::remove_dir_all(&stage);
        result
    }

    fn install_from_stage(
        &self,
        tarball: &Path,
        stage: &Path,
        version: Version,
    ) -> Result<(), PortError> {
        let io_err = |e: io::Error| PortError::Io(e.to_string());
        // `unpack` recusa caminhos absolutos e com "..".
        tar::Archive::new(GzDecoder::new(File::open(tarball).map_err(io_err)?))
            .unpack(stage)
            .map_err(|e| PortError::Format(format!("pacote inválido ({e})")))?;

        let root = stage.join(tarball_root(version));
        for bin in BINARIES {
            if !root.join("bin").join(bin).is_file() {
                return Err(PortError::Format(format!("o pacote não contém bin/{bin}")));
            }
        }

        fs::create_dir_all(&self.bin_dir).map_err(io_err)?;
        for bin in BINARIES {
            replace_atomically(&root.join("bin").join(bin), &self.bin_dir.join(bin), 0o755)
                .map_err(io_err)?;
        }

        self.install_icons(&root.join("assets").join("brand"))
            .map_err(io_err)?;
        self.update_desktop_file(&root.join("assets").join("mirax.desktop"))
            .map_err(io_err)?;
        Ok(())
    }

    /// Ícones hicolor, como o `install.sh` (só os que vierem no pacote).
    fn install_icons(&self, brand: &Path) -> io::Result<()> {
        let hicolor = self.data_dir.join("icons").join("hicolor");
        let mut copies = vec![
            (
                brand.join("mirax-icon.svg"),
                hicolor.join("scalable/apps/mirax.svg"),
            ),
            (
                brand.join("mirax-icon-symbolic.svg"),
                hicolor.join("symbolic/apps/mirax-symbolic.svg"),
            ),
        ];
        for size in PNG_SIZES {
            copies.push((
                brand.join("png").join(format!("mirax-icon-{size}.png")),
                hicolor.join(format!("{size}x{size}/apps/mirax.png")),
            ));
        }
        for (from, to) in copies {
            if from.is_file() {
                replace_atomically(&from, &to, 0o644)?;
            }
        }
        Ok(())
    }

    /// Reescreve o atalho do menu, se o usuário tiver um instalado.
    fn update_desktop_file(&self, template: &Path) -> io::Result<()> {
        let dest = self.data_dir.join("applications").join("mirax.desktop");
        if !dest.exists() || !template.is_file() {
            return Ok(());
        }
        let exec = format!("Exec={}", self.bin_dir.join("mirax").display());
        let text: String = fs::read_to_string(template)?
            .lines()
            .map(|l| {
                if l.starts_with("Exec=") {
                    exec.as_str()
                } else {
                    l
                }
            })
            .flat_map(|l| [l, "\n"])
            .collect();
        crate::atomic::write(&dest, text.as_bytes())
    }
}

/// Copia `from` para um temporário ao lado de `to` e renomeia por cima:
/// quem estiver executando o arquivo antigo não é afetado.
fn replace_atomically(from: &Path, to: &Path, mode: u32) -> io::Result<()> {
    let dir = to.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("arquivo");
    let tmp = dir.join(format!(".{name}.novo"));
    fs::copy(from, &tmp)?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    fs::rename(&tmp, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Gera um .tar.gz com o layout do `package.sh`.
    fn make_tarball(path: &Path, version: Version, files: &[(&str, &[u8], u32)]) {
        let gz = GzEncoder::new(File::create(path).unwrap(), Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let root = tarball_root(version);
        for (name, data, mode) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(*mode);
            header.set_cksum();
            tar.append_data(&mut header, format!("{root}/{name}"), *data)
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    fn installer(root: &Path) -> LocalTarballInstaller {
        LocalTarballInstaller {
            bin_dir: root.join("home/.local/bin"),
            data_dir: root.join("home/.local/share"),
            work_dir: root.join("cache"),
        }
    }

    #[test]
    fn installs_binaries_icons_and_desktop_file() {
        let root = temp_root("local-install");
        let v = Version::new(0, 2, 0);
        let tarball = root.join("pkg.tar.gz");
        make_tarball(
            &tarball,
            v,
            &[
                ("bin/mirax", b"#!/bin/sh\necho novo-editor\n", 0o755),
                (
                    "bin/mirax-overlay",
                    b"#!/bin/sh\necho novo-overlay\n",
                    0o755,
                ),
                ("assets/brand/mirax-icon.svg", b"<svg/>", 0o644),
                ("assets/brand/png/mirax-icon-48.png", b"png48", 0o644),
                (
                    "assets/mirax.desktop",
                    b"[Desktop Entry]\nName=Mirax\nExec=mirax\n",
                    0o644,
                ),
            ],
        );
        let inst = installer(&root);
        // Instalação anterior: binário velho e atalho do menu.
        fs::create_dir_all(&inst.bin_dir).unwrap();
        fs::write(inst.bin_dir.join("mirax"), "velho").unwrap();
        let desktop = inst.data_dir.join("applications/mirax.desktop");
        fs::create_dir_all(desktop.parent().unwrap()).unwrap();
        fs::write(&desktop, "antigo").unwrap();

        inst.install(&tarball, v).unwrap();

        let editor = inst.bin_dir.join("mirax");
        assert_eq!(
            fs::read_to_string(&editor).unwrap(),
            "#!/bin/sh\necho novo-editor\n"
        );
        assert_eq!(
            fs::metadata(&editor).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert!(inst.bin_dir.join("mirax-overlay").is_file());
        let hicolor = inst.data_dir.join("icons/hicolor");
        assert_eq!(
            fs::read(hicolor.join("scalable/apps/mirax.svg")).unwrap(),
            b"<svg/>"
        );
        assert_eq!(
            fs::read(hicolor.join("48x48/apps/mirax.png")).unwrap(),
            b"png48"
        );
        assert!(!hicolor.join("16x16/apps/mirax.png").exists());
        let text = fs::read_to_string(&desktop).unwrap();
        assert!(text.contains(&format!("Exec={}\n", editor.display())));
        // Nada de temporários sobrando.
        assert!(!inst.work_dir.join("extrair-0.2.0").exists());
        assert!(!inst.bin_dir.join(".mirax.novo").exists());
    }

    #[test]
    fn desktop_file_is_not_created_when_absent() {
        let root = temp_root("local-nodesktop");
        let v = Version::new(0, 3, 0);
        let tarball = root.join("pkg.tar.gz");
        make_tarball(
            &tarball,
            v,
            &[
                ("bin/mirax", b"a", 0o755),
                ("bin/mirax-overlay", b"b", 0o755),
                ("assets/mirax.desktop", b"Exec=mirax\n", 0o644),
            ],
        );
        let inst = installer(&root);
        inst.install(&tarball, v).unwrap();
        assert!(!inst.data_dir.join("applications/mirax.desktop").exists());
    }

    #[test]
    fn incomplete_or_wrong_version_package_is_rejected() {
        let root = temp_root("local-bad");
        let tarball = root.join("pkg.tar.gz");
        make_tarball(
            &tarball,
            Version::new(0, 2, 0),
            &[("bin/mirax", b"a", 0o755)],
        );
        let inst = installer(&root);
        assert!(inst.install(&tarball, Version::new(0, 2, 0)).is_err());
        // Raiz de outra versão.
        assert!(inst.install(&tarball, Version::new(0, 9, 0)).is_err());
        assert!(!inst.bin_dir.join("mirax").exists());
        // Arquivo que não é .tar.gz.
        fs::write(&tarball, "lixo").unwrap();
        assert!(inst.install(&tarball, Version::new(0, 2, 0)).is_err());
    }
}
