//! Consultas mínimas a `/proc` (Linux), compartilhadas pelos adaptadores
//! que precisam saber se um processo da Retícula está vivo.

use std::{fs, path::Path};

/// Nome do processo (`/proc/<pid>/comm`, truncado pelo kernel em 15 bytes).
pub(crate) fn comm(pid: u32) -> Option<String> {
    fs::read_to_string(Path::new("/proc").join(pid.to_string()).join("comm"))
        .ok()
        .map(|c| c.trim_end().to_owned())
}

/// O processo existe e não é zumbi/morto?
pub(crate) fn is_alive(pid: u32) -> bool {
    // Formato de /proc/<pid>/stat: "pid (comm) estado ...". O comm pode
    // conter espaços e parênteses, então procuramos o último ')'.
    let state = fs::read_to_string(Path::new("/proc").join(pid.to_string()).join("stat"))
        .ok()
        .and_then(|stat| {
            let rest = &stat[stat.rfind(')')? + 1..];
            rest.trim_start().chars().next()
        });
    !matches!(state, Some('Z') | Some('X') | None)
}

/// PIDs de todos os processos visíveis em `/proc`.
pub(crate) fn pids() -> Vec<u32> {
    fs::read_dir("/proc")
        .map(|dir| {
            dir.flatten()
                .filter_map(|e| e.file_name().to_str()?.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// Há algum processo vivo cujo `comm` é exatamente `name`?
pub(crate) fn any_alive_named(name: &str) -> bool {
    pids()
        .into_iter()
        .any(|pid| comm(pid).as_deref() == Some(name) && is_alive(pid))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn current_process_is_listed_and_alive() {
        let me = std::process::id();
        assert!(pids().contains(&me));
        assert!(is_alive(me));
        let name = comm(me).expect("comm do próprio processo");
        assert!(any_alive_named(&name));
    }

    #[test]
    fn unknown_pid_and_name() {
        // Acima do máximo do kernel (2^22): nunca existe.
        assert!(!is_alive(4_194_305));
        assert_eq!(comm(4_194_305), None);
        assert!(!any_alive_named("nenhum-processo-com-este-nome"));
    }
}
