use std::{
    process::{Command, Stdio},
    thread,
};

use mirax_application::{LinkOpener, PortError};

/// Só endereços web: nunca repassa caminhos ou outros esquemas ao sistema.
fn check_url(url: &str) -> Result<(), PortError> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err(PortError::Format(format!("endereço inválido: {url}")))
    }
}

/// Abre endereços com `xdg-open` (navegador padrão da sessão).
pub struct XdgLinkOpener;

impl LinkOpener for XdgLinkOpener {
    fn open(&self, url: &str) -> Result<(), PortError> {
        check_url(url)?;
        let mut child = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| PortError::Io(format!("não foi possível abrir o navegador: {e}")))?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// Abre endereços no navegador padrão do Windows (`ShellExecuteW` "open").
#[cfg(windows)]
pub struct ShellLinkOpener;

#[cfg(windows)]
impl LinkOpener for ShellLinkOpener {
    fn open(&self, url: &str) -> Result<(), PortError> {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        check_url(url)?;
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (verb, file) = (wide("open"), wide(url));
        // SAFETY: strings UTF-16 terminadas em zero; demais ponteiros nulos.
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        // Valores <= 32 são códigos de erro (documentação do ShellExecute).
        if code > 32 {
            Ok(())
        } else {
            Err(PortError::Io(format!(
                "não foi possível abrir o navegador (código {code})"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_opened() {
        assert!(check_url("https://github.com/JosuelCarvalho/mirax").is_ok());
        assert!(check_url("http://exemplo.com").is_ok());
        assert!(check_url("file:///etc/passwd").is_err());
        assert!(check_url(r"C:\Windows\System32\calc.exe").is_err());
    }
}
