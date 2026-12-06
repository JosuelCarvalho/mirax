use std::path::PathBuf;

/// Locais em disco usados pela aplicação (padrão XDG).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub state_file: PathBuf,
    pub presets_file: PathBuf,
    pub pid_file: PathBuf,
    pub autostart_file: PathBuf,
}

impl AppPaths {
    pub fn from_env() -> Self {
        let config_root = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".config"));
        let config_dir = config_root.join("reticula");
        let runtime = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
        Self {
            state_file: config_dir.join("state.json"),
            presets_file: config_dir.join("presets.json"),
            pid_file: runtime.join("reticula-overlay.pid"),
            autostart_file: config_root
                .join("autostart")
                .join("reticula-overlay.desktop"),
            config_dir,
        }
    }

    /// Binário do overlay: ao lado do executável atual, senão no PATH.
    pub fn overlay_binary() -> PathBuf {
        sibling_binary("reticula-overlay")
    }

    /// Binário do editor: ao lado do executável atual, senão no PATH.
    pub fn editor_binary() -> PathBuf {
        sibling_binary("reticula")
    }
}

/// `name` no mesmo diretório do executável atual, se existir; senão o nome
/// puro (resolvido pelo PATH na hora de executar).
fn sibling_binary(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(name))
}
