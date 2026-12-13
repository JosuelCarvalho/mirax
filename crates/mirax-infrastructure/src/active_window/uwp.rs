//! Apps UWP (Calculadora, Configurações…) rodam dentro de uma janela do
//! `ApplicationFrameHost.exe`; o processo real do app é dono de uma janela
//! filha da classe `Windows.UI.Core.CoreWindow`. Aqui fica só a escolha,
//! pura, para ser testável fora do Windows.

/// Processo dono da moldura dos apps UWP.
pub(super) const FRAME_HOST: &str = "ApplicationFrameHost.exe";
/// Classe da janela filha que pertence ao processo real do app.
pub(super) const CORE_WINDOW_CLASS: &str = "Windows.UI.Core.CoreWindow";

/// O executável é o hospedeiro de molduras UWP? (Windows ignora maiúsculas.)
pub(super) fn is_frame_host(exe: &str) -> bool {
    exe.eq_ignore_ascii_case(FRAME_HOST)
}

/// Dentre as janelas filhas `(classe, pid)`, o pid do primeiro
/// `CoreWindow` que não é o do próprio hospedeiro.
pub(super) fn pick_core_window_pid<'a>(
    host_pid: u32,
    children: impl IntoIterator<Item = (&'a str, u32)>,
) -> Option<u32> {
    children
        .into_iter()
        .find(|&(class, pid)| class == CORE_WINDOW_CLASS && pid != 0 && pid != host_pid)
        .map(|(_, pid)| pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_frame_host_ignoring_case() {
        assert!(is_frame_host("ApplicationFrameHost.exe"));
        assert!(is_frame_host("applicationframehost.EXE"));
        assert!(!is_frame_host("cs2.exe"));
    }

    #[test]
    fn picks_core_window_of_another_process() {
        let children = [
            ("Qualquer", 50),
            (CORE_WINDOW_CLASS, 10),
            (CORE_WINDOW_CLASS, 77),
        ];
        assert_eq!(pick_core_window_pid(10, children), Some(77));
    }

    #[test]
    fn none_without_a_foreign_core_window() {
        assert_eq!(pick_core_window_pid(10, []), None);
        assert_eq!(pick_core_window_pid(10, [("Outra", 99)]), None);
        assert_eq!(pick_core_window_pid(10, [(CORE_WINDOW_CLASS, 10)]), None);
        assert_eq!(pick_core_window_pid(10, [(CORE_WINDOW_CLASS, 0)]), None);
    }
}
