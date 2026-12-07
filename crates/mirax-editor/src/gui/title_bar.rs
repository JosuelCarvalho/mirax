//! Barra de título nativa escura no Windows, qualquer que seja o tema do
//! sistema.
//!
//! O `ViewportCommand::SetTheme` do egui chega ao `Window::set_theme` do
//! winit 0.30, que no Windows usa `SetWindowTheme` e a API não documentada
//! `SetWindowCompositionAttribute(WCA_USEDARKMODECOLORS)`. Sem o app marcado
//! para modo escuro (outra API não documentada, do uxtheme), isso não muda a
//! barra de título no Windows 10. O caminho documentado é o atributo
//! `DWMWA_USE_IMMERSIVE_DARK_MODE` do DWM.

use eframe::CreationContext;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
};

/// Valor do atributo antes do Windows 10 20H1 (builds 17763–18363).
const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;

/// Liga a barra de título escura na janela do editor. Falhas são ignoradas:
/// no pior caso a barra fica com a cor padrão do sistema.
pub fn use_dark(cc: &CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as HWND;
    let enabled: BOOL = 1;
    let set = |attribute: u32| {
        // SAFETY: `hwnd` é a janela viva do editor; o ponteiro aponta para um
        // BOOL válido durante a chamada, com o tamanho informado.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&enabled as *const BOOL).cast(),
                std::mem::size_of::<BOOL>() as u32,
            )
        }
    };
    if set(DWMWA_USE_IMMERSIVE_DARK_MODE as u32) < 0
        && set(DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1) < 0
    {
        return;
    }
    // Faz o Windows redesenhar a área não-cliente já com a cor nova (se a
    // janela já estiver visível; antes de aparecer, não é preciso).
    // SAFETY: só repinta o quadro da janela; posição, tamanho e ordem ficam.
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
