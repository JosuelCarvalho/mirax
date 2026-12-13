use std::path::{Path, PathBuf};

/// Locais em disco usados pela aplicação.
///
/// | Item              | Linux (XDG)                                 | Windows                                   |
/// |-------------------|---------------------------------------------|-------------------------------------------|
/// | configuração      | `~/.config/mirax/`                          | `%APPDATA%\mirax\`                        |
/// | arquivo de PID    | `$XDG_RUNTIME_DIR/mirax-overlay.pid`        | `%LOCALAPPDATA%\mirax\mirax-overlay.pid`  |
/// | atalhos (status)  | `$XDG_RUNTIME_DIR/mirax-hotkeys.json`       | `%LOCALAPPDATA%\mirax\mirax-hotkeys.json` |
/// | downloads         | `~/.cache/mirax/updates/`                   | `%LOCALAPPDATA%\mirax\updates\`           |
/// | início automático | `~/.config/autostart/mirax-overlay.desktop` | registro (`autostart_file` não é usado)   |
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub state_file: PathBuf,
    pub presets_file: PathBuf,
    pub pid_file: PathBuf,
    /// Situação dos atalhos globais, publicada pelo overlay (estado de
    /// execução: fica ao lado do arquivo de PID).
    pub hotkeys_file: PathBuf,
    /// Arquivo `.desktop` do início automático (só Linux; no Windows o
    /// início automático fica no registro e este caminho não é usado).
    pub autostart_file: PathBuf,
    /// Preferências do atualizador.
    pub updates_file: PathBuf,
    /// Downloads temporários do atualizador.
    pub update_cache_dir: PathBuf,
}

/// Plataforma para a qual montar os caminhos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
}

impl Platform {
    /// Plataforma deste binário.
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// Diretórios-base do sistema (o que o crate `dirs` informa). No Windows,
/// `config` é `%APPDATA%` e `cache` é `%LOCALAPPDATA%`; `runtime` não existe.
#[derive(Debug, Clone, Default)]
pub struct BaseDirs {
    pub config: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub runtime: Option<PathBuf>,
    pub temp: PathBuf,
}

impl AppPaths {
    pub fn from_env() -> Self {
        let base = BaseDirs {
            config: dirs::config_dir(),
            cache: dirs::cache_dir(),
            runtime: dirs::runtime_dir(),
            temp: std::env::temp_dir(),
        };
        Self::for_platform(Platform::current(), &base)
    }

    /// Monta os caminhos de `platform` a partir dos diretórios-base.
    /// Função pura (testada em qualquer sistema).
    pub fn for_platform(platform: Platform, base: &BaseDirs) -> Self {
        let config_root = base
            .config
            .clone()
            .unwrap_or_else(|| PathBuf::from(".config"));
        let config_dir = config_root.join("mirax");
        let cache_root = base.cache.clone().unwrap_or_else(|| base.temp.clone());
        let (pid_file, update_cache_dir) = match platform {
            Platform::Linux => (
                base.runtime
                    .as_deref()
                    .unwrap_or(&base.temp)
                    .join("mirax-overlay.pid"),
                cache_root.join("mirax").join("updates"),
            ),
            // %LOCALAPPDATA%\mirax: local à máquina (não acompanha o perfil
            // móvel, ao contrário de %APPDATA%).
            Platform::Windows => {
                let local = cache_root.join("mirax");
                (local.join("mirax-overlay.pid"), local.join("updates"))
            }
        };
        Self {
            state_file: config_dir.join("state.json"),
            presets_file: config_dir.join("presets.json"),
            updates_file: config_dir.join("updates.json"),
            update_cache_dir,
            hotkeys_file: pid_file.with_file_name("mirax-hotkeys.json"),
            pid_file,
            autostart_file: config_root.join("autostart").join("mirax-overlay.desktop"),
            config_dir,
        }
    }

    /// Binário do overlay: ao lado do executável atual, senão no PATH.
    pub fn overlay_binary() -> PathBuf {
        sibling_binary("mirax-overlay")
    }

    /// Binário do editor: ao lado do executável atual, senão no PATH.
    pub fn editor_binary() -> PathBuf {
        sibling_binary("mirax")
    }
}

/// Nome do executável `name` nesta plataforma (`mirax` / `mirax.exe`).
fn exe_file_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// `name` no mesmo diretório do executável atual, se existir; senão o nome
/// puro (resolvido pelo PATH na hora de executar).
fn sibling_binary(name: &str) -> PathBuf {
    let file = exe_file_name(name);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&file)))
        .filter(|p| Path::exists(p))
        .unwrap_or_else(|| PathBuf::from(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_layout_follows_xdg() {
        let base = BaseDirs {
            config: Some("/home/ana/.config".into()),
            cache: Some("/home/ana/.cache".into()),
            runtime: Some("/run/user/1000".into()),
            temp: "/tmp".into(),
        };
        let p = AppPaths::for_platform(Platform::Linux, &base);
        assert_eq!(
            p.state_file,
            Path::new("/home/ana/.config/mirax/state.json")
        );
        assert_eq!(p.pid_file, Path::new("/run/user/1000/mirax-overlay.pid"));
        assert_eq!(
            p.update_cache_dir,
            Path::new("/home/ana/.cache/mirax/updates")
        );
        assert_eq!(
            p.autostart_file,
            Path::new("/home/ana/.config/autostart/mirax-overlay.desktop")
        );

        let no_runtime = AppPaths::for_platform(
            Platform::Linux,
            &BaseDirs {
                runtime: None,
                ..base
            },
        );
        assert_eq!(no_runtime.pid_file, Path::new("/tmp/mirax-overlay.pid"));
    }

    #[test]
    fn windows_layout_uses_appdata_and_localappdata() {
        // Barras normais para o teste valer em qualquer sistema.
        let base = BaseDirs {
            config: Some("C:/Users/Ana/AppData/Roaming".into()),
            cache: Some("C:/Users/Ana/AppData/Local".into()),
            runtime: None,
            temp: "C:/Users/Ana/AppData/Local/Temp".into(),
        };
        let p = AppPaths::for_platform(Platform::Windows, &base);
        assert_eq!(
            p.config_dir,
            Path::new("C:/Users/Ana/AppData/Roaming/mirax")
        );
        assert_eq!(
            p.presets_file,
            Path::new("C:/Users/Ana/AppData/Roaming/mirax/presets.json")
        );
        assert_eq!(
            p.pid_file,
            Path::new("C:/Users/Ana/AppData/Local/mirax/mirax-overlay.pid")
        );
        assert_eq!(
            p.update_cache_dir,
            Path::new("C:/Users/Ana/AppData/Local/mirax/updates")
        );
    }

    #[test]
    fn exe_names_carry_the_platform_suffix() {
        let expected = if cfg!(windows) { "mirax.exe" } else { "mirax" };
        assert_eq!(exe_file_name("mirax"), expected);
    }
}
