//! Conteúdo do inspetor, uma seção por item da navegação lateral.
//! Todas editam o estado em memória; a persistência e o histórico de
//! desfazer ficam a cargo de `app.rs`, que compara o antes e o depois.

pub mod appearance;
pub mod color;
pub mod cs2_pros;
pub mod dynamic;
pub mod overlay;
pub mod position;
pub mod presets;
pub mod profiles;
pub mod shape;
pub mod share;
pub mod shortcuts;
pub mod updates;
