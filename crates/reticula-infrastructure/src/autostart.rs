//! Início automático do overlay junto com a sessão (padrão XDG Autostart).

use std::{fs, io::ErrorKind, path::PathBuf};

use reticula_application::{Autostart, PortError};

/// Gerencia `~/.config/autostart/reticula-overlay.desktop`.
/// Habilitado = o arquivo existe.
pub struct DesktopFileAutostart {
    file: PathBuf,
    exec: PathBuf,
}

impl DesktopFileAutostart {
    pub fn new(file: PathBuf, exec: PathBuf) -> Self {
        Self { file, exec }
    }

    fn contents(&self) -> String {
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Retícula (overlay)\n\
             Comment=Mira sobreposta à tela\n\
             Exec={}\n\
             Terminal=false\n\
             NoDisplay=true\n\
             X-GNOME-Autostart-enabled=true\n",
            quote_exec(&self.exec.to_string_lossy())
        )
    }
}

/// Aplica as regras de aspas da chave `Exec` (Desktop Entry Specification).
fn quote_exec(program: &str) -> String {
    const RESERVED: &[char] = &[
        ' ', '\t', '\n', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(',
        ')', '`',
    ];
    if !program.contains(RESERVED) {
        return program.to_owned();
    }
    let mut out = String::with_capacity(program.len() + 2);
    out.push('"');
    for ch in program.chars() {
        match ch {
            '"' | '`' | '$' => {
                out.push('\\');
                out.push(ch);
            }
            // A barra é escapada pela regra de aspas e de novo pela regra
            // geral de strings do arquivo .desktop.
            '\\' => out.push_str("\\\\\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

impl Autostart for DesktopFileAutostart {
    fn is_enabled(&self) -> bool {
        self.file.exists()
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PortError> {
        if enabled {
            if let Some(dir) = self.file.parent() {
                fs::create_dir_all(dir).map_err(|e| {
                    PortError::Io(format!("não foi possível criar {}: {e}", dir.display()))
                })?;
            }
            fs::write(&self.file, self.contents()).map_err(|e| {
                PortError::Io(format!(
                    "não foi possível gravar {}: {e}",
                    self.file.display()
                ))
            })
        } else {
            match fs::remove_file(&self.file) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                Err(e) => Err(PortError::Io(format!(
                    "não foi possível remover {}: {e}",
                    self.file.display()
                ))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reticula-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("autostart").join("reticula-overlay.desktop")
    }

    #[test]
    fn enable_and_disable() {
        let file = temp_file("autostart");
        let a = DesktopFileAutostart::new(file.clone(), PathBuf::from("/usr/bin/reticula-overlay"));
        assert!(!a.is_enabled());

        a.set_enabled(true).unwrap();
        assert!(a.is_enabled());
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("Type=Application\n"));
        assert!(text.contains("Name=Retícula (overlay)\n"));
        assert!(text.contains("Exec=/usr/bin/reticula-overlay\n"));
        assert!(text.contains("X-GNOME-Autostart-enabled=true\n"));
        assert!(text.contains("NoDisplay=true\n"));

        a.set_enabled(false).unwrap();
        assert!(!a.is_enabled());
        // Desabilitar de novo não é erro.
        a.set_enabled(false).unwrap();
    }

    #[test]
    fn exec_with_spaces_is_quoted() {
        assert_eq!(
            quote_exec("/opt/minha pasta/overlay"),
            "\"/opt/minha pasta/overlay\""
        );
        assert_eq!(quote_exec("/usr/bin/overlay"), "/usr/bin/overlay");
        assert_eq!(quote_exec("/a b/$x"), "\"/a b/\\$x\"");
    }
}
