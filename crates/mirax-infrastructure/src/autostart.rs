//! Início automático do overlay junto com a sessão (padrão XDG Autostart).

use std::{fs, io::ErrorKind, path::PathBuf};

use mirax_application::{Autostart, PortError};

/// Gerencia `~/.config/autostart/mirax-overlay.desktop`.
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
             Name=Mirax (overlay)\n\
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
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("autostart").join("mirax-overlay.desktop")
    }

    #[test]
    fn enable_and_disable() {
        let file = temp_file("autostart");
        let a = DesktopFileAutostart::new(file.clone(), PathBuf::from("/usr/bin/mirax-overlay"));
        assert!(!a.is_enabled());

        a.set_enabled(true).unwrap();
        assert!(a.is_enabled());
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("Type=Application\n"));
        assert!(text.contains("Name=Mirax (overlay)\n"));
        assert!(text.contains("Exec=/usr/bin/mirax-overlay\n"));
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

/// Linha de comando gravada no valor `Run` do registro: o caminho do
/// executável sempre entre aspas (pode ter espaços, ex.: `C:\Users\Ana Maria`).
pub fn windows_run_command(exe: &str) -> String {
    format!("\"{}\"", exe.trim_matches('"'))
}

/// Chave do registro com os programas iniciados junto com a sessão do usuário.
pub const WINDOWS_RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Nome do valor em [`WINDOWS_RUN_KEY`]. O instalador (Inno Setup) usa o
/// mesmo nome na opção "Iniciar com o Windows" e o remove ao desinstalar.
pub const WINDOWS_RUN_VALUE: &str = "Mirax";

/// Início automático no Windows: valor `Mirax` em
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` apontando para
/// `mirax-overlay.exe`. Habilitado = o valor existe. Sem privilégios de
/// administrador (só o usuário atual).
#[cfg(windows)]
pub struct RegistryRunAutostart {
    exec: PathBuf,
}

#[cfg(windows)]
impl RegistryRunAutostart {
    pub fn new(exec: PathBuf) -> Self {
        Self { exec }
    }
}

#[cfg(windows)]
impl Autostart for RegistryRunAutostart {
    fn is_enabled(&self) -> bool {
        crate::win_registry::read_user_string(WINDOWS_RUN_KEY, WINDOWS_RUN_VALUE)
            .is_some_and(|v| !v.trim().is_empty())
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), PortError> {
        let result = if enabled {
            crate::win_registry::write_user_string(
                WINDOWS_RUN_KEY,
                WINDOWS_RUN_VALUE,
                &windows_run_command(&self.exec.to_string_lossy()),
            )
        } else {
            crate::win_registry::delete_user_value(WINDOWS_RUN_KEY, WINDOWS_RUN_VALUE)
        };
        result.map_err(|e| {
            PortError::Io(format!(
                "não foi possível alterar o início automático no registro: {e}"
            ))
        })
    }
}

#[cfg(test)]
mod windows_tests {
    use super::*;

    #[test]
    fn run_command_is_always_quoted() {
        assert_eq!(
            windows_run_command(
                r"C:\Users\Ana Maria\AppData\Local\Programs\Mirax\mirax-overlay.exe"
            ),
            r#""C:\Users\Ana Maria\AppData\Local\Programs\Mirax\mirax-overlay.exe""#
        );
        assert_eq!(windows_run_command(r#""C:\x\y.exe""#), r#""C:\x\y.exe""#);
    }
}
