//! Liga os atalhos globais ao laço do overlay (as duas plataformas).
//!
//! O overlay é o processo sempre vivo, então é ele quem registra os atalhos
//! no sistema e executa as ações. O editor só grava a configuração em
//! `state.json` (o controlador a relê) e lê o relatório de situação.

use mirax_application::RunShortcuts;

use crate::controller::OverlayController;

/// Uma passada por tique: (re)registra conforme a configuração atual e
/// executa o que foi disparado, registrando o resultado no log.
pub fn pump(shortcuts: &RunShortcuts, controller: &OverlayController) {
    for outcome in shortcuts.tick(&controller.state().shortcuts) {
        match outcome.result {
            Ok(msg) => eprintln!("mirax-overlay: {}: {msg}", outcome.action.label()),
            Err(e) => eprintln!("mirax-overlay: {}: falhou ({e})", outcome.action.label()),
        }
    }
}
