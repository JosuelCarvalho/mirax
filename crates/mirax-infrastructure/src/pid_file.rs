//! Arquivo de PID do overlay: garante uma única instância e permite que o
//! editor descubra se o overlay está rodando.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::os_process;

/// Nome do processo do overlay: `/proc/<pid>/comm` no Linux (o kernel trunca
/// em 15 caracteres; "mirax-overlay" cabe inteiro, então a comparação é
/// exata) ou o executável `mirax-overlay.exe` no Windows.
const OVERLAY_NAME: &str = "mirax-overlay";

/// Guarda RAII: enquanto existir, o arquivo de PID aponta para este processo.
/// Ao ser descartado, remove o arquivo.
#[derive(Debug)]
pub struct PidFile {
    path: PathBuf,
    pid: u32,
}

impl PidFile {
    /// Registra o processo atual como o overlay em execução.
    ///
    /// Falha com [`io::ErrorKind::AlreadyExists`] se outro overlay vivo já
    /// estiver registrado. Arquivos órfãos (processo morto ou PID reciclado
    /// por outro programa) são sobrescritos.
    pub fn acquire(path: &Path) -> io::Result<PidFile> {
        let pid = std::process::id();
        if let Some(other) = read_live_pid(path) {
            if other != pid {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("o overlay já está em execução (PID {other})"),
                ));
            }
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, format!("{pid}\n"))?;
        Ok(PidFile {
            path: path.to_path_buf(),
            pid,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        // Só remove se o arquivo ainda for nosso.
        if read_pid(&self.path) == Some(self.pid) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// PID registrado no arquivo, se pertencer a um overlay vivo.
pub fn read_live_pid(path: &Path) -> Option<u32> {
    read_pid(path).filter(|&pid| is_live_overlay(pid))
}

fn read_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path)
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|&pid| pid > 0)
}

/// O processo existe, não é zumbi e é um overlay do Mirax?
pub(crate) fn is_live_overlay(pid: u32) -> bool {
    os_process::is_alive_named(pid, OVERLAY_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("overlay.pid")
    }

    #[test]
    fn acquire_writes_pid_and_drop_removes_it() {
        let path = temp_file("pid-acquire");
        let guard = PidFile::acquire(&path).unwrap();
        assert_eq!(read_pid(&path), Some(std::process::id()));
        drop(guard);
        assert!(!path.exists());
    }

    #[test]
    fn stale_file_is_overwritten() {
        let path = temp_file("pid-stale");
        // PID acima do máximo do kernel (2^22): nunca está vivo.
        fs::write(&path, "4194305\n").unwrap();
        assert_eq!(read_live_pid(&path), None);
        let _guard = PidFile::acquire(&path).unwrap();
        assert_eq!(read_pid(&path), Some(std::process::id()));
    }

    #[test]
    fn live_process_with_other_name_is_not_an_overlay() {
        let path = temp_file("pid-other");
        // O próprio processo de teste está vivo, mas não se chama mirax-overlay.
        fs::write(&path, format!("{}", std::process::id())).unwrap();
        assert_eq!(read_live_pid(&path), None);
    }

    #[test]
    fn garbage_and_missing_files_are_ignored() {
        let path = temp_file("pid-garbage");
        fs::write(&path, "abc").unwrap();
        assert_eq!(read_live_pid(&path), None);
        assert_eq!(read_live_pid(&path.with_file_name("nada.pid")), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn live_overlay_blocks_acquire() {
        use std::process::{Command, Stdio};

        let sleep = Path::new("/bin/sleep");
        if !sleep.exists() {
            return;
        }
        let dir = temp_file("pid-live").parent().unwrap().to_path_buf();
        let fake = dir.join("mirax-overlay");
        fs::copy(sleep, &fake).unwrap();

        // Outro teste pode estar criando processos ao mesmo tempo, o que às
        // vezes gera ETXTBSY logo após a cópia: tenta algumas vezes.
        let mut child = None;
        for _ in 0..20 {
            match Command::new(&fake).arg("30").stdin(Stdio::null()).spawn() {
                Ok(c) => {
                    child = Some(c);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        let mut child = child.expect("não foi possível iniciar o processo falso");

        let pid = child.id();
        let path = dir.join("overlay.pid");
        fs::write(&path, format!("{pid}")).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(read_live_pid(&path), Some(pid));
            let err = PidFile::acquire(&path).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        }));
        let _ = child.kill();
        let _ = child.wait();
        result.unwrap();
    }
}
