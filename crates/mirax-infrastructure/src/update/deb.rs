//! Instala o `.deb` da release com `pkexec apt-get` (pede a senha pela
//! janela de autenticação do sistema — polkit).

use std::{path::Path, process::Command};

use mirax_application::PortError;

pub struct DebInstaller;

impl DebInstaller {
    pub fn install(&self, deb: &Path) -> Result<(), PortError> {
        if !deb.is_absolute() {
            return Err(PortError::Format(
                "caminho do pacote deve ser absoluto".into(),
            ));
        }
        let status = Command::new("pkexec")
            .args(["apt-get", "install", "-y", "--allow-downgrades"])
            .arg(deb)
            .status()
            .map_err(|e| {
                PortError::Io(format!(
                    "não foi possível pedir permissão de administrador (pkexec): {e}"
                ))
            })?;
        match status.code() {
            Some(0) => Ok(()),
            // 126/127: o usuário cancelou ou não autorizou no polkit.
            Some(126) | Some(127) => Err(PortError::Io("instalação cancelada".into())),
            _ => Err(PortError::Io(format!(
                "o instalador de pacotes falhou ({status})"
            ))),
        }
    }
}
