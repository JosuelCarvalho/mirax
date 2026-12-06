//! Portas: contratos que a aplicação exige do mundo externo.
//! Cada trait tem uma única responsabilidade (Segregação de Interfaces).

use reticula_domain::{AppState, Crosshair, Preset};

#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("erro de E/S: {0}")]
    Io(String),
    #[error("formato inválido: {0}")]
    Format(String),
    #[error("não encontrado: {0}")]
    NotFound(String),
}

/// Persistência do estado compartilhado entre editor e overlay.
pub trait StateRepository: Send + Sync {
    fn load(&self) -> Result<AppState, PortError>;
    fn save(&self, state: &AppState) -> Result<(), PortError>;
}

/// Persistência dos presets criados pelo usuário.
pub trait PresetRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Preset>, PortError>;
    fn save(&self, preset: &Preset) -> Result<(), PortError>;
    fn delete(&self, name: &str) -> Result<(), PortError>;
}

/// Converte uma mira em texto curto para partilhar, e vice-versa.
pub trait ShareCodec: Send + Sync {
    fn encode(&self, crosshair: &Crosshair) -> String;
    fn decode(&self, code: &str) -> Result<Crosshair, PortError>;
}

/// Ciclo de vida do processo de overlay.
pub trait OverlayProcess: Send + Sync {
    fn is_running(&self) -> bool;
    fn start(&self) -> Result<(), PortError>;
    fn stop(&self) -> Result<(), PortError>;
}

/// Iniciar o overlay junto com a sessão.
pub trait Autostart: Send + Sync {
    fn is_enabled(&self) -> bool;
    fn set_enabled(&self, enabled: bool) -> Result<(), PortError>;
}

/// Abre o editor gráfico (ex.: a partir do ícone na bandeja).
/// Implementações devem ser idempotentes: se o editor já estiver aberto,
/// não abrem outro.
pub trait EditorLauncher: Send + Sync {
    fn open(&self) -> Result<(), PortError>;
}

/// Imagem RGBA com alfa pré-multiplicado, linha a linha, sem padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl RenderedImage {
    pub fn empty(size: u32) -> Self {
        Self {
            width: size,
            height: size,
            rgba: vec![0; (size * size * 4) as usize],
        }
    }
}

/// Rasteriza a mira. O centro da imagem é o centro da tela.
pub trait CrosshairRenderer: Send + Sync {
    fn render(&self, crosshair: &Crosshair) -> RenderedImage;
}
