//! Windows: `GetForegroundWindow` + nome do executável do processo dono.
//! Sem thread: cada leitura consulta o sistema, no máximo a cada 250 ms.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use mirax_application::{ActiveWindowSource, ActiveWindowSupport};
use mirax_domain::ActiveWindow;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
};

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
        // Processos elevados (ou protegidos por anticheat) podem negar o
        // acesso: sem nome, tratamos como "janela desconhecida".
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
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let id = file_name(&path)?;

        let mut title = [0u16; 256];
        let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
        let title = String::from_utf16_lossy(&title[..n.max(0) as usize]);
        Some(ActiveWindow::new(id, title))
    }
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
