//! Consultas e ações sobre processos que dependem do sistema operacional,
//! usadas pelos adaptadores que lidam com o overlay e o editor
//! (`pid_file`, `process`, `editor_launcher`, atualizador).
//!
//! - Linux: `/proc` ([`crate::procfs`]), `kill` e `process_group(0)`;
//! - Windows: API Win32 (`OpenProcess`, `QueryFullProcessImageNameW`,
//!   `CreateToolhelp32Snapshot`, `TerminateProcess`) e processos criados
//!   sem console (`CREATE_NO_WINDOW`).
//!
//! Os adaptadores chamam só as funções deste módulo; a escolha da
//! implementação é feita aqui, uma única vez, por `#[cfg]`.

use std::process::Command;

use mirax_application::PortError;

pub(crate) use imp::{any_alive_named, is_alive_named, terminate};

/// Configura `cmd` para rodar desacoplado do processo atual:
/// - Linux: grupo de processos próprio (sinais do terminal não o atingem);
/// - Windows: grupo próprio e sem janela de console (nada "pisca" na tela).
pub(crate) fn detach(cmd: &mut Command) -> &mut Command {
    imp::detach(cmd)
}

/// `true` se `file` (nome ou caminho de um executável) é o programa `name`.
///
/// No Windows a comparação ignora maiúsculas e o sufixo `.exe`
/// (`C:\…\Mirax-Overlay.EXE` corresponde a `mirax-overlay`). Função pura,
/// testada em qualquer plataforma.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn windows_exe_matches(file: &str, name: &str) -> bool {
    let base = file.rsplit(['\\', '/']).next().unwrap_or(file);
    let stem = match base.len().checked_sub(4) {
        Some(cut) if base.is_char_boundary(cut) && base[cut..].eq_ignore_ascii_case(".exe") => {
            &base[..cut]
        }
        _ => base,
    };
    stem.eq_ignore_ascii_case(name)
}

#[cfg(unix)]
mod imp {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    use super::PortError;
    use crate::procfs;

    /// O processo `pid` existe, não é zumbi e se chama exatamente `name`
    /// (`/proc/<pid>/comm`; o kernel trunca em 15 bytes).
    pub(crate) fn is_alive_named(pid: u32, name: &str) -> bool {
        procfs::comm(pid).is_some_and(|comm| comm == name) && procfs::is_alive(pid)
    }

    pub(crate) fn any_alive_named(name: &str) -> bool {
        procfs::any_alive_named(name)
    }

    /// Envia SIGTERM com `kill`. `Ok(false)` se o comando falhou.
    pub(crate) fn terminate(pid: u32) -> Result<bool, PortError> {
        let status = Command::new("kill")
            .arg(pid.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| PortError::Io(format!("não foi possível executar `kill`: {e}")))?;
        Ok(status.success())
    }

    pub(crate) fn detach(cmd: &mut Command) -> &mut Command {
        cmd.process_group(0)
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, STILL_ACTIVE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
        CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    use super::{windows_exe_matches, PortError};

    /// Handle de processo fechado automaticamente.
    struct Process(HANDLE);

    impl Process {
        fn open(pid: u32, access: u32) -> Option<Self> {
            // SAFETY: chamada FFI sem ponteiros; um handle nulo indica falha.
            let h = unsafe { OpenProcess(access, 0, pid) };
            (!h.is_null()).then_some(Self(h))
        }

        fn is_running(&self) -> bool {
            let mut code = 0u32;
            // SAFETY: `self.0` é um handle válido aberto com QUERY_LIMITED.
            let ok = unsafe { GetExitCodeProcess(self.0, &mut code) } != 0;
            ok && code == STILL_ACTIVE as u32
        }

        fn image_path(&self) -> Option<String> {
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` tem `len` u16 disponíveis; a API grava `len` de volta.
            let ok = unsafe {
                QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
            } != 0;
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: handle obtido de OpenProcess e fechado uma única vez.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// O processo `pid` está rodando e o executável é `name.exe`? Confere
    /// o caminho da imagem: um PID reciclado por outro programa não conta.
    pub(crate) fn is_alive_named(pid: u32, name: &str) -> bool {
        Process::open(pid, PROCESS_QUERY_LIMITED_INFORMATION).is_some_and(|p| {
            p.is_running()
                && p.image_path()
                    .is_some_and(|path| windows_exe_matches(&path, name))
        })
    }

    /// Há algum processo `name.exe` rodando (de qualquer pasta)?
    pub(crate) fn any_alive_named(name: &str) -> bool {
        // SAFETY: instantâneo da lista de processos; fechado no fim.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        // SAFETY: PROCESSENTRY32W é POD; dwSize precisa ser preenchido.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        // SAFETY: `snap` é válido e `entry` tem dwSize correto.
        let mut ok = unsafe { Process32FirstW(snap, &mut entry) } != 0;
        while ok {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if windows_exe_matches(&exe, name) && is_alive_named(entry.th32ProcessID, name) {
                found = true;
                break;
            }
            // SAFETY: idem.
            ok = unsafe { Process32NextW(snap, &mut entry) } != 0;
        }
        // SAFETY: handle do instantâneo, fechado uma única vez.
        unsafe { CloseHandle(snap) };
        found
    }

    /// Encerra o processo (`TerminateProcess`). `Ok(false)` se não deu.
    pub(crate) fn terminate(pid: u32) -> Result<bool, PortError> {
        let Some(p) = Process::open(pid, PROCESS_TERMINATE) else {
            return Ok(false);
        };
        // SAFETY: handle válido aberto com PROCESS_TERMINATE.
        Ok(unsafe { TerminateProcess(p.0, 1) } != 0)
    }

    pub(crate) fn detach(cmd: &mut Command) -> &mut Command {
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_exe_names_ignore_case_dir_and_suffix() {
        assert!(windows_exe_matches(
            r"C:\Users\Ana\AppData\Local\Programs\Mirax\mirax-overlay.exe",
            "mirax-overlay"
        ));
        assert!(windows_exe_matches("MIRAX.EXE", "mirax"));
        assert!(windows_exe_matches("mirax", "mirax"));
        assert!(!windows_exe_matches("mirax-overlay.exe", "mirax"));
        assert!(!windows_exe_matches(r"C:\x\mirax.exe.bak", "mirax"));
        assert!(!windows_exe_matches("notepad.exe", "mirax"));
        // Sem pânico com nomes curtos ou não ASCII.
        assert!(!windows_exe_matches("ã", "mirax"));
        assert!(!windows_exe_matches("", "mirax"));
    }
}
