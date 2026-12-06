use std::{
    process::{Command, Stdio},
    thread,
};

use mirax_application::{LinkOpener, PortError};

/// Abre endereços com `xdg-open` (navegador padrão da sessão).
pub struct XdgLinkOpener;

impl LinkOpener for XdgLinkOpener {
    fn open(&self, url: &str) -> Result<(), PortError> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(PortError::Format(format!("endereço inválido: {url}")));
        }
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
