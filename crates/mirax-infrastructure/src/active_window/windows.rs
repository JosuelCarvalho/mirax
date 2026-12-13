//! Windows: `GetForegroundWindow` + nome do executável do processo dono.
//! Sem thread: cada leitura consulta o sistema, no máximo a cada 250 ms.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use mirax_application::{ActiveWindowSource, ActiveWindowSupport};
use mirax_domain::ActiveWindow;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};

use super::uwp;

const CACHE_FOR: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct WindowsActiveWindow {
    cache: Mutex<Option<(Instant, Option<ActiveWindow>)>>,
}

impl ActiveWindowSource for WindowsActiveWindow {
    fn support(&self) -> ActiveWindowSupport {
        ActiveWindowSupport::Available
    }

    fn active(&self) -> Option<ActiveWindow> {
        let mut cache = self.cache.lock().ok()?;
        if let Some((at, value)) = cache.as_ref() {
            if at.elapsed() < CACHE_FOR {
                return value.clone();
            }
        }
        let value = query();
        *cache = Some((Instant::now(), value.clone()));
        value
    }
}

fn query() -> Option<ActiveWindow> {
    // SAFETY: chamadas Win32 simples; todos os ponteiros apontam para
    // variáveis/buffers locais com o tamanho informado.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let mut id = exe_name(pid)?;
        // App UWP: a moldura é do ApplicationFrameHost; o app de verdade é
        // o dono do CoreWindow filho. Sem achar, fica o hospedeiro.
        if uwp::is_frame_host(&id) {
            if let Some(real) = core_window_pid(hwnd, pid).and_then(|p| exe_name(p)) {
                id = real;
            }
        }

        let mut title = [0u16; 256];
        let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
        let title = String::from_utf16_lossy(&title[..n.max(0) as usize]);
        Some(ActiveWindow::new(id, title))
    }
}

/// Nome do executável do processo. Processos elevados (ou protegidos por
/// anticheat) podem negar o acesso: sem nome, "janela desconhecida".
unsafe fn exe_name(pid: u32) -> Option<String> {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if process.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(process);
    if ok == 0 {
        return None;
    }
    file_name(&String::from_utf16_lossy(&buf[..len as usize]))
}

/// Pid do app UWP real atrás da moldura `hwnd` (dona do processo `host_pid`).
unsafe fn core_window_pid(hwnd: HWND, host_pid: u32) -> Option<u32> {
    unsafe extern "system" fn collect(child: HWND, lparam: LPARAM) -> i32 {
        let out = &mut *(lparam as *mut Vec<(String, u32)>);
        let mut class = [0u16; 128];
        let n = GetClassNameW(child, class.as_mut_ptr(), class.len() as i32);
        let mut pid = 0u32;
        GetWindowThreadProcessId(child, &mut pid);
        out.push((String::from_utf16_lossy(&class[..n.max(0) as usize]), pid));
        1
    }
    let mut children: Vec<(String, u32)> = Vec::new();
    EnumChildWindows(hwnd, Some(collect), &mut children as *mut _ as LPARAM);
    uwp::pick_core_window_pid(host_pid, children.iter().map(|(c, p)| (c.as_str(), *p)))
}

/// `C:\Jogos\cs2.exe` -> `cs2.exe` (aceita `/` também).
fn file_name(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_executable_name() {
        assert_eq!(
            file_name(r"C:\Program Files\Steam\cs2.exe").as_deref(),
            Some("cs2.exe")
        );
        assert_eq!(file_name("D:/x/y.exe").as_deref(), Some("y.exe"));
        assert_eq!(file_name("sozinho.exe").as_deref(), Some("sozinho.exe"));
        assert_eq!(file_name(r"C:\pasta\"), None);
    }
}
