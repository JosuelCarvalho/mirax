//! Compatibilidade com o nome antigo do projeto ("Retícula").
//!
//! Antes da troca de nome a configuração ficava em `~/.config/reticula/`. Na primeira
//! execução do Mirax, se ainda não houver `state.json` no diretório novo, a
//! mira e os presets do usuário são copiados de lá. O diretório antigo nunca
//! é alterado nem apagado.

use std::{fs, io, path::Path};

use crate::{atomic, AppPaths};

/// Nome do diretório de configuração usado antes da troca de nome.
const LEGACY_DIR_NAME: &str = "reticula";
/// Arquivos migrados (mesmo formato nos dois nomes).
const FILES: [&str; 2] = ["state.json", "presets.json"];

/// Resultado da migração.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Migration {
    /// Nada a fazer: já existe configuração nova ou não há configuração antiga.
    NotNeeded,
    /// Quantidade de arquivos copiados do diretório antigo.
    Copied(usize),
}

/// Copia `state.json`/`presets.json` de `~/.config/reticula/` para o
/// diretório de configuração do Mirax, uma única vez.
///
/// O diretório antigo é o irmão de `paths.config_dir` chamado `reticula`.
/// Só age se `paths.state_file` ainda não existir; arquivos já presentes no
/// destino nunca são sobrescritos.
pub fn migrate_from_reticula(paths: &AppPaths) -> io::Result<Migration> {
    if paths.state_file.exists() {
        return Ok(Migration::NotNeeded);
    }
    let Some(legacy_dir) = paths.config_dir.parent().map(|p| p.join(LEGACY_DIR_NAME)) else {
        return Ok(Migration::NotNeeded);
    };
    if legacy_dir == paths.config_dir {
        return Ok(Migration::NotNeeded);
    }
    let mut copied = 0;
    for name in FILES {
        if copy_if_missing(&legacy_dir.join(name), &paths.config_dir.join(name))? {
            copied += 1;
        }
    }
    Ok(if copied == 0 {
        Migration::NotNeeded
    } else {
        Migration::Copied(copied)
    })
}

/// Versão "melhor esforço" para as raízes de composição: falhas viram um
/// aviso em stderr e o programa segue com a configuração padrão.
pub fn migrate_from_reticula_or_warn(paths: &AppPaths, program: &str) {
    match migrate_from_reticula(paths) {
        Ok(Migration::Copied(n)) => eprintln!(
            "{program}: configuração antiga (Retícula) importada: {n} arquivo(s) copiado(s) para {}",
            paths.config_dir.display()
        ),
        Ok(Migration::NotNeeded) => {}
        Err(e) => eprintln!("{program}: aviso: não foi possível importar a configuração antiga ({e})"),
    }
}

fn copy_if_missing(from: &Path, to: &Path) -> io::Result<bool> {
    if to.exists() || !from.is_file() {
        return Ok(false);
    }
    let bytes = fs::read(from)?;
    atomic::write(to, &bytes)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Raiz temporária limpa com `mirax/` (novo) e `reticula/` (antigo).
    fn setup(name: &str) -> (PathBuf, AppPaths) {
        let root = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let config_dir = root.join("mirax");
        let paths = AppPaths {
            state_file: config_dir.join("state.json"),
            presets_file: config_dir.join("presets.json"),
            pid_file: root.join("mirax-overlay.pid"),
            hotkeys_file: root.join("mirax-hotkeys.json"),
            autostart_file: root.join("autostart").join("mirax-overlay.desktop"),
            updates_file: config_dir.join("updates.json"),
            update_cache_dir: root.join("cache"),
            config_dir,
        };
        (root, paths)
    }

    fn write_legacy(root: &Path, name: &str, contents: &str) {
        let dir = root.join(LEGACY_DIR_NAME);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), contents).unwrap();
    }

    #[test]
    fn copies_state_and_presets_and_keeps_legacy() {
        let (root, paths) = setup("legacy-copy");
        write_legacy(&root, "state.json", "{\"version\":1}");
        write_legacy(&root, "presets.json", "{\"presets\":[]}");

        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::Copied(2));
        assert_eq!(
            fs::read_to_string(&paths.state_file).unwrap(),
            "{\"version\":1}"
        );
        assert_eq!(
            fs::read_to_string(&paths.presets_file).unwrap(),
            "{\"presets\":[]}"
        );
        // O diretório antigo continua intacto.
        assert!(root.join(LEGACY_DIR_NAME).join("state.json").exists());
        assert!(root.join(LEGACY_DIR_NAME).join("presets.json").exists());

        // Segunda execução: nada a fazer.
        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::NotNeeded);
    }

    #[test]
    fn only_presets_is_enough() {
        let (root, paths) = setup("legacy-presets");
        write_legacy(&root, "presets.json", "[]");
        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::Copied(1));
        assert!(!paths.state_file.exists());
        assert_eq!(fs::read_to_string(&paths.presets_file).unwrap(), "[]");
    }

    #[test]
    fn existing_state_blocks_migration() {
        let (root, paths) = setup("legacy-existing");
        write_legacy(&root, "state.json", "antigo");
        write_legacy(&root, "presets.json", "antigo");
        fs::create_dir_all(&paths.config_dir).unwrap();
        fs::write(&paths.state_file, "novo").unwrap();

        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::NotNeeded);
        assert_eq!(fs::read_to_string(&paths.state_file).unwrap(), "novo");
        assert!(!paths.presets_file.exists());
    }

    #[test]
    fn existing_presets_are_not_overwritten() {
        let (root, paths) = setup("legacy-no-overwrite");
        write_legacy(&root, "state.json", "antigo");
        write_legacy(&root, "presets.json", "antigo");
        fs::create_dir_all(&paths.config_dir).unwrap();
        fs::write(&paths.presets_file, "novo").unwrap();

        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::Copied(1));
        assert_eq!(fs::read_to_string(&paths.state_file).unwrap(), "antigo");
        assert_eq!(fs::read_to_string(&paths.presets_file).unwrap(), "novo");
    }

    #[test]
    fn nothing_to_migrate() {
        let (_root, paths) = setup("legacy-none");
        assert_eq!(migrate_from_reticula(&paths).unwrap(), Migration::NotNeeded);
        assert!(!paths.config_dir.exists());
    }
}
