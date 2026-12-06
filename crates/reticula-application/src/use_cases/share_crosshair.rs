use std::sync::Arc;

use reticula_domain::Crosshair;

use crate::{error::AppResult, ports::ShareCodec};

/// Caso de uso: exportar/importar a mira como código de texto.
pub struct ShareCrosshair {
    codec: Arc<dyn ShareCodec>,
}

impl ShareCrosshair {
    pub fn new(codec: Arc<dyn ShareCodec>) -> Self {
        Self { codec }
    }

    pub fn export(&self, crosshair: &Crosshair) -> String {
        self.codec.encode(crosshair)
    }

    /// O código vem de fora (colado pelo usuário): sempre sanitiza.
    pub fn import(&self, code: &str) -> AppResult<Crosshair> {
        Ok(self.codec.decode(code.trim())?.sanitized())
    }
}
