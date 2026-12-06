//! Conferência SHA-256 dos downloads contra o `SHA256SUMS` da release.

use std::{fs::File, io, path::Path};

use mirax_application::PortError;
use sha2::{Digest, Sha256};

/// Hash esperado para `name` num arquivo no formato do `sha256sum`
/// (`<hash>  <nome>` ou `<hash> *<nome>`), em minúsculas.
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

/// SHA-256 de um arquivo, em hexadecimal minúsculo.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Confere `path` (baixado como `name`) contra a lista `sums`.
pub fn verify(path: &Path, name: &str, sums: &str) -> Result<(), PortError> {
    let expected = expected_hash(sums, name).ok_or_else(|| {
        PortError::Format(format!(
            "{name} não consta na lista de verificação da versão"
        ))
    })?;
    let actual = sha256_file(path).map_err(|e| PortError::Io(e.to_string()))?;
    if actual == expected {
        Ok(())
    } else {
        Err(PortError::Format(format!(
            "o arquivo baixado ({name}) não passou na verificação de segurança"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // sha256("abc")
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn temp(name: &str, contents: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-sum", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        fs::write(&p, contents).unwrap();
        p
    }

    #[test]
    fn parses_sha256sum_format() {
        let sums = format!(
            "{ABC}  mirax-0.2.0-x86_64-linux.tar.gz\n{}  *mirax_0.2.0-1_amd64.deb\n",
            ABC.to_uppercase()
        );
        assert_eq!(
            expected_hash(&sums, "mirax-0.2.0-x86_64-linux.tar.gz").as_deref(),
            Some(ABC)
        );
        assert_eq!(
            expected_hash(&sums, "mirax_0.2.0-1_amd64.deb").as_deref(),
            Some(ABC)
        );
        assert_eq!(expected_hash(&sums, "outro"), None);
        assert_eq!(expected_hash("xyz  a\n", "a"), None);
    }

    #[test]
    fn verify_accepts_matching_file() {
        let p = temp("ok.bin", b"abc");
        assert_eq!(sha256_file(&p).unwrap(), ABC);
        verify(&p, "pkg", &format!("{ABC}  pkg\n")).unwrap();
    }

    #[test]
    fn verify_rejects_tampered_or_unlisted_file() {
        let p = temp("bad.bin", b"abd");
        assert!(matches!(
            verify(&p, "pkg", &format!("{ABC}  pkg\n")),
            Err(PortError::Format(_))
        ));
        assert!(verify(&p, "pkg", "").is_err());
    }
}
