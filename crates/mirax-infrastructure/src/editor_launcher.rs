//! Abre o editor gráfico (`mirax`) como processo independente.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    thread,
};

use mirax_application::{EditorLauncher, PortError};

use crate::os_process;

/// Nome do processo do editor (`/proc/<pid>/comm` no Linux, `mirax.exe` no
/// Windows). Comparado por igualdade exata: o overlay é `mirax-overlay`.
const EDITOR_NAME: &str = "mirax";

/// Lança o binário do editor desacoplado do processo atual. Instância
/// única: se já houver um editor rodando, não faz nada.
pub struct ProcessEditorLauncher {
    program: PathBuf,
}

impl ProcessEditorLauncher {
    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }

    fn is_editor_running() -> bool {
        os_process::any_alive_named(EDITOR_NAME)
    }
}

impl EditorLauncher for ProcessEditorLauncher {
    fn open(&self) -> Result<(), PortError> {
        if Self::is_editor_running() {
            return Ok(());
        }
        let mut cmd = Command::new(&self.program);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Grupo próprio: sinais destinados ao overlay não atingem o editor
        // (no Windows, também sem janela de console).
        let mut child = os_process::detach(&mut cmd).spawn().map_err(|e| {
            PortError::Io(format!(
                "não foi possível abrir o editor ({}): {e}",
                self.program.display()
            ))
        })?;
        // Recolhe o processo quando ele terminar, evitando zumbis.
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_program_is_io_error() {
        // Só faz sentido se nenhum editor real estiver aberto na máquina.
        if ProcessEditorLauncher::is_editor_running() {
            return;
        }
        let launcher =
            ProcessEditorLauncher::new(PathBuf::from("/caminho/inexistente/mirax-editor-de-teste"));
        assert!(matches!(launcher.open(), Err(PortError::Io(_))));
    }
}
