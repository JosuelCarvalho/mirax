use std::{fs, io, path::Path};

/// Grava em arquivo temporário e renomeia: quem lê (o overlay) nunca vê
/// um arquivo pela metade.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}
