//! Cartão "Atualizações" (seção Overlay): versão atual, verificação manual
//! ou automática, notas da versão nova e instalação com um clique.
//!
//! A rede e a instalação rodam em threads; o resultado volta por um canal
//! lido a cada quadro em [`UpdatesSection::poll`], então a interface nunca
//! trava.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::InstallOutcome;
use mirax_domain::{ReleaseInfo, Version};

use crate::composition::{self, Services};
use crate::gui::{theme, toast::Toasts, widgets};

const PRIVACY_NOTE: &str = "O Mirax só consulta a página pública de versões do projeto \
                            no GitHub — nenhum dado seu é enviado.";

/// Tempo para o usuário ler o aviso antes de o editor fechar sozinho.
const HANDOFF_CLOSE_DELAY: Duration = Duration::from_millis(1500);

/// Limite de texto das notas mostrado no cartão.
const NOTES_MAX_CHARS: usize = 600;

#[derive(Debug, Clone)]
enum Phase {
    /// Ainda não verificou nesta sessão.
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Installing(ReleaseInfo),
    Installed(Version),
    /// O instalador do sistema assumiu (Windows): o editor fecha em
    /// `close_at` para liberar os arquivos; o instalador reabre a mira.
    Handoff {
        version: Version,
        close_at: Instant,
    },
    /// Esta cópia não se atualiza sozinha (ex.: compilada do código-fonte).
    Manual(ReleaseInfo),
    Failed {
        message: String,
        retry: Option<ReleaseInfo>,
    },
}

enum Msg {
    Checked {
        manual: bool,
        result: Result<Option<ReleaseInfo>, String>,
    },
    Installed {
        release: ReleaseInfo,
        result: Result<InstallOutcome, String>,
    },
}

pub struct UpdatesSection {
    phase: Phase,
    auto_check: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pending: usize,
}

impl UpdatesSection {
    /// Começa já com a verificação automática (que respeita a preferência
    /// do usuário e o intervalo de 24 h).
    pub fn new(services: &Services) -> Self {
        let (tx, rx) = mpsc::channel();
        let auto_check = services.configure_updates.auto_check().unwrap_or(true);
        let mut s = Self {
            phase: Phase::Idle,
            auto_check,
            tx,
            rx,
            pending: 0,
        };
        if auto_check {
            s.check(services, false);
        }
        s
    }

    fn check(&mut self, services: &Services, manual: bool) {
        if manual {
            self.phase = Phase::Checking;
        }
        let uc = services.check_updates.clone();
        let tx = self.tx.clone();
        self.pending += 1;
        thread::spawn(move || {
            let result = uc.execute(manual).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Checked { manual, result });
        });
    }

    fn install(&mut self, services: &Services, release: ReleaseInfo) {
        self.phase = Phase::Installing(release.clone());
        let install = services.install_update.clone();
        let overlay = services.overlay.clone();
        let tx = self.tx.clone();
        self.pending += 1;
        thread::spawn(move || {
            let result = install.execute(&release).map_err(|e| e.to_string());
            // Versão nova instalada: o overlay passa a usá-la já.
            if let Ok(InstallOutcome::Installed(_)) = &result {
                if let Err(e) = overlay.restart() {
                    eprintln!("mirax: não foi possível reiniciar o overlay ({e})");
                }
            }
            let _ = tx.send(Msg::Installed { release, result });
        });
    }

    /// Recebe resultados das threads (chamar a cada quadro).
    pub fn poll(&mut self, ctx: &egui::Context, toasts: &mut Toasts) {
        while let Ok(msg) = self.rx.try_recv() {
            self.pending = self.pending.saturating_sub(1);
            match msg {
                Msg::Checked { manual, result } => self.on_checked(manual, result, toasts),
                Msg::Installed { release, result } => self.on_installed(release, result, toasts),
            }
        }
        if self.pending > 0 {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        if let Phase::Handoff { close_at, .. } = self.phase {
            let now = Instant::now();
            if now >= close_at {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(close_at - now);
            }
        }
    }

    fn on_checked(
        &mut self,
        manual: bool,
        result: Result<Option<ReleaseInfo>, String>,
        toasts: &mut Toasts,
    ) {
        // Uma verificação automática não atrapalha uma instalação em curso.
        if matches!(
            self.phase,
            Phase::Installing(_) | Phase::Installed(_) | Phase::Handoff { .. }
        ) {
            return;
        }
        match result {
            Ok(Some(release)) => {
                if !manual {
                    toasts.info(format!(
                        "Versão {} do Mirax disponível. Veja em Overlay › Atualizações.",
                        release.version
                    ));
                }
                self.phase = Phase::Available(release);
            }
            Ok(None) => self.phase = Phase::UpToDate,
            Err(e) if manual => {
                self.phase = Phase::Failed {
                    message: format!("Não foi possível verificar agora. {}", friendly(&e)),
                    retry: None,
                };
            }
            // Falha silenciosa na verificação automática (ex.: sem internet).
            Err(e) => {
                eprintln!("mirax: verificação automática de atualizações falhou ({e})");
                if matches!(self.phase, Phase::Checking) {
                    self.phase = Phase::Idle;
                }
            }
        }
    }

    fn on_installed(
        &mut self,
        release: ReleaseInfo,
        result: Result<InstallOutcome, String>,
        toasts: &mut Toasts,
    ) {
        match result {
            Ok(InstallOutcome::Installed(v)) => {
                toasts.ok(format!("Mirax atualizado para a versão {v}."));
                self.phase = Phase::Installed(v);
            }
            Ok(InstallOutcome::Handoff(version)) => {
                self.phase = Phase::Handoff {
                    version,
                    close_at: Instant::now() + HANDOFF_CLOSE_DELAY,
                };
            }
            Ok(InstallOutcome::Manual { .. }) => self.phase = Phase::Manual(release),
            Err(e) => {
                toasts.error("A atualização não foi concluída.");
                self.phase = Phase::Failed {
                    message: format!("A atualização não foi concluída. {}", friendly(&e)),
                    retry: Some(release),
                };
            }
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, services: &Services, toasts: &mut Toasts) {
        let current = services.check_updates.current_version();
        let mut action = None;

        widgets::group(ui, "Atualizações", Some(PRIVACY_NOTE), |card| {
            card.row("Versão instalada", |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(current.to_string()).color(theme::TEXT_SECONDARY));
                });
            });
            card.full(|ui| action = self.status_ui(ui));
            let mut auto = self.auto_check;
            if card.toggle("Verificar automaticamente", &mut auto) {
                match services.configure_updates.set_auto_check(auto) {
                    Ok(()) => self.auto_check = auto,
                    Err(e) => toasts.error(format!("Não foi possível salvar a preferência ({e}).")),
                }
            }
        });

        match action {
            Some(Action::Check) => self.check(services, true),
            Some(Action::Install(r)) => self.install(services, r),
            Some(Action::OpenPage(r)) => {
                if services.install_update.open_page(&r).is_err() {
                    toasts.error("Não foi possível abrir o navegador.");
                }
            }
            Some(Action::Relaunch) => match composition::relaunch_editor() {
                Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                Err(_) => toasts.error("Não foi possível reabrir. Feche e abra o Mirax."),
            },
            None => {}
        }
    }

    /// Conteúdo variável do cartão; devolve a ação pedida pelo usuário.
    fn status_ui(&self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        match &self.phase {
            Phase::Idle => {
                body(ui, "Procure versões novas do Mirax.");
                if ui.add(widgets::primary_button("Verificar agora")).clicked() {
                    action = Some(Action::Check);
                }
            }
            Phase::Checking => {
                busy(ui, "Procurando atualizações…");
            }
            Phase::UpToDate => {
                status(
                    ui,
                    "✔",
                    theme::SUCCESS,
                    "Você já tem a versão mais recente.",
                );
                if ui.add(widgets::button("Verificar agora")).clicked() {
                    action = Some(Action::Check);
                }
            }
            Phase::Available(r) => {
                status(
                    ui,
                    "⬆",
                    theme::ACCENT,
                    &format!("Versão {} disponível", r.version),
                );
                notes(ui, &r.notes);
                ui.horizontal(|ui| {
                    if ui.add(widgets::primary_button("Atualizar agora")).clicked() {
                        action = Some(Action::Install(r.clone()));
                    }
                    if ui.add(widgets::button("Verificar de novo")).clicked() {
                        action = Some(Action::Check);
                    }
                });
                widgets::helper(
                    ui,
                    "Se o sistema pedir sua senha, é para instalar o pacote. A mira \
                     reinicia sozinha no final.",
                );
            }
            Phase::Installing(r) => {
                busy(
                    ui,
                    &format!("Baixando e instalando a versão {}…", r.version),
                );
                widgets::helper(
                    ui,
                    "Isso leva alguns segundos. Se aparecer um pedido de senha, confirme \
                     para continuar.",
                );
            }
            Phase::Installed(v) => {
                status(
                    ui,
                    "✔",
                    theme::SUCCESS,
                    &format!("Pronto! O Mirax foi atualizado para a versão {v}."),
                );
                body(
                    ui,
                    "A mira já está usando a versão nova. Reabra o editor para usá-la aqui \
                     também.",
                );
                if ui
                    .add(widgets::primary_button("Reabrir o editor"))
                    .clicked()
                {
                    action = Some(Action::Relaunch);
                }
            }
            Phase::Handoff { version, .. } => {
                busy(ui, &format!("Instalando a versão {version}…"));
                widgets::helper(
                    ui,
                    "O Mirax fecha agora para concluir a instalação. A mira volta \
                     sozinha em alguns segundos.",
                );
            }
            Phase::Manual(r) => {
                status(
                    ui,
                    "ℹ",
                    theme::WARNING,
                    &format!("Versão {} disponível", r.version),
                );
                body(
                    ui,
                    "Esta cópia do Mirax não foi instalada pelo pacote, então não se \
                     atualiza sozinha. Baixe a versão nova na página do projeto.",
                );
                if ui
                    .add(widgets::primary_button("Abrir página de download"))
                    .clicked()
                {
                    action = Some(Action::OpenPage(r.clone()));
                }
            }
            Phase::Failed { message, retry } => {
                status(ui, "⚠", theme::WARNING, message);
                let label = "Tentar de novo";
                if ui.add(widgets::button(label)).clicked() {
                    action = Some(match retry {
                        Some(r) => Action::Install(r.clone()),
                        None => Action::Check,
                    });
                }
            }
        }
        action
    }
}

enum Action {
    Check,
    Install(ReleaseInfo),
    OpenPage(ReleaseInfo),
    Relaunch,
}

fn body(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::TEXT));
}

fn busy(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().color(theme::ACCENT));
        ui.label(RichText::new(text).color(theme::TEXT));
    });
}

fn status(ui: &mut Ui, icon: &str, color: egui::Color32, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(icon).color(color).strong());
        ui.label(RichText::new(text).color(theme::TEXT).strong());
    });
}

/// Notas da versão (texto da release) num quadro discreto, com o Markdown
/// mais comum simplificado (títulos e listas).
fn notes(ui: &mut Ui, text: &str) {
    let text = plain_notes(text);
    if text.is_empty() {
        return;
    }
    egui::Frame::none()
        .fill(theme::FIELD)
        .rounding(6.0)
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(text)
                    .size(theme::SIZE_SMALL)
                    .color(theme::TEXT_SECONDARY),
            );
        });
}

/// Markdown → texto simples, limitado a [`NOTES_MAX_CHARS`].
fn plain_notes(text: &str) -> String {
    let lines: Vec<String> = text
        .trim()
        .lines()
        .map(|l| {
            let t = l.trim_end();
            if let Some(rest) = t.trim_start().strip_prefix('#') {
                rest.trim_start_matches('#').trim().to_owned()
            } else if let Some(rest) = t
                .trim_start()
                .strip_prefix("- ")
                .or(t.trim_start().strip_prefix("* "))
            {
                format!("• {}", rest.replace("**", ""))
            } else {
                t.replace("**", "")
            }
        })
        .collect();
    let joined = lines.join("\n");
    if joined.chars().count() > NOTES_MAX_CHARS {
        let cut: String = joined.chars().take(NOTES_MAX_CHARS).collect();
        format!("{cut}…")
    } else {
        joined
    }
}

/// Traduz erros técnicos comuns em frases simples.
fn friendly(error: &str) -> String {
    let e = error.to_lowercase();
    if e.contains("verificação de segurança") {
        "O arquivo baixado não passou na verificação de segurança e foi descartado.".into()
    } else if e.contains("cancelada") {
        "A instalação foi cancelada.".into()
    } else if e.contains("sem conexão") || e.contains("dns") || e.contains("timed out") {
        "Confira sua conexão com a internet.".into()
    } else {
        format!("Detalhe: {error}")
    }
}

#[cfg(test)]
mod tests {
    use super::{friendly, plain_notes};

    #[test]
    fn notes_drop_markdown_markers() {
        assert_eq!(
            plain_notes("## Novidades\n\n- Um\n* **Dois**"),
            "Novidades\n\n• Um\n• Dois"
        );
        assert!(plain_notes(&"a".repeat(700)).ends_with('…'));
    }

    #[test]
    fn friendly_messages_hide_jargon() {
        assert!(
            friendly("o arquivo baixado (x) não passou na verificação de segurança")
                .contains("verificação de segurança")
        );
        assert_eq!(
            friendly("instalação cancelada"),
            "A instalação foi cancelada."
        );
        assert!(friendly("sem conexão com o GitHub (x)").contains("internet"));
        assert!(friendly("outro").starts_with("Detalhe:"));
    }
}
