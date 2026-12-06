//! Abre o editor gráfico (`reticula`) como processo independente.

use std::{
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
};

use reticula_application::{EditorLauncher, PortError};

use crate::procfs;

/// Nome do processo do editor em `/proc/<pid>/comm`. Comparado por
/// igualdade exata: o overlay aparece como `reticula-overla`.
const EDITOR_COMM: &str = "reticula";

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
        procfs::any_alive_named(EDITOR_COMM)
    }
}

impl EditorLauncher for ProcessEditorLauncher {
    fn open(&self) -> Result<(), PortError> {
        if Self::is_editor_running() {
            return Ok(());
        }
        let mut child = Command::new(&self.program)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Grupo próprio: sinais destinados ao overlay não atingem o editor.
            .process_group(0)
            .spawn()
            .map_err(|e| {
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
        let launcher = ProcessEditorLauncher::new(PathBuf::from(
            "/caminho/inexistente/reticula-editor-de-teste",
        ));
        assert!(matches!(launcher.open(), Err(PortError::Io(_))));
    }
}
