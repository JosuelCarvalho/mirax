//! Detecção de mudanças em arquivo por consulta periódica (polling).
//!
//! Simples e sem dependências: o overlay chama [`FileChangeDetector::changed`]
//! num temporizador curto (~150 ms) e recarrega o estado quando necessário.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Assinatura barata de um arquivo: data de modificação + tamanho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Snapshot {
    mtime: Option<SystemTime>,
    len: u64,
}

pub struct FileChangeDetector {
    path: PathBuf,
    last: Option<Snapshot>,
}

impl FileChangeDetector {
    /// Guarda a situação atual do arquivo (ausente = `None`).
    pub fn new(path: PathBuf) -> Self {
        let last = snapshot(&path);
        Self { path, last }
    }

    /// `true` se o arquivo mudou desde a última consulta (inclusive se
    /// apareceu ou sumiu). Atualiza a referência.
    pub fn changed(&mut self) -> bool {
        let now = snapshot(&self.path);
        let changed = now != self.last;
        self.last = now;
        changed
    }
}

fn snapshot(path: &Path) -> Option<Snapshot> {
    let meta = fs::metadata(path).ok()?;
    Some(Snapshot {
        mtime: meta.modified().ok(),
        len: meta.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reticula-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn detects_appear_modify_and_disappear() {
        let path = temp_file("watcher");
        let mut d = FileChangeDetector::new(path.clone());
        assert!(!d.changed());

        fs::write(&path, "a").unwrap();
        assert!(d.changed(), "arquivo criado");
        assert!(!d.changed(), "nada mudou desde a última consulta");

        // Tamanho diferente garante a detecção mesmo com mtime de baixa resolução.
        fs::write(&path, "abc").unwrap();
        assert!(d.changed(), "conteúdo alterado");
        assert!(!d.changed());

        fs::remove_file(&path).unwrap();
        assert!(d.changed(), "arquivo removido");
        assert!(!d.changed());
    }

    #[test]
    fn existing_file_is_not_a_change() {
        let path = temp_file("watcher-existing");
        fs::write(&path, "x").unwrap();
        let mut d = FileChangeDetector::new(path);
        assert!(!d.changed());
    }
}
