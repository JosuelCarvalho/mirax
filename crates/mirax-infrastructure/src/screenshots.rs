//! Capturas de tela do CS2 feitas com F12 na Steam.
//!
//! A Steam guarda em `<Steam>/userdata/<id da conta>/760/remote/730/screenshots/`
//! (730 = CS2). Procuramos em todas as instalações comuns da Steam e em
//! todas as contas, sem fixar o ID do usuário.
//!
//! - Linux: instalações nativa, Debian e Flatpak na pasta pessoal;
//! - Windows: a pasta registrada pela própria Steam
//!   (`HKCU\Software\Valve\Steam\SteamPath`) e as pastas padrão em
//!   `Program Files (x86)` / `Program Files`. Só capturas da Steam: a pasta
//!   "Imagens\Capturas de Tela" do Windows mistura capturas da área de
//!   trabalho, que não servem de cenário para a mira.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use mirax_application::ScreenshotFinder;

/// ID do CS2 na Steam.
const CS2_APP_ID: &str = "730";
const EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];

pub struct SteamScreenshotFinder {
    /// Diretórios `userdata` candidatos.
    userdata_dirs: Vec<PathBuf>,
}

impl SteamScreenshotFinder {
    pub fn new(userdata_dirs: Vec<PathBuf>) -> Self {
        Self { userdata_dirs }
    }

    /// Instalações conhecidas da Steam a partir da pasta pessoal.
    pub fn from_home(home: &Path) -> Self {
        Self::new(
            [
                ".steam/debian-installation",
                ".steam/steam",
                ".steam/root",
                ".local/share/Steam",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ]
            .iter()
            .map(|p| home.join(p).join("userdata"))
            .collect(),
        )
    }

    /// Instalações da Steam no Windows, sem repetições: a registrada pela
    /// Steam primeiro, depois as pastas padrão. Função pura.
    pub fn windows_userdata_dirs(
        steam_path: Option<&str>,
        program_files_x86: Option<&Path>,
        program_files: Option<&Path>,
    ) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        // A Steam grava o caminho com barras normais (c:/program files (x86)/steam).
        let registered = steam_path
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| PathBuf::from(p.replace('/', "\\")));
        let defaults = [program_files_x86, program_files]
            .into_iter()
            .flatten()
            .map(|pf| pf.join("Steam"));
        for steam in registered.into_iter().chain(defaults) {
            let userdata = steam.join("userdata");
            // Caminhos do Windows não diferenciam maiúsculas nem o tipo de barra.
            let key = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
            if !dirs.iter().any(|d| key(d) == key(&userdata)) {
                dirs.push(userdata);
            }
        }
        dirs
    }

    #[cfg(not(windows))]
    pub fn from_env() -> Self {
        Self::from_home(&dirs::home_dir().unwrap_or_default())
    }

    #[cfg(windows)]
    pub fn from_env() -> Self {
        let steam = crate::win_registry::read_user_string(r"Software\Valve\Steam", "SteamPath");
        let env_dir = |var: &str| std::env::var_os(var).map(PathBuf::from);
        Self::new(Self::windows_userdata_dirs(
            steam.as_deref(),
            env_dir("ProgramFiles(x86)").as_deref(),
            env_dir("ProgramFiles").as_deref(),
        ))
    }
}

impl ScreenshotFinder for SteamScreenshotFinder {
    fn find(&self) -> Vec<PathBuf> {
        // Vários caminhos costumam ser links para a mesma instalação.
        let mut seen_dirs = HashSet::new();
        let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
        for userdata in &self.userdata_dirs {
            let Ok(accounts) = fs::read_dir(userdata) else {
                continue;
            };
            for account in accounts.flatten() {
                let dir = account
                    .path()
                    .join("760")
                    .join("remote")
                    .join(CS2_APP_ID)
                    .join("screenshots");
                let Ok(canonical) = dir.canonicalize() else {
                    continue;
                };
                if !seen_dirs.insert(canonical.clone()) {
                    continue;
                }
                let Ok(files) = fs::read_dir(&canonical) else {
                    continue;
                };
                for file in files.flatten() {
                    let path = file.path();
                    let is_image = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
                    let Ok(meta) = file.metadata() else { continue };
                    if is_image && meta.is_file() {
                        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                        found.push((modified, path));
                    }
                }
            }
        }
        // Mais recentes primeiro; empate decidido pelo nome (estável).
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        found.into_iter().map(|(_, p)| p).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mirax-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn shot(home: &Path, steam: &str, account: &str, app: &str, name: &str, age_secs: u64) {
        let dir = home
            .join(steam)
            .join("userdata")
            .join(account)
            .join("760/remote")
            .join(app)
            .join("screenshots");
        fs::create_dir_all(dir.join("thumbnails")).unwrap();
        let file = dir.join(name);
        fs::write(&file, b"img").unwrap();
        let when = SystemTime::now() - Duration::from_secs(age_secs);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn finds_cs2_shots_in_all_accounts_newest_first() {
        let home = temp_home("shots");
        shot(
            &home,
            ".steam/debian-installation",
            "111",
            "730",
            "velha.jpg",
            300,
        );
        shot(
            &home,
            ".steam/debian-installation",
            "222",
            "730",
            "nova.jpg",
            10,
        );
        shot(&home, ".local/share/Steam", "333", "730", "media.PNG", 100);
        // Outro jogo e arquivos que não são imagens ficam de fora.
        shot(&home, ".local/share/Steam", "333", "570", "dota.jpg", 1);
        shot(&home, ".local/share/Steam", "333", "730", "notas.txt", 1);

        let names: Vec<String> = SteamScreenshotFinder::from_home(&home)
            .find()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["nova.jpg", "media.PNG", "velha.jpg"]);
    }

    #[test]
    fn windows_dirs_prefer_registry_and_skip_duplicates() {
        let dirs = SteamScreenshotFinder::windows_userdata_dirs(
            Some("c:/program files (x86)/steam"),
            Some(Path::new(r"C:\Program Files (x86)")),
            Some(Path::new(r"C:\Program Files")),
        );
        let shown: Vec<String> = dirs
            .iter()
            .map(|d| d.to_string_lossy().replace('/', "\\"))
            .collect();
        assert_eq!(
            shown,
            [
                r"c:\program files (x86)\steam\userdata",
                r"C:\Program Files\Steam\userdata",
            ]
        );
        // Steam em outro disco e sem variáveis de ambiente.
        let other = SteamScreenshotFinder::windows_userdata_dirs(Some("D:/Steam"), None, None);
        assert_eq!(other.len(), 1);
        assert!(other[0].to_string_lossy().starts_with(r"D:\Steam"));
        assert!(SteamScreenshotFinder::windows_userdata_dirs(None, None, None).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_installs_are_not_duplicated() {
        let home = temp_home("shots-link");
        shot(
            &home,
            ".steam/debian-installation",
            "111",
            "730",
            "a.jpg",
            5,
        );
        std::os::unix::fs::symlink(
            home.join(".steam/debian-installation"),
            home.join(".steam/steam"),
        )
        .unwrap();
        assert_eq!(SteamScreenshotFinder::from_home(&home).find().len(), 1);
    }

    #[test]
    fn no_steam_means_no_shots() {
        let home = temp_home("shots-empty");
        assert!(SteamScreenshotFinder::from_home(&home).find().is_empty());
    }
}
