//! Recuperação do ambiente da sessão gráfica.
//!
//! Ao abrir o Mirax pelo menu de aplicativos, o COSMIC o inicia como uma
//! unidade de usuário do systemd (`app-mirax@….service`) cujo ambiente pode
//! não ter `WAYLAND_DISPLAY`. Sem essa variável nem o winit (editor) nem o
//! cliente Wayland do overlay conseguem se conectar ao compositor.
//!
//! [`ensure_wayland_display`] procura o socket do compositor em
//! `$XDG_RUNTIME_DIR` (ou `/run/user/<uid>`) e exporta `WAYLAND_DISPLAY`
//! para o próprio processo — e, por herança, para os filhos que ele iniciar
//! (overlay, editor, reinício após atualização).
//!
//! Decisão: a busca acontece sempre que `WAYLAND_DISPLAY` e `WAYLAND_SOCKET`
//! estão ausentes, **mesmo que `DISPLAY` exista**. O overlay só funciona em
//! Wayland (`wlr-layer-shell`) e o editor também prefere Wayland; com X11
//! (XWayland) disponível mas Wayland não exportado, conectar-se ao
//! compositor nativo é o comportamento correto.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

/// Entrada de diretório relevante para a escolha do socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEntry {
    pub name: String,
    pub is_socket: bool,
}

/// Resultado de [`ensure_wayland_display`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandEnv {
    /// `WAYLAND_DISPLAY` ou `WAYLAND_SOCKET` já estavam definidos.
    AlreadySet,
    /// `WAYLAND_DISPLAY` foi definido com o socket encontrado.
    Discovered(String),
    /// Nenhum socket Wayland foi encontrado.
    NotFound,
}

/// Escolhe o socket Wayland entre as entradas de `$XDG_RUNTIME_DIR`.
///
/// Considera apenas sockets Unix chamados `wayland-N` (N decimal). Prefere os
/// que têm o `wayland-N.lock` correspondente (criado pelo compositor dono do
/// socket); entre eles, o de menor N. Determinístico para a mesma listagem.
pub fn choose_wayland_socket(entries: &[RuntimeEntry]) -> Option<String> {
    let has_lock = |name: &str| {
        let lock = format!("{name}.lock");
        entries.iter().any(|e| e.name == lock)
    };
    entries
        .iter()
        .filter(|e| e.is_socket)
        .filter_map(|e| {
            let n: u32 = e
                .name
                .strip_prefix("wayland-")
                .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))?
                .parse()
                .ok()?;
            Some((!has_lock(&e.name), n, e.name.clone()))
        })
        .min()
        .map(|(_, _, name)| name)
}

/// Garante `WAYLAND_DISPLAY` no ambiente do processo, procurando o socket do
/// compositor quando a sessão não o exportou.
///
/// Usa `std::env::set_var`: chame no início de `main`, enquanto o processo
/// ainda tem uma única thread (antes de bandeja, GUI ou qualquer spawn).
pub fn ensure_wayland_display() -> WaylandEnv {
    if is_set("WAYLAND_DISPLAY") || is_set("WAYLAND_SOCKET") {
        return WaylandEnv::AlreadySet;
    }
    let Some(dir) = runtime_dir() else {
        return WaylandEnv::NotFound;
    };
    match choose_wayland_socket(&list_entries(&dir)) {
        Some(name) => {
            // Se XDG_RUNTIME_DIR também faltava, a libwayland precisa dele
            // para resolver um WAYLAND_DISPLAY relativo.
            if !is_set("XDG_RUNTIME_DIR") {
                env::set_var("XDG_RUNTIME_DIR", &dir);
            }
            env::set_var("WAYLAND_DISPLAY", &name);
            WaylandEnv::Discovered(name)
        }
        None => WaylandEnv::NotFound,
    }
}

fn is_set(var: &str) -> bool {
    env::var_os(var).is_some_and(|v| !v.is_empty())
}

/// `$XDG_RUNTIME_DIR`, ou `/run/user/<uid>` se ausente.
fn runtime_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    // UID do processo sem libc: dono de /proc/self.
    let uid = fs::metadata("/proc/self").ok()?.uid();
    Some(PathBuf::from(format!("/run/user/{uid}")))
}

fn list_entries(dir: &Path) -> Vec<RuntimeEntry> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let name = OsStr::to_str(&name)?.to_owned();
            if !name.starts_with("wayland-") {
                return None;
            }
            let is_socket = e.file_type().is_ok_and(|t| t.is_socket());
            Some(RuntimeEntry { name, is_socket })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sock(name: &str) -> RuntimeEntry {
        RuntimeEntry {
            name: name.into(),
            is_socket: true,
        }
    }

    fn file(name: &str) -> RuntimeEntry {
        RuntimeEntry {
            name: name.into(),
            is_socket: false,
        }
    }

    #[test]
    fn lista_vazia_nao_escolhe_nada() {
        assert_eq!(choose_wayland_socket(&[]), None);
    }

    #[test]
    fn escolhe_socket_com_lock() {
        let entries = [sock("wayland-1"), file("wayland-1.lock")];
        assert_eq!(
            choose_wayland_socket(&entries).as_deref(),
            Some("wayland-1")
        );
    }

    #[test]
    fn ignora_lock_e_arquivos_que_nao_sao_socket() {
        let entries = [
            file("wayland-0"),
            file("wayland-0.lock"),
            file("wayland-2.lock"),
        ];
        assert_eq!(choose_wayland_socket(&entries), None);
    }

    #[test]
    fn ignora_nomes_fora_do_padrao() {
        let entries = [sock("wayland-"), sock("wayland-x"), sock("wayland-1-extra")];
        assert_eq!(choose_wayland_socket(&entries), None);
    }

    #[test]
    fn prefere_socket_com_lock_mesmo_com_n_maior() {
        let entries = [sock("wayland-0"), sock("wayland-3"), file("wayland-3.lock")];
        assert_eq!(
            choose_wayland_socket(&entries).as_deref(),
            Some("wayland-3")
        );
    }

    #[test]
    fn entre_iguais_escolhe_menor_n_numericamente() {
        let entries = [
            sock("wayland-10"),
            file("wayland-10.lock"),
            sock("wayland-2"),
            file("wayland-2.lock"),
        ];
        assert_eq!(
            choose_wayland_socket(&entries).as_deref(),
            Some("wayland-2")
        );
    }

    #[test]
    fn sem_lock_usa_menor_n() {
        let entries = [sock("wayland-5"), sock("wayland-4")];
        assert_eq!(
            choose_wayland_socket(&entries).as_deref(),
            Some("wayland-4")
        );
    }
}
