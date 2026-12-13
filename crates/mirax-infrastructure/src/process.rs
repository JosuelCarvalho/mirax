//! Controle do processo de overlay a partir do editor, via arquivo de PID.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use mirax_application::{OverlayProcess, PortError};

use crate::os_process;
use crate::pid_file::{is_live_overlay, read_live_pid};

/// Quanto tempo esperar o overlay aparecer/sumir após iniciar/parar.
const WAIT: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(50);

/// Inicia e encerra o binário do overlay; descobre se está rodando lendo o
/// arquivo de PID que o próprio overlay mantém.
pub struct PidFileOverlayProcess {
    pid_file: PathBuf,
    program: PathBuf,
}

impl PidFileOverlayProcess {
    pub fn new(pid_file: PathBuf, program: PathBuf) -> Self {
        Self { pid_file, program }
    }

    /// Espera até `cond` ser verdadeira ou o tempo acabar.
    fn wait_until(cond: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + WAIT;
        loop {
            if cond() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(POLL);
        }
    }
}

impl OverlayProcess for PidFileOverlayProcess {
    fn is_running(&self) -> bool {
        read_live_pid(&self.pid_file).is_some()
    }

    fn start(&self) -> Result<(), PortError> {
        if self.is_running() {
            return Ok(());
        }
        let mut cmd = Command::new(&self.program);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Grupo próprio: sinais enviados ao terminal do editor não o atingem
        // (no Windows, também sem janela de console).
        let mut child = os_process::detach(&mut cmd).spawn().map_err(|e| {
            PortError::Io(format!(
                "não foi possível iniciar o overlay ({}): {e}",
                self.program.display()
            ))
        })?;

        // Recolhe o processo quando ele terminar, evitando zumbis.
        thread::spawn(move || {
            let _ = child.wait();
        });

        // O overlay cria o arquivo de PID ao subir; não aparecer a tempo não é
        // erro (a inicialização pode ser lenta).
        Self::wait_until(|| self.is_running());
        Ok(())
    }

    fn cleanup_stale(&self) {
        if read_live_pid(&self.pid_file).is_some() {
            return;
        }
        let _ = std::fs::remove_file(&self.pid_file);
        let _ = std::fs::remove_file(self.pid_file.with_file_name("mirax-hotkeys.json"));
    }

    fn stop(&self) -> Result<(), PortError> {
        let Some(pid) = read_live_pid(&self.pid_file) else {
            return Ok(());
        };
        let alive = move || is_live_overlay(pid);

        // 1) Pedido educado: o overlay encerra sozinho (e limpo) quando o
        //    arquivo de PID some, pois o verifica a cada ~150 ms.
        match std::fs::remove_file(&self.pid_file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(PortError::Io(format!(
                    "não foi possível remover {}: {e}",
                    self.pid_file.display()
                )))
            }
        }
        if Self::wait_until(|| !alive()) {
            return Ok(());
        }

        // 2) Ainda vivo: SIGTERM (Linux) ou TerminateProcess (Windows).
        let terminated = os_process::terminate(pid)?;
        if !terminated && alive() {
            return Err(PortError::Io(format!(
                "não foi possível encerrar o overlay (PID {pid})"
            )));
        }
        Self::wait_until(|| !alive());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn not_running_without_pid_file() {
        let dir = temp_dir("proc-none");
        let p = PidFileOverlayProcess::new(dir.join("nada.pid"), dir.join("nada"));
        assert!(!p.is_running());
        assert!(p.stop().is_ok());
    }

    #[test]
    fn cleanup_stale_removes_dead_overlay_files() {
        let dir = temp_dir("proc-stale");
        let (pid, hk) = (dir.join("mirax.pid"), dir.join("mirax-hotkeys.json"));
        std::fs::write(&pid, "999999999").unwrap();
        std::fs::write(&hk, "{}").unwrap();
        let p = PidFileOverlayProcess::new(pid.clone(), dir.join("nada"));
        p.cleanup_stale();
        assert!(!pid.exists() && !hk.exists());
    }

    #[test]
    fn start_with_missing_program_is_io_error() {
        let dir = temp_dir("proc-missing");
        let p = PidFileOverlayProcess::new(dir.join("x.pid"), dir.join("programa-inexistente"));
        assert!(matches!(p.start(), Err(PortError::Io(_))));
    }
}
