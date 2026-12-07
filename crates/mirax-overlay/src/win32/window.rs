//! Janela do overlay no Windows: sem borda, sempre no topo, transparente
//! aos cliques e fora da barra de tarefas/Alt+Tab, com alfa por pixel via
//! `UpdateLayeredWindow`.
//!
//! O quadro ([`Frame`]) já vem em B,G,R,A com alfa pré-multiplicado — o
//! mesmo formato de um DIB de 32 bits que `UpdateLayeredWindow` espera com
//! `AC_SRC_ALPHA` —, então os bytes são copiados sem conversão. O
//! deslocamento da mira já está embutido na imagem (o centro da imagem é o
//! centro da tela); a janela só é centralizada no monitor principal.

use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    MonitorFromPoint, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SetWindowPos, ShowWindow, UpdateLayeredWindow, HWND_TOPMOST,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::{wide, Win32Error, WindowClass};
use crate::frame::Frame;

/// Estilos estendidos do overlay:
/// - `LAYERED` + `TRANSPARENT`: alfa por pixel e cliques passam através;
/// - `TOPMOST`: acima das janelas comuns (inclusive jogos em janela/sem borda);
/// - `TOOLWINDOW`: fora da barra de tarefas e do Alt+Tab;
/// - `NOACTIVATE`: nunca rouba o foco do jogo.
const EX_STYLE: u32 =
    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

pub struct OverlayWindow {
    hwnd: HWND,
    /// Último quadro exibido (para reposicionar quando a tela muda).
    frame: Frame,
    shown: bool,
}

impl OverlayWindow {
    pub fn create(class: &WindowClass) -> Result<Self, Win32Error> {
        let title = wide("Mirax (mira)");
        // SAFETY: classe registrada; demais ponteiros nulos/válidos.
        let hwnd = unsafe {
            CreateWindowExW(
                EX_STYLE,
                class.name(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                2,
                2,
                ptr::null_mut(),
                ptr::null_mut(),
                class.instance(),
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(Win32Error::last("CreateWindowExW (overlay)"));
        }
        Ok(Self {
            hwnd,
            frame: Frame::transparent(2, 2),
            shown: false,
        })
    }

    /// Exibe um quadro, centralizado no monitor principal.
    pub fn present(&mut self, frame: Frame) {
        self.frame = frame.non_empty();
        self.draw();
    }

    /// Recentraliza o último quadro (resolução, escala ou monitor principal mudou).
    pub fn reposition(&mut self) {
        self.draw();
    }

    /// Reafirma "sempre no topo": jogos e outras janelas TOPMOST podem
    /// passar por cima com o tempo. Não ativa nem move a janela.
    pub fn raise(&self) {
        // SAFETY: janela válida enquanto `self` existir.
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        };
    }

    fn draw(&mut self) {
        let (w, h) = (self.frame.width as i32, self.frame.height as i32);
        let origin = centered_origin(primary_monitor(), (w, h));
        if let Err(e) = self.update_layered(origin, w, h) {
            eprintln!("mirax-overlay: falha ao desenhar a mira: {e}");
            return;
        }
        if !self.shown {
            // SAFETY: janela válida; SHOWNOACTIVATE não tira o foco de ninguém.
            unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
            self.raise();
        }
    }

    fn update_layered(&self, origin: POINT, w: i32, h: i32) -> Result<(), Win32Error> {
        // SAFETY: sequência GDI clássica; todo objeto criado é liberado no
        // fim, e `bits` aponta para w*h*4 bytes do DIB enquanto ele existir.
        unsafe {
            let screen = GetDC(ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Altura negativa: linhas de cima para baixo, como o Frame.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = ptr::null_mut();
            let dib = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            let result = if dib.is_null() || bits.is_null() {
                Err(Win32Error::last("CreateDIBSection"))
            } else {
                let len = (w as usize) * (h as usize) * 4;
                let src = &self.frame.argb[..len.min(self.frame.argb.len())];
                ptr::copy_nonoverlapping(src.as_ptr(), bits.cast::<u8>(), src.len());
                let old = SelectObject(mem, dib);
                let size = SIZE { cx: w, cy: h };
                let zero = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let ok = UpdateLayeredWindow(
                    self.hwnd, screen, &origin, &size, mem, &zero, 0, &blend, ULW_ALPHA,
                ) != 0;
                SelectObject(mem, old);
                if ok {
                    Ok(())
                } else {
                    Err(Win32Error::last("UpdateLayeredWindow"))
                }
            };
            if !dib.is_null() {
                DeleteObject(dib);
            }
            DeleteDC(mem);
            ReleaseDC(ptr::null_mut(), screen);
            result
        }
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        // SAFETY: janela criada por nós, destruída uma única vez.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Retângulo `(esquerda, topo, direita, base)` do monitor principal, em
/// pixels físicos (o processo é "per-monitor DPI aware").
fn primary_monitor() -> (i32, i32, i32, i32) {
    // SAFETY: MONITORINFO com cbSize preenchido; o monitor sempre existe
    // com MONITOR_DEFAULTTOPRIMARY.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let r = info.rcMonitor;
            (r.left, r.top, r.right, r.bottom)
        } else {
            (0, 0, 1920, 1080)
        }
    }
}

/// Canto superior esquerdo para centralizar `size` no retângulo `monitor`
/// (mesma conta do compositor Wayland sem âncoras).
fn centered_origin(monitor: (i32, i32, i32, i32), size: (i32, i32)) -> POINT {
    let (left, top, right, bottom) = monitor;
    POINT {
        x: left + (right - left - size.0) / 2,
        y: top + (bottom - top - size.1) / 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_on_monitor() {
        let p = centered_origin((0, 0, 1920, 1080), (101, 101));
        assert_eq!((p.x, p.y), (909, 489));
        // Retângulo com origem negativa (contas com sinal continuam certas).
        let p = centered_origin((-2560, 0, 0, 1440), (40, 40));
        assert_eq!((p.x, p.y), (-1300, 700));
    }
}
