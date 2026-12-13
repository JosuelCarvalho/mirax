//! Fontes de atividade de entrada da mira dinâmica.
//!
//! - Linux: `evdev` (leitura passiva de `/dev/input/event*`, grupo `input`).
//! - Windows: **sem implementação** (stub "indisponível"). Seria preciso um
//!   gancho de entrada do sistema, e isso ainda não foi feito nem testado.
//!
//! Nada aqui toca o processo do jogo nem lê memória. Só se abre algum
//! dispositivo quando o usuário liga a mira dinâmica.

#[cfg(target_os = "linux")]
mod evdev;
mod unavailable;

use mirax_application::{InputActivitySource, InputAvailability};

#[cfg(target_os = "linux")]
pub use evdev::EvdevActivitySource;
pub use unavailable::UnavailableActivitySource;

/// Abre a melhor fonte disponível nesta plataforma.
pub fn open_input_source() -> Box<dyn InputActivitySource> {
    #[cfg(target_os = "linux")]
    {
        Box::new(EvdevActivitySource::new())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Box::new(UnavailableActivitySource::new(
            InputAvailability::Unsupported,
        ))
    }
}

/// Testa se a leitura de entrada é possível, **sem ler nenhum evento**
/// (só abre e fecha os dispositivos). Usado pelo botão "Verificar permissão".
pub fn probe_input_access() -> InputAvailability {
    #[cfg(target_os = "linux")]
    {
        evdev::probe()
    }
    #[cfg(not(target_os = "linux"))]
    {
        InputAvailability::Unsupported
    }
}
