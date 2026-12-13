//! `mirax`: editor gráfico da mira + linha de comando para atalhos.
//!
//! Sem argumentos abre a interface; com um subcomando executa a ação e sai.
//!
//! ## Windows: GUI e CLI no mesmo `.exe`
//!
//! O binário usa o subsistema "windows" para não abrir uma janela de
//! console ao iniciar o editor (pelo menu Iniciar ou pela bandeja). Com
//! argumentos (`mirax toggle`, `mirax --version`…), ele se liga ao console
//! de quem o chamou (`AttachConsole(ATTACH_PARENT_PROCESS)`) para imprimir
//! as respostas. Limitação conhecida de programas GUI: o `cmd.exe` não
//! espera o término (o prompt volta antes da saída e `%ERRORLEVEL%` não é
//! atualizado); no PowerShell, `mirax toggle | Out-Host` ou
//! `Start-Process -Wait` esperam. Para o dia a dia há os atalhos globais do
//! overlay (Win+F9 / Win+Shift+F9), então não vale um segundo executável só
//! para a linha de comando.

// Sem janela de console no Windows (ver acima).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod composition;
mod gui;

use std::process::ExitCode;

use mirax_application::{AppError, Direction, Visibility};
use mirax_domain::{AppState, GameProfiles};
#[cfg(target_os = "linux")]
use mirax_infrastructure::session_env::{self, WaylandEnv};

use composition::Services;

#[cfg(not(windows))]
const HELP: &str = "\
Mirax — mira sobreposta para jogos (Wayland/COSMIC)

USO:
    mirax                 Abre o editor (e inicia o overlay, se necessário)
    mirax <COMANDO>

COMANDOS:
    toggle                   Mostra/esconde a mira
    show                     Mostra a mira
    hide                     Esconde a mira
    next-preset              Troca para o próximo preset
    prev-preset              Troca para o preset anterior
    start                    Inicia o overlay
    stop                     Encerra o overlay
    code                     Imprime o código de compartilhamento da mira atual
    import <CÓDIGO>          Aplica uma mira a partir de um código de compartilhamento
    profiles                 Lista as regras de perfis por jogo (janela em foco → preset)
    -h, --help               Mostra esta ajuda
    -V, --version            Mostra a versão

ATALHOS:
    O overlay registra atalhos globais pelo portal do sistema, quando o
    compositor o oferece (veja a seção Atalhos do editor). Sem o portal
    (ex.: COSMIC), crie atalhos personalizados no compositor (COSMIC:
    Configurações > Teclado > Atalhos personalizados) executando
    `mirax toggle`, `mirax next-preset` e `mirax prev-preset`.
";

#[cfg(windows)]
const HELP: &str = "\
Mirax — mira sobreposta para jogos (Windows)

USO:
    mirax                 Abre o editor (e inicia o overlay, se necessário)
    mirax <COMANDO>

COMANDOS:
    toggle                   Mostra/esconde a mira
    show                     Mostra a mira
    hide                     Esconde a mira
    next-preset              Troca para o próximo preset
    prev-preset              Troca para o preset anterior
    start                    Inicia o overlay
    stop                     Encerra o overlay
    code                     Imprime o código de compartilhamento da mira atual
    import <CÓDIGO>          Aplica uma mira a partir de um código de compartilhamento
    profiles                 Lista as regras de perfis por jogo (janela em foco → preset)
    -h, --help               Mostra esta ajuda
    -V, --version            Mostra a versão

ATALHOS (com o overlay em execução):
    Win+F9                   Mostra/esconde a mira (configurável)
    Win+F10 / Win+Shift+F10  Próximo / anterior preset (configuráveis)
    Win+Shift+F9             Abre o editor
    Os atalhos configuráveis são editados na seção Atalhos do editor.
    Se outro programa já usar Win+Shift+F9, o editor abre com
    Ctrl+Alt+Shift+F9.
";

/// Liga a saída ao console de quem chamou (`cmd`, PowerShell), se houver.
/// Sem console (ex.: atalho do menu Iniciar) não faz nada.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: chamada simples; falha (sem console pai) é ignorada.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0 {
        // O prompt já foi redesenhado: começa numa linha nova.
        println!();
    }
}

/// Comando de linha interpretado a partir dos argumentos.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Gui,
    Visibility(Visibility),
    Preset(Direction),
    Start,
    Stop,
    Code,
    Import(String),
    Profiles,
    Help,
    Version,
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else {
        return Ok(Command::Gui);
    };
    let expect_no_more = |cmd: Command| {
        if args.len() > 1 {
            Err(format!("argumento inesperado: '{}'", args[1]))
        } else {
            Ok(cmd)
        }
    };
    match first.as_str() {
        "toggle" => expect_no_more(Command::Visibility(Visibility::Toggle)),
        "show" => expect_no_more(Command::Visibility(Visibility::Show)),
        "hide" => expect_no_more(Command::Visibility(Visibility::Hide)),
        "next-preset" => expect_no_more(Command::Preset(Direction::Next)),
        "prev-preset" | "previous-preset" => expect_no_more(Command::Preset(Direction::Previous)),
        "start" => expect_no_more(Command::Start),
        "stop" => expect_no_more(Command::Stop),
        "code" => expect_no_more(Command::Code),
        "profiles" => expect_no_more(Command::Profiles),
        "import" => match args.len() {
            1 => Err("informe o código: mirax import <CÓDIGO>".into()),
            2 => Ok(Command::Import(args[1].clone())),
            _ => Err(format!("argumento inesperado: '{}'", args[2])),
        },
        "-h" | "--help" | "help" => expect_no_more(Command::Help),
        "-V" | "--version" => expect_no_more(Command::Version),
        other => Err(format!(
            "comando desconhecido: '{other}'. Use `mirax --help` para ver os comandos."
        )),
    }
}

fn main() -> ExitCode {
    // Primeira coisa do processo, ainda com uma única thread (set_var é
    // seguro aqui): pelo menu do COSMIC o app pode iniciar sem WAYLAND_DISPLAY.
    // O valor recuperado é herdado pelo overlay que o editor iniciar.
    #[cfg(target_os = "linux")]
    let wayland = session_env::ensure_wayland_display();

    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if !args.is_empty() {
        attach_parent_console();
    }
    let command = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) => return fail(&msg),
    };

    match command {
        Command::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Command::Version => {
            println!("mirax {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        #[cfg(target_os = "linux")]
        Command::Gui => run_gui(Services::from_env(), &wayland),
        #[cfg(not(target_os = "linux"))]
        Command::Gui => run_gui(Services::from_env()),
        other => match run_cli(&Services::from_env(), other) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => fail(&e.to_string()),
        },
    }
}

fn run_cli(services: &Services, command: Command) -> Result<(), AppError> {
    match command {
        Command::Visibility(action) => {
            let visible = services.visibility.execute(action)?;
            println!(
                "{}",
                if visible {
                    "Mira visível"
                } else {
                    "Mira oculta"
                }
            );
        }
        Command::Preset(direction) => {
            let name = services.cycle_presets.execute(direction)?;
            println!("Preset: {name}");
        }
        Command::Start => {
            services.overlay.start()?;
            println!("Overlay em execução");
        }
        Command::Stop => {
            let was_running = services.overlay.is_running();
            services.overlay.stop()?;
            println!(
                "{}",
                if was_running {
                    "Overlay encerrado"
                } else {
                    "Nenhum overlay em execução"
                }
            );
        }
        Command::Code => {
            let state = services.edit.current()?;
            println!("{}", services.share.export(&state.crosshair));
        }
        Command::Import(code) => {
            let crosshair = services.share.import(&code)?;
            let current = services.edit.current()?;
            services.edit.commit(AppState {
                crosshair,
                ..current
            })?;
            println!("Mira importada com sucesso");
        }
        Command::Profiles => print!("{}", format_profiles(&services.profiles.profiles()?)),
        Command::Gui | Command::Help | Command::Version => unreachable!("tratado em main"),
    }
    Ok(())
}

/// Texto do comando `mirax profiles`.
fn format_profiles(profiles: &GameProfiles) -> String {
    let mut out = format!(
        "Perfis por jogo: {}\n",
        if profiles.enabled {
            "ativado"
        } else {
            "desativado"
        }
    );
    if profiles.rules.is_empty() {
        out.push_str("Nenhuma regra. Adicione pelo editor (seção \"Perfis por jogo\").\n");
    }
    for (i, rule) in profiles.rules.iter().enumerate() {
        out.push_str(&format!("{}. {} -> {}\n", i + 1, rule.pattern, rule.preset));
    }
    out
}

fn run_gui(services: Services, #[cfg(target_os = "linux")] wayland: &WaylandEnv) -> ExitCode {
    // O editor só faz sentido com o overlay ativo: as mudanças aparecem ao vivo.
    let startup_error = services
        .overlay
        .start()
        .err()
        .map(|e| format!("Não foi possível iniciar o overlay: {e}"));
    if let Some(msg) = &startup_error {
        eprintln!("aviso: {msg}");
    }

    match gui::run(services, startup_error) {
        Ok(()) => ExitCode::SUCCESS,
        #[cfg(target_os = "linux")]
        Err(e) if *wayland == WaylandEnv::NotFound => fail(&format!(
            "falha ao abrir a interface gráfica: nenhuma sessão Wayland foi \
             encontrada (WAYLAND_DISPLAY não definido e nenhum socket \
             wayland-N em $XDG_RUNTIME_DIR). Abra o Mirax de dentro de uma \
             sessão gráfica Wayland. Detalhes: {e}"
        )),
        Err(e) => {
            let msg = format!("falha ao abrir a interface gráfica: {e}");
            // Sem console no Windows: o erro também aparece numa caixa de diálogo.
            #[cfg(windows)]
            error_dialog(&format!("Não foi possível abrir o Mirax.\n\n{e}"));
            fail(&msg)
        }
    }
}

#[cfg(windows)]
fn error_dialog(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Mirax"));
    // SAFETY: strings UTF-16 terminadas em zero; sem janela dona.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("mirax: erro: {msg}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_args_opens_gui() {
        assert_eq!(parse_args(&[]), Ok(Command::Gui));
    }

    #[test]
    fn parses_subcommands() {
        assert_eq!(
            parse_args(&args(&["toggle"])),
            Ok(Command::Visibility(Visibility::Toggle))
        );
        assert_eq!(
            parse_args(&args(&["import", "abc"])),
            Ok(Command::Import("abc".into()))
        );
        assert_eq!(parse_args(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(
            parse_args(&args(&["next-preset"])),
            Ok(Command::Preset(Direction::Next))
        );
        assert_eq!(
            parse_args(&args(&["prev-preset"])),
            Ok(Command::Preset(Direction::Previous))
        );
    }

    #[test]
    fn parses_profiles_command() {
        assert_eq!(parse_args(&args(&["profiles"])), Ok(Command::Profiles));
        assert!(parse_args(&args(&["profiles", "x"])).is_err());
    }

    #[test]
    fn formats_profiles_listing() {
        let mut p = GameProfiles::default();
        assert!(format_profiles(&p).contains("desativado"));
        assert!(format_profiles(&p).contains("Nenhuma regra"));
        p.enabled = true;
        p.add_rule("cs2.exe", "Clássica ciano").unwrap();
        let text = format_profiles(&p);
        assert!(text.contains("ativado"));
        assert!(text.contains("1. cs2.exe -> Clássica ciano"));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(&args(&["import"])).is_err());
        assert!(parse_args(&args(&["toggle", "x"])).is_err());
        assert!(parse_args(&args(&["voar"])).is_err());
        assert!(parse_args(&args(&["-V", "x"])).is_err());
        assert!(parse_args(&args(&["--version", "x"])).is_err());
        assert!(parse_args(&args(&["--help", "x"])).is_err());
        assert_eq!(parse_args(&args(&["-V"])), Ok(Command::Version));
    }
}
