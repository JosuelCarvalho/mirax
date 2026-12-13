//! Seção "Mira dinâmica": o gap (ou o raio) cresce ao atirar/mover e volta suavemente.
//!
//! A simulação da prévia usa o mesmo modelo do overlay, mas com a atividade
//! vinda de botões da interface: não precisa de permissão nenhuma.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, Ui};
use mirax_application::{ActiveWindowSource, ActiveWindowSupport, InputAvailability};
use mirax_domain::{dynamic::limits, DynamicAnimator, DynamicCrosshair, InputActivity};

use crate::gui::{
    icons::Icon,
    theme,
    widgets::{self, Head, SliderSpec},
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
        style_reacts: bool,
        probe: fn() -> InputAvailability,
    ) {
        widgets::page_header(
            ui,
            "Mira dinâmica",
            "A mira se abre quando você atira ou anda e volta suavemente: o espaço central nas cruzes, o raio nas formas redondas. Soma-se ao pulso, se estiver ligado.",
        );
        let d = DynamicCrosshair::default();

        if cfg.enabled && !style_reacts {
            widgets::notice(
                ui,
                Icon::Alert,
                theme::pal().warning,
                "Ponto e Imagem não reagem à mira dinâmica. Use outro estilo.",
            );
            ui.add_space(theme::GRID);
        }

        let head = Head {
            title: "Efeito",
            icon: Some(Icon::Pulse),
            ..Default::default()
        };
        widgets::group_head(ui, head, |card| {
            card.toggle("Ativar mira dinâmica", &mut cfg.enabled);
            card.slider(
                "Intensidade",
                &mut cfg.intensity,
                SliderSpec::px(limits::INTENSITY, d.intensity),
            );
            card.toggle("Só reagir quando eu estiver no jogo", &mut cfg.only_in_game);
            card.full(|ui| {
                widgets::helper(
                    ui,
                    "Outras janelas, inclusive este editor, são ignoradas: mexer aqui \
                     não move a mira do jogo.",
                );
            });
            let support = self
                .window_support
                .get_or_insert_with(|| self.windows.support())
                .clone();
            if cfg.only_in_game && matches!(support, ActiveWindowSupport::Unavailable(_)) {
                card.notice(
                    Icon::Alert,
                    theme::pal().warning,
                    "Este sistema não informa qual janela está em foco, então a mira \
                     reage em qualquer janela.",
                );
            }
            card.slider_millis(
                "Retorno",
                &mut cfg.return_ms,
                limits::RETURN_MS,
                d.return_ms,
            );
        });

        widgets::group(
            ui,
            "Testar na prévia",
            Some("Segure o botão e veja o efeito na prévia. Não precisa de permissão."),
            |card| {
                card.row("Simular", |ui| {
                    let walk = ui.add(widgets::button("Andar (segure)"));
                    let fire = ui.add(widgets::button("Tiro (segure)"));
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
                        "O Mirax lê o mouse e o teclado do sistema, mas só usa isso quando \
                         você está no jogo (com a opção acima ligada). Cliques e as teclas \
                         W, A, S, D em outras janelas são ignorados. Com a opção desligada, \
                         o clique esquerdo conta como tiro e W, A, S, D como movimento, em \
                         qualquer programa.",
                    )
                    .size(theme::SIZE_SMALL)
                    .color(theme::pal().label_2),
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
    let text = |s: &str| {
        RichText::new(s.to_owned())
            .size(theme::SIZE_SMALL)
            .color(theme::pal().label_2)
    };
    widgets::notice(
        ui,
        Icon::Info,
        theme::pal().accent_text,
        "Desligada por padrão. Só funciona se você ativar.",
    );
    if cfg!(windows) {
        ui.label(text(
            "No Windows, a leitura da entrada ainda não existe: o teste acima funciona, \
             mas o overlay não reage ao jogo.",
        ));
        return;
    }
    ui.label(text(
        "Para reagir ao jogo, o overlay lê o botão esquerdo do mouse e as teclas \
         W, A, S, D nos dispositivos de entrada (/dev/input). A leitura é passiva: \
         não toca o processo do jogo, não lê a memória, não captura o que você digita \
         e nada é gravado nem enviado.",
    ));
    ui.label(text(
        "Seu usuário precisa estar no grupo input (sem root): rode \
         sudo usermod -aG input $USER e entre na sessão de novo. Atenção: esse grupo \
         deixa qualquer programa seu ler o teclado e o mouse. Só ative se concordar.",
    ));
    widgets::inline_row(ui, Layout::left_to_right(Align::Center), |ui| {
        if ui.add(widgets::button("Verificar permissão")).clicked() {
            *access = Some(probe());
        }
        if let Some(status) = access {
            let (msg, color) = match status {
                InputAvailability::Ready { devices } => (
                    format!("Tudo certo: {devices} dispositivo(s) acessíveis."),
                    theme::pal().success,
                ),
                InputAvailability::PermissionDenied => (
                    "Sem permissão: entre no grupo input.".to_owned(),
                    theme::pal().danger,
                ),
                InputAvailability::NoDevices => (
                    "Nenhum dispositivo de entrada encontrado.".to_owned(),
                    theme::pal().warning,
                ),
                InputAvailability::Unsupported => (
                    "Este sistema não é compatível.".to_owned(),
                    theme::pal().warning,
                ),
            };
            ui.label(RichText::new(msg).color(color));
        }
    });
}
