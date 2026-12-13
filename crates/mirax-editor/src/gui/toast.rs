//! Notificações transitórias ("toasts") no canto inferior direito.

use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Align2, Color32, FontId, RichText, Rounding, Stroke};

use super::theme;

const LIFETIME: Duration = Duration::from_secs(4);
const LONG_LIFETIME: Duration = Duration::from_secs(9);
const FADE: Duration = Duration::from_millis(300);
const MAX_VISIBLE: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Success,
    Error,
    Info,
}

struct Toast {
    text: String,
    kind: Kind,
    at: Instant,
    lifetime: Duration,
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
}

impl Toasts {
    pub fn ok(&mut self, text: impl Into<String>) {
        self.push(text.into(), Kind::Success, LIFETIME);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        // Erros ficam mais tempo: dá para ler com calma.
        self.push(text.into(), Kind::Error, LONG_LIFETIME);
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.push(text.into(), Kind::Info, LONG_LIFETIME);
    }

    fn push(&mut self, text: String, kind: Kind, lifetime: Duration) {
        // Mesma mensagem repetida: só renova o tempo.
        self.items.retain(|t| t.text != text);
        self.items.push(Toast {
            text,
            kind,
            at: Instant::now(),
            lifetime,
        });
        if self.items.len() > MAX_VISIBLE {
            self.items.remove(0);
        }
    }

    /// Desenha as notificações sobre o conteúdo.
    pub fn show(&mut self, ctx: &egui::Context) {
        self.items.retain(|t| t.at.elapsed() < t.lifetime);
        if self.items.is_empty() {
            return;
        }

        egui::Area::new(egui::Id::new("toasts"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-24.0, -24.0))
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = theme::GRID;
                let mut dismiss = None;
                for (i, toast) in self.items.iter().enumerate() {
                    let elapsed = toast.at.elapsed();
                    let remaining = toast.lifetime.saturating_sub(elapsed);
                    let alpha = (remaining.as_secs_f32() / FADE.as_secs_f32()).min(1.0);
                    ctx.request_repaint_after(if remaining < FADE {
                        Duration::from_millis(16)
                    } else {
                        remaining - FADE
                    });

                    let (icon, color) = match toast.kind {
                        Kind::Success => ("✔", theme::pal().success),
                        Kind::Error => ("⚠", theme::pal().danger),
                        Kind::Info => ("ℹ", theme::pal().accent),
                    };
                    let response = egui::Frame::none()
                        .fill(Color32::from_rgb(0x2c, 0x30, 0x36).gamma_multiply(alpha))
                        .stroke(Stroke::new(
                            1.0_f32,
                            theme::pal().card_stroke.gamma_multiply(alpha),
                        ))
                        .rounding(Rounding::same(theme::RADIUS_CARD))
                        .shadow(egui::Shadow {
                            offset: vec2(0.0, 6.0),
                            blur: 18.0,
                            spread: 0.0,
                            color: Color32::from_black_alpha((90.0 * alpha) as u8),
                        })
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_max_width(380.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(icon)
                                        .font(FontId::proportional(15.0))
                                        .color(color.gamma_multiply(alpha)),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&toast.text)
                                            .color(theme::pal().label.gamma_multiply(alpha)),
                                    )
                                    .wrap(),
                                );
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_text("Clique para dispensar");
                    if response.clicked() {
                        dismiss = Some(i);
                    }
                }
                if let Some(i) = dismiss {
                    self.items.remove(i);
                }
            });
    }
}
