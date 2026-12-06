//! GitHub Releases: consulta da última versão e downloads (ureq + rustls).
//!
//! Privacidade: só faz GET em endpoints públicos, com um User-Agent
//! genérico (`mirax-updater/<versão>`); nenhum dado do usuário é enviado.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
    time::Duration,
};

use mirax_application::{PortError, ReleaseSource};
use mirax_domain::{ReleaseAsset, ReleaseInfo, Version};
use serde::Deserialize;

use super::{user_agent, GITHUB_REPO};

/// Tempo máximo de uma consulta à API.
const API_TIMEOUT: Duration = Duration::from_secs(8);
/// Tempo máximo sem receber dados durante um download.
const DOWNLOAD_READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Teto de tamanho de um download (os pacotes têm poucos MB).
const MAX_DOWNLOAD: u64 = 256 * 1024 * 1024;

/// Última release publicada no GitHub.
pub struct GitHubReleaseSource {
    url: String,
    agent: ureq::Agent,
}

impl GitHubReleaseSource {
    pub fn new() -> Self {
        Self::with_url(format!(
            "https://api.github.com/repos/{GITHUB_REPO}/releases/latest"
        ))
    }

    pub fn with_url(url: String) -> Self {
        let agent = ureq::AgentBuilder::new()
            .user_agent(&user_agent())
            .timeout(API_TIMEOUT)
            .build();
        Self { url, agent }
    }
}

impl Default for GitHubReleaseSource {
    fn default() -> Self {
        Self::new()
    }
}

impl ReleaseSource for GitHubReleaseSource {
    fn latest(&self) -> Result<Option<ReleaseInfo>, PortError> {
        let response = self
            .agent
            .get(&self.url)
            .set("Accept", "application/vnd.github+json")
            .call();
        let body = match response {
            Ok(r) => r.into_string().map_err(|e| PortError::Io(e.to_string()))?,
            // Repositório sem releases (ou ainda privado).
            Err(ureq::Error::Status(404, _)) => return Ok(None),
            Err(ureq::Error::Status(code, _)) => {
                return Err(PortError::Io(format!(
                    "o GitHub respondeu com o código {code}"
                )))
            }
            Err(e) => return Err(PortError::Io(format!("sem conexão com o GitHub ({e})"))),
        };
        parse_release(&body)
    }
}

#[derive(Deserialize)]
struct ReleaseJson {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetJson>,
}

#[derive(Deserialize)]
struct AssetJson {
    name: String,
    browser_download_url: String,
}

/// Converte a resposta de `/releases/latest`. Rascunhos, pré-releases e
/// tags fora do formato `vX.Y.Z` são ignorados (`Ok(None)`).
pub fn parse_release(json: &str) -> Result<Option<ReleaseInfo>, PortError> {
    let r: ReleaseJson =
        serde_json::from_str(json).map_err(|e| PortError::Format(e.to_string()))?;
    if r.draft || r.prerelease {
        return Ok(None);
    }
    let Ok(version) = Version::parse(&r.tag_name) else {
        return Ok(None);
    };
    Ok(Some(ReleaseInfo {
        version,
        notes: r.body.unwrap_or_default(),
        page_url: r.html_url,
        assets: r
            .assets
            .into_iter()
            .map(|a| ReleaseAsset {
                name: a.name,
                url: a.browser_download_url,
            })
            .collect(),
    }))
}

/// Baixa `url` para `dest` (via arquivo temporário + rename).
pub fn download(url: &str, dest: &Path) -> Result<(), PortError> {
    if !url.starts_with("https://") {
        return Err(PortError::Format(format!(
            "endereço de download inseguro: {url}"
        )));
    }
    let io_err = |e: io::Error| PortError::Io(e.to_string());
    let agent = ureq::AgentBuilder::new()
        .user_agent(&user_agent())
        .timeout_connect(API_TIMEOUT)
        .timeout_read(DOWNLOAD_READ_TIMEOUT)
        .build();
    let response = agent
        .get(url)
        .call()
        .map_err(|e| PortError::Io(format!("falha no download ({e})")))?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(io_err)?;
    }
    let tmp = dest.with_extension("part");
    let mut file = File::create(&tmp).map_err(io_err)?;
    let copied = io::copy(
        &mut response.into_reader().take(MAX_DOWNLOAD + 1),
        &mut file,
    )
    .map_err(io_err)?;
    if copied > MAX_DOWNLOAD {
        let _ = fs::remove_file(&tmp);
        return Err(PortError::Format("download grande demais".into()));
    }
    file.sync_all().map_err(io_err)?;
    fs::rename(&tmp, dest).map_err(io_err)
}

/// Baixa um arquivo pequeno de texto (ex.: `SHA256SUMS`).
pub fn download_text(url: &str, dest: &Path) -> Result<String, PortError> {
    download(url, dest)?;
    fs::read_to_string(dest).map_err(|e| PortError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "tag_name": "v0.2.0",
        "name": "Mirax v0.2.0",
        "body": "Novidades",
        "html_url": "https://github.com/JosuelCarvalho/mirax/releases/tag/v0.2.0",
        "draft": false,
        "prerelease": false,
        "assets": [
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/d/SHA256SUMS", "size": 1}
        ]
    }"#;

    #[test]
    fn parses_latest_release() {
        let r = parse_release(SAMPLE).unwrap().unwrap();
        assert_eq!(r.version, Version::new(0, 2, 0));
        assert_eq!(r.notes, "Novidades");
        assert!(r.page_url.ends_with("/v0.2.0"));
        assert_eq!(
            r.asset("SHA256SUMS").unwrap().url,
            "https://github.com/d/SHA256SUMS"
        );
    }

    #[test]
    fn ignores_prereleases_and_odd_tags() {
        let pre = SAMPLE.replace("\"prerelease\": false", "\"prerelease\": true");
        assert_eq!(parse_release(&pre).unwrap(), None);
        let odd = SAMPLE.replace("v0.2.0\",\n        \"name", "nightly\",\n        \"name");
        assert_eq!(parse_release(&odd).unwrap(), None);
        assert!(parse_release("não é json").is_err());
    }

    #[test]
    fn refuses_plain_http_downloads() {
        let dest = std::env::temp_dir().join("mirax-test-http-refused");
        assert!(matches!(
            download("http://example.invalid/x", &dest),
            Err(PortError::Format(_))
        ));
    }
}
