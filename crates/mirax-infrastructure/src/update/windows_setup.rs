//! Atualização no Windows: roda o instalador da release (`setup.exe`, Inno
//! Setup) em modo silencioso, desacoplado deste processo.
//!
//! O instalador precisa trocar `mirax.exe` e `mirax-overlay.exe`, que o
//! Windows mantém travados enquanto rodam. Por isso a instalação é
//! "entregue" ao `setup.exe` ([`InstallOutcome::Handoff`]): quem pediu a
//! atualização (bandeja ou editor) fecha logo em seguida, o próprio
//! instalador encerra o que ainda estiver aberto (`mirax.exe stop` e o
//! Gerenciador de Reinicialização do Windows) e, no fim, reabre o overlay.
//!
//! [`InstallOutcome::Handoff`]: mirax_application::InstallOutcome::Handoff

use std::{
    path::Path,
    process::{Command, Stdio},
};

use mirax_application::PortError;

use crate::os_process;

/// Parâmetros do Inno Setup para instalar sem perguntas nem janelas:
/// sem assistente, sem caixas de mensagem, sem reiniciar o Windows e sem o
/// aviso "Isto vai instalar…".
pub const SILENT_ARGS: [&str; 4] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"];

/// Argumentos completos: [`SILENT_ARGS`] + o registro da instalação em
/// `log` (útil para diagnosticar uma atualização que não concluiu).
pub fn setup_args(log: &Path) -> Vec<String> {
    let mut args: Vec<String> = SILENT_ARGS.iter().map(|s| s.to_string()).collect();
    args.push(format!("/LOG={}", log.display()));
    args
}

pub struct WindowsSetupInstaller;

impl WindowsSetupInstaller {
    /// Inicia `setup` (já conferido pelo SHA-256) e retorna sem esperar.
    pub fn launch(&self, setup: &Path) -> Result<(), PortError> {
        if !setup.is_absolute() {
            return Err(PortError::Format(
                "caminho do instalador deve ser absoluto".into(),
            ));
        }
        let log = setup.with_file_name("instalacao.log");
        let mut cmd = Command::new(setup);
        cmd.args(setup_args(&log))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Desacoplado: o instalador continua depois que este processo sair.
        os_process::detach(&mut cmd)
            .spawn()
            .map_err(|e| PortError::Io(format!("não foi possível iniciar o instalador: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_flags_and_log() {
        let args = setup_args(Path::new("C:/cache/0.2.0/instalacao.log"));
        assert_eq!(
            &args[..4],
            ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"]
        );
        assert_eq!(args[4], "/LOG=C:/cache/0.2.0/instalacao.log");
    }

    #[test]
    fn relative_path_is_refused() {
        assert!(matches!(
            WindowsSetupInstaller.launch(Path::new("setup.exe")),
            Err(PortError::Format(_))
        ));
    }
}
