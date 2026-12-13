//! Seção "Mira dinâmica": o gap cresce ao atirar/mover e volta suavemente.
//!
//! A simulação da prévia usa o mesmo modelo do overlay, mas com a atividade
//! vinda de botões da interface: não precisa de permissão nenhuma.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::{ActiveWindowSource, ActiveWindowSupport, InputAvailability};
use mirax_domain::{dynamic::limits, DynamicAnimator, DynamicCrosshair, InputActivity};

use crate::gui::{
    theme,
    widgets::{self, SliderSpec},
};

pub struct DynamicSection {
    started: Instant,
    animator: DynamicAnimator,
    /// Atividade simulada pelos botões (segurar = ativo).
    simulated: InputActivity,
    /// Resultado da última verificação de permissão (só sob demanda).
    access: Option<InputAvailability>,
    /// Detecção da janela em foco, só para avisar se não houver.
    windows: Arc<dyn ActiveWindowSource>,
    window_support: Option<ActiveWindowSupport>,
}

impl DynamicSection {
    pub fn new(windows: Arc<dyn ActiveWindowSource>) -> Self {
        Self {
            started: Instant::now(),
            animator: DynamicAnimator::new(),
            simulated: InputActivity::IDLE,
            access: None,
            windows,
            window_support: None,
        }
    }

    /// Avança a simulação e devolve a expansão (px) a aplicar na prévia.
    /// Só pede novos quadros enquanto há atividade ou expansão a decair.
    pub fn tick(&mut self, ctx: &egui::Context, cfg: &DynamicCrosshair) -> f32 {
        if self.simulated == InputActivity::IDLE && !self.animator.is_active() {
            return 0.0;
        }
        let extra = self
            .animator
            .update(self.started.elapsed(), self.simulated, cfg);
        if self.simulated != InputActivity::IDLE || self.animator.is_active() {
            ctx.request_repaint();
        }
        extra
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        cfg: &mut DynamicCrosshair,
        style_has_gap: bool,
        probe: fn() -> InputAvailability,
    ) {
        widgets::page_header(
            ui,
            "Mira dinâmica",
            "A mira se abre quando você atira ou anda e volta suavemente. Soma-se ao pulso, se estiver ligado.",
        );
        let d = DynamicCrosshair::default();

        if cfg.enabled && !style_has_gap {
            ui.label(
                RichText::new(
                    "O estilo atual não tem espaço central, então a mira dinâmica não \
                     o afeta. Ela só se expande em Cruz, T, X e Chevron.",
                )
                .color(theme::WARNING)
                .strong(),
            );
            ui.add_space(8.0);
        }

        widgets::group(ui, "Efeito", None, |card| {
            card.toggle("Ativar mira dinâmica", &mut cfg.enabled);
            card.slider_if(
                true,
                "Intensidade",
                &mut cfg.intensity,
                SliderSpec::px(limits::INTENSITY, d.intensity),
            );
            card.toggle("Só reagir quando eu estiver no jogo", &mut cfg.only_in_game);
            card.full(|ui| {
                widgets::helper(
                    ui,
                    "Qualquer outra janela, inclusive este editor, é ignorada: mexer nos \
                     controles aqui não move a mira do jogo.",
                );
                let support = self
                    .window_support
                    .get_or_insert_with(|| self.windows.support());
                if cfg.only_in_game && matches!(support, ActiveWindowSupport::Unavailable(_)) {
                    ui.label(
                        RichText::new(
                            "Este sistema não informa qual janela está em foco, então a \
                             mira reage sempre.",
                        )
                        .color(theme::WARNING),
                    );
                }
            });
            card.row("Tempo de retorno", |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut cfg.return_ms, limits::RETURN_MS).suffix(" ms"));
                });
            });
        });

        widgets::group(
            ui,
            "Pré-visualização",
            Some("Segure o botão e veja o efeito na prévia. Funciona sem permissão alguma."),
            |card| {
                card.row("Simular", |ui| {
                    let fire = ui.add(widgets::button("Tiro (segure)"));
                    let walk = ui.add(widgets::button("Andar (segure)"));
                    self.simulated = InputActivity {
                        firing: fire.is_pointer_button_down_on(),
                        moving: walk.is_pointer_button_down_on(),
                    };
                });
            },
        );

        widgets::group(ui, "Entrada e privacidade", None, |card| {
            card.full(|ui| {
                ui.label(
                    RichText::new(
                        "O Mirax lê o mouse e o teclado do sistema inteiro, mas só usa isso \
                         quando você está no jogo (com a opção acima ligada): cliques e teclas \
                         W, A, S, D em outras janelas são ignorados. Com a opção desligada, \
                         qualquer clique esquerdo conta como tiro e W, A, S, D contam como \
                         movimento, em qualquer programa.",
                    )
                    .color(theme::TEXT),
                );
            });
            card.full(|ui| privacy_notice(ui, &mut self.access, probe));
        });
    }
}

fn privacy_notice(
    ui: &mut Ui,
    access: &mut Option<InputAvailability>,
    probe: fn() -> InputAvailability,
) {
    let text = |s: &str| RichText::new(s.to_owned()).color(theme::TEXT);
    ui.label(
        RichText::new("Desligado por padrão. Só ativa se você optar.")
            .color(theme::WARNING)
            .strong(),
    );
    if cfg!(windows) {
        ui.label(text(
            "No Windows, a leitura da entrada ainda não foi implementada: a simulação \
             acima funciona, mas o overlay não reage ao jogo.",
        ));
        return;
    }
    ui.label(text(
        "Para reagir ao jogo, o overlay lê o estado do botão esquerdo do mouse e das \
         teclas W, A, S, D direto dos dispositivos de entrada (/dev/input). É uma leitura \
         passiva: não toca o processo do jogo, não lê memória, não captura o conteúdo \
         digitado e nada é gravado nem enviado.",
    ));
    ui.label(text(
        "Exige que seu usuário esteja no grupo input (sem root): \
         sudo usermod -aG input $USER e depois sair e entrar na sessão. Atenção: o \
         grupo input permite a qualquer programa seu ler o teclado e o mouse; só \
         conceda se concordar.",
    ));
    ui.horizontal(|ui| {
        if ui.add(widgets::button("Verificar permissão")).clicked() {
            *access = Some(probe());
        }
        if let Some(status) = access {
            let (msg, color) = match status {
                InputAvailability::Ready { devices } => (
                    format!("OK: {devices} dispositivo(s) legíveis."),
                    theme::SUCCESS,
                ),
                InputAvailability::PermissionDenied => (
                    "Sem permissão: entre no grupo input.".to_owned(),
                    theme::DANGER,
                ),
                InputAvailability::NoDevices => (
                    "Nenhum dispositivo de entrada encontrado.".to_owned(),
                    theme::WARNING,
                ),
                InputAvailability::Unsupported => {
                    ("Não suportado nesta plataforma.".to_owned(), theme::WARNING)
                }
            };
            ui.label(RichText::new(msg).color(color));
        }
    });
}
