//! Portas: contratos que a aplicação exige do mundo externo.
//! Cada trait tem uma única responsabilidade (Segregação de Interfaces).

use std::path::{Path, PathBuf};

use mirax_domain::{
    ActiveWindow, AppState, Crosshair, InputActivity, Preset, ReleaseInfo, ShortcutAction,
    Shortcuts, Version,
};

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

/// Converte uma mira em texto curto para compartilhar, e vice-versa.
pub trait ShareCodec: Send + Sync {
    fn encode(&self, crosshair: &Crosshair) -> String;
    fn decode(&self, code: &str) -> Result<Crosshair, PortError>;
}

/// Ciclo de vida do processo de overlay.
pub trait OverlayProcess: Send + Sync {
    fn is_running(&self) -> bool;
    fn start(&self) -> Result<(), PortError>;
    fn stop(&self) -> Result<(), PortError>;
    /// Remove restos de um overlay que não está mais vivo (PID e relatório
    /// de atalhos velhos). Só é chamado com o overlay parado.
    fn cleanup_stale(&self) {}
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

    /// Como [`CrosshairRenderer::render`], com a mira afastada do centro em
    /// `expansion_px` pixels reais (pulso, mira dinâmica...). O tamanho da
    /// imagem não depende do quadro: cobre a expansão máxima do pulso, para
    /// a superfície do overlay não mudar de tamanho a cada quadro.
    /// Implementações sem suporte ignoram a expansão.
    fn render_expanded(&self, crosshair: &Crosshair, expansion_px: f32) -> RenderedImage {
        let _ = expansion_px;
        self.render(crosshair)
    }
}

// --- Atualizações -----------------------------------------------------------

/// Onde o app descobre a versão mais recente publicada.
pub trait ReleaseSource: Send + Sync {
    /// Última release publicada; `Ok(None)` se ainda não houver nenhuma.
    fn latest(&self) -> Result<Option<ReleaseInfo>, PortError>;
}

/// Aparência escolhida pelo usuário na interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    /// Acompanha o tema claro/escuro do sistema.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    /// Nome estável usado no arquivo de preferências.
    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Valor desconhecido volta ao padrão (acompanhar o sistema).
    pub fn from_id(id: &str) -> Self {
        match id {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

/// Preferências do app (arquivo `updates.json`): verificador de atualizações
/// e aparência da interface (tema e redução de movimento).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePrefs {
    /// Verificar sozinho (no máximo uma vez por dia).
    pub auto_check: bool,
    /// Momento da última consulta bem-sucedida (segundos Unix).
    pub last_check: Option<u64>,
    /// Release encontrada na última consulta (evita consultar de novo
    /// antes do intervalo e ainda assim lembrar que há novidade).
    pub latest: Option<ReleaseInfo>,
    /// Tema da interface (padrão: o do sistema).
    pub theme: ThemeChoice,
    /// Desliga as animações da interface.
    pub reduce_motion: bool,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            auto_check: true,
            last_check: None,
            latest: None,
            theme: ThemeChoice::System,
            reduce_motion: false,
        }
    }
}

/// Persistência de [`UpdatePrefs`].
pub trait UpdatePrefsRepository: Send + Sync {
    fn load(&self) -> Result<UpdatePrefs, PortError>;
    fn save(&self, prefs: &UpdatePrefs) -> Result<(), PortError>;
}

/// Resultado de uma tentativa de instalação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    /// A nova versão foi instalada; os programas precisam ser reiniciados.
    Installed(Version),
    /// O instalador do sistema foi iniciado e conclui a instalação sozinho
    /// (ex.: o `setup.exe` no Windows): o programa deve **fechar já**, para
    /// liberar os próprios arquivos, e **não** reiniciar — o instalador
    /// reabre o overlay no final.
    Handoff(Version),
    /// Esta instalação não pode ser atualizada automaticamente (ex.: build
    /// de desenvolvimento); o usuário deve baixar pela página da release.
    Manual { page_url: String },
}

/// Baixa, confere e instala uma release.
pub trait UpdateInstaller: Send + Sync {
    fn install(&self, release: &ReleaseInfo) -> Result<InstallOutcome, PortError>;
}

/// Abre um endereço no navegador padrão.
pub trait LinkOpener: Send + Sync {
    fn open(&self, url: &str) -> Result<(), PortError>;
}

/// Relógio (injetável para testar intervalos).
pub trait Clock: Send + Sync {
    /// Agora, em segundos Unix.
    fn now(&self) -> u64;
}

/// Relógio monotônico das animações (injetável nos testes): tempo decorrido
/// desde o início da animação.
pub trait AnimationClock: Send + Sync {
    fn elapsed(&self) -> std::time::Duration;
}

/// Relógio real, a partir do momento da criação.
pub struct MonotonicClock(std::time::Instant);

impl MonotonicClock {
    pub fn new() -> Self {
        Self(std::time::Instant::now())
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimationClock for MonotonicClock {
    fn elapsed(&self) -> std::time::Duration {
        self.0.elapsed()
    }
}

// --- Fundos da prévia -------------------------------------------------------

/// Imagem RGBA comum (alfa **não** pré-multiplicado), linha a linha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decodifica imagens (PNG/JPG) para usar como fundo da prévia.
/// `max_side` reduz a imagem (mantendo a proporção) se ela for maior.
pub trait ImageLoader: Send + Sync {
    fn load_file(&self, path: &Path, max_side: Option<u32>) -> Result<DecodedImage, PortError>;
    fn decode(&self, bytes: &[u8], max_side: Option<u32>) -> Result<DecodedImage, PortError>;
}

/// Encontra capturas de tela de jogo salvas pelo usuário.
pub trait ScreenshotFinder: Send + Sync {
    /// Caminhos das capturas, das mais recentes para as mais antigas.
    fn find(&self) -> Vec<PathBuf>;
}

// --- Mira dinâmica ----------------------------------------------------------

/// Situação da fonte de atividade de entrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAvailability {
    /// Lendo `devices` dispositivos de entrada.
    Ready { devices: usize },
    /// Existem dispositivos, mas o usuário não tem permissão de leitura
    /// (no Linux: faltar o grupo `input`).
    PermissionDenied,
    /// Nenhum dispositivo de entrada encontrado.
    NoDevices,
    /// Sem implementação nesta plataforma (Windows: ainda não existe).
    Unsupported,
}

/// Fonte de atividade do jogador (atirando / movendo), só como booleanos.
///
/// Contrato de privacidade: a implementação não pode guardar, registrar nem
/// transmitir o que lê; só devolve o estado atual.
pub trait InputActivitySource {
    fn availability(&self) -> InputAvailability;
    /// Lê a entrada pendente e devolve o estado atual (sem bloquear).
    fn poll(&mut self) -> InputActivity;
}

// --- Atalhos globais ---------------------------------------------------------

/// O sistema oferece atalhos globais a este programa?
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyAvailability {
    Active,
    /// Recurso desligado; `reason` explica o motivo ao usuário.
    Unavailable {
        reason: String,
    },
}

/// Situação dos atalhos globais, para mostrar na interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyReport {
    pub availability: HotkeyAvailability,
    /// Ações cujo atalho o sistema recusou (ex.: já usado por outro programa).
    pub rejected: Vec<ShortcutAction>,
}

impl HotkeyReport {
    pub fn active() -> Self {
        Self {
            availability: HotkeyAvailability::Active,
            rejected: Vec::new(),
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            availability: HotkeyAvailability::Unavailable {
                reason: reason.into(),
            },
            rejected: Vec::new(),
        }
    }
}

/// Registro de atalhos globais no sistema (implementado por plataforma).
/// Vive no processo do overlay, o único sempre em execução.
pub trait GlobalHotkeys: Send + Sync {
    /// Situação atual (pode mudar depois de [`apply`](Self::apply), pois
    /// alguns sistemas respondem de forma assíncrona).
    fn report(&self) -> HotkeyReport;
    /// Registra exatamente estes atalhos, desfazendo os anteriores.
    /// Não bloqueia por muito tempo.
    fn apply(&self, shortcuts: &Shortcuts);
    /// Ações disparadas desde a última chamada.
    fn drain_triggered(&self) -> Vec<ShortcutAction>;
}

/// Canal overlay → editor com a situação dos atalhos.
pub trait HotkeyReportRepository: Send + Sync {
    /// `Ok(None)`: o overlay ainda não informou nada.
    fn load(&self) -> Result<Option<HotkeyReport>, PortError>;
    fn save(&self, report: &HotkeyReport) -> Result<(), PortError>;
}

// --- Perfis por jogo --------------------------------------------------------

/// Se a plataforma consegue dizer qual janela está em foco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveWindowSupport {
    Available,
    /// Indisponível, com o motivo para mostrar ao usuário (ex.: o compositor
    /// não implementa o protocolo necessário).
    Unavailable(String),
}

/// Fonte da janela em foco. As leituras são baratas e não bloqueiam: as
/// implementações mantêm o último valor conhecido (evento ou cache curto).
pub trait ActiveWindowSource: Send + Sync {
    fn support(&self) -> ActiveWindowSupport;
    /// Janela em foco agora; `None` se não houver, não for possível saber ou
    /// o recurso estiver indisponível.
    fn active(&self) -> Option<ActiveWindow>;
}
