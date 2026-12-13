//! Componentes reutilizáveis: cartões agrupados, linhas com coluna de
//! rótulo alinhada, sliders com unidade e "restaurar", interruptor,
//! controle segmentado e pílulas de status.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, FontId, Layout, Rect, Response, RichText,
    Rounding, Sense, Stroke, Ui,
};

use super::{
    icons::{self, Icon},
    theme,
};

/// Largura da coluna de rótulos dentro dos cartões.
pub const LABEL_WIDTH: f32 = 124.0;
/// Altura mínima de cada linha (grade de 8 pt).
pub const ROW_HEIGHT: f32 = 32.0;
/// Largura da caixa de valor ao lado dos sliders.
const VALUE_WIDTH: f32 = 64.0;
/// Largura do botão "restaurar" (↺).
const RESET_WIDTH: f32 = 32.0;

// ------------------------------------------------------------------ textos

/// Título de página do inspetor + subtítulo explicativo.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(theme::font(theme::Type::LargeTitle))
            .color(theme::pal().label),
    );
    ui.add_space(2.0);
    ui.label(RichText::new(subtitle).color(theme::pal().label_2));
    ui.add_space(theme::GRID);
}

/// Texto auxiliar discreto.
pub fn helper(ui: &mut Ui, text: impl Into<String>) {
    ui.label(
        RichText::new(text)
            .size(theme::SIZE_SMALL)
            .color(theme::pal().label_2),
    );
}

fn group_title(ui: &mut Ui, title: &str, icon: Option<Icon>, help: Option<&str>) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        if let Some(icon) = icon {
            icons::icon(ui, icon, 16.0, theme::pal().label_3);
        }
        ui.label(
            RichText::new(title)
                .font(theme::medium_font(theme::Type::Footnote.size()))
                .color(theme::pal().label_3),
        );
        if let Some(help) = help {
            help_tip(ui, help);
        }
    });
    ui.add_space(-2.0);
}

/// Aviso com ícone colorido e texto que quebra linha.
pub fn notice(ui: &mut Ui, icon: Icon, color: Color32, text: &str) {
    ui.horizontal_top(|ui| {
        ui.add_space(2.0);
        icons::icon(ui, icon, 16.0, color);
        ui.add(egui::Label::new(RichText::new(text).color(theme::pal().label)).wrap());
    });
}

/// Marca "?" discreta: o texto explicativo aparece ao passar o mouse.
pub fn help_tip(ui: &mut Ui, text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    let color = if response.hovered() {
        theme::pal().accent_text
    } else {
        theme::pal().label_3
    };
    ui.painter()
        .circle_stroke(rect.center(), 7.5, Stroke::new(1.3_f32, color));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "?",
        theme::semibold_font(11.0),
        color,
    );
    response
        .on_hover_cursor(CursorIcon::Help)
        .on_hover_text(text)
}

// ------------------------------------------------------------------ cartões

/// Conteúdo de um cartão: cada linha recebe um divisor automático.
pub struct Card<'u> {
    pub ui: &'u mut Ui,
    rows: usize,
}

/// Grupo: título discreto acima, cartão arredondado e nota opcional abaixo.
pub fn group<R>(
    ui: &mut Ui,
    title: &str,
    footnote: Option<&str>,
    add: impl FnOnce(&mut Card<'_>) -> R,
) -> R {
    group_with_help(ui, title, None, footnote, add)
}

/// Como [`group`], com um "?" ao lado do título que explica o grupo.
pub fn group_with_help<R>(
    ui: &mut Ui,
    title: &str,
    help: Option<&str>,
    footnote: Option<&str>,
    add: impl FnOnce(&mut Card<'_>) -> R,
) -> R {
    let head = Head {
        title,
        icon: None,
        help,
        footnote,
    };
    group_head(ui, head, add)
}

/// Cabeçalho de um grupo: título, ícone opcional, "?" opcional e nota.
#[derive(Default, Clone, Copy)]
pub struct Head<'a> {
    pub title: &'a str,
    pub icon: Option<Icon>,
    pub help: Option<&'a str>,
    pub footnote: Option<&'a str>,
}

/// Grupo com cabeçalho completo (ver [`Head`]).
pub fn group_head<R>(ui: &mut Ui, head: Head<'_>, add: impl FnOnce(&mut Card<'_>) -> R) -> R {
    let Head {
        title,
        icon,
        help,
        footnote,
    } = head;
    if !title.is_empty() {
        group_title(ui, title, icon, help);
    }
    let result = egui::Frame::none()
        .fill(theme::pal().card)
        .stroke(Stroke::new(1.0_f32, theme::pal().card_stroke))
        .rounding(Rounding::same(theme::RADIUS_CARD))
        .inner_margin(egui::Margin::symmetric(14.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut card = Card { ui, rows: 0 };
            add(&mut card)
        })
        .inner;
    if let Some(note) = footnote {
        ui.add_space(-2.0);
        egui::Frame::none()
            .inner_margin(egui::Margin {
                left: 4.0,
                right: 4.0,
                top: 0.0,
                bottom: 0.0,
            })
            .show(ui, |ui| helper(ui, note));
    }
    ui.add_space(theme::GRID);
    result
}

impl Card<'_> {
    fn begin_row(&mut self) {
        if self.rows > 0 {
            let ui = &mut *self.ui;
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().hline(
                rect.x_range(),
                rect.center().y,
                Stroke::new(1.0_f32, theme::pal().separator),
            );
        }
        self.rows += 1;
    }

    /// Linha genérica: rótulo à esquerda, conteúdo à direita.
    pub fn row<R>(&mut self, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.begin_row();
        row(self.ui, label, add)
    }

    /// Linha livre (sem rótulo), ocupando a largura toda.
    pub fn full<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.begin_row();
        self.ui.add_space(theme::GRID);
        let r = self.ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::GRID;
            add(ui)
        });
        self.ui.add_space(theme::GRID);
        r.inner
    }

    /// Slider com valor, unidade e botão de restaurar o padrão.
    pub fn slider(&mut self, label: &str, value: &mut f32, spec: SliderSpec) -> bool {
        self.slider_if(true, label, value, spec)
    }

    /// Slider que fica esmaecido (mas visível) quando `enabled` é falso —
    /// mostra que o ajuste existe e o que o libera.
    pub fn slider_if(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut f32,
        spec: SliderSpec,
    ) -> bool {
        self.begin_row();
        self.ui
            .add_enabled_ui(enabled, |ui| {
                row(ui, label, |ui| slider_with_reset(ui, value, spec))
            })
            .inner
    }

    /// Igual a [`Card::slider`], para valores inteiros (pixels de deslocamento).
    pub fn slider_i32(
        &mut self,
        label: &str,
        value: &mut i32,
        range: RangeInclusive<i32>,
        default: i32,
    ) -> bool {
        self.begin_row();
        row(self.ui, label, |ui| {
            let mut v = f64::from(*value);
            let r = f64::from(*range.start())..=f64::from(*range.end());
            let changed = slider_row(ui, &mut v, &r, 1.0, f64::from(default), |dv| {
                dv.fixed_decimals(0).suffix(" px")
            });
            if changed {
                *value = v.round() as i32;
            }
            changed
        })
    }

    /// Slider de quantidade (inteiro sem unidade).
    pub fn slider_count(
        &mut self,
        label: &str,
        value: &mut u32,
        range: RangeInclusive<u32>,
        default: u32,
    ) -> bool {
        self.slider_u32(label, value, range, default, "")
    }

    /// Slider de tempo em milissegundos.
    pub fn slider_millis(
        &mut self,
        label: &str,
        value: &mut u32,
        range: RangeInclusive<u32>,
        default: u32,
    ) -> bool {
        self.slider_u32(label, value, range, default, " ms")
    }

    fn slider_u32(
        &mut self,
        label: &str,
        value: &mut u32,
        range: RangeInclusive<u32>,
        default: u32,
        suffix: &'static str,
    ) -> bool {
        self.begin_row();
        row(self.ui, label, |ui| {
            let mut v = f64::from(*value);
            let r = f64::from(*range.start())..=f64::from(*range.end());
            let changed = slider_row(ui, &mut v, &r, 1.0, f64::from(default), |dv| {
                dv.fixed_decimals(0).suffix(suffix)
            });
            if changed {
                *value = v.round() as u32;
            }
            changed
        })
    }

    /// Aviso curto com ícone, em linha própria dentro de um cartão.
    pub fn notice(&mut self, icon: Icon, color: Color32, text: &str) {
        self.full(|ui| notice(ui, icon, color, text));
    }

    /// Interruptor com rótulo.
    pub fn toggle(&mut self, label: &str, value: &mut bool) -> bool {
        self.toggle_with_help(label, None, value)
    }

    /// Interruptor com rótulo e um "?" que explica o ajuste.
    pub fn toggle_with_help(&mut self, label: &str, help: Option<&str>, value: &mut bool) -> bool {
        self.begin_row();
        let width = self.ui.available_width();
        self.ui
            .allocate_ui_with_layout(
                vec2(width, ROW_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_height(ROW_HEIGHT + 8.0);
                    ui.label(RichText::new(label).color(theme::pal().label));
                    if let Some(help) = help {
                        help_tip(ui, help);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(RESET_WIDTH + 4.0);
                        toggle_labeled(ui, value, label).changed()
                    })
                    .inner
                },
            )
            .inner
    }
}

/// Linha com coluna de rótulo de largura fixa (alinhamento entre linhas).
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_height(ROW_HEIGHT + 8.0);
            ui.spacing_mut().item_spacing.x = theme::GRID;
            let label_text = RichText::new(label).color(theme::pal().label);
            ui.allocate_ui_with_layout(
                vec2(LABEL_WIDTH, ROW_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width(LABEL_WIDTH);
                    ui.add(egui::Label::new(label_text).truncate());
                },
            );
            add(ui)
        },
    )
    .inner
}

// ------------------------------------------------------------------ sliders

/// Unidade exibida ao lado do valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Px,
    Degrees,
    Seconds,
    /// O valor 0–1 é exibido como 0–100 %.
    Percent,
    Times,
}

#[derive(Debug, Clone)]
pub struct SliderSpec {
    pub range: RangeInclusive<f32>,
    pub unit: Unit,
    pub step: f64,
    pub decimals: usize,
    pub default: f32,
}

impl SliderSpec {
    pub fn px(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            unit: Unit::Px,
            step: 0.5,
            decimals: 1,
            default,
        }
    }

    pub fn degrees(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            unit: Unit::Degrees,
            step: 1.0,
            decimals: 0,
            default,
        }
    }

    pub fn seconds(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            unit: Unit::Seconds,
            step: 0.1,
            decimals: 1,
            default,
        }
    }

    pub fn percent(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            unit: Unit::Percent,
            step: 0.01,
            decimals: 0,
            default,
        }
    }

    pub fn times(range: RangeInclusive<f32>, default: f32) -> Self {
        Self {
            range,
            unit: Unit::Times,
            step: 0.05,
            decimals: 2,
            default,
        }
    }
}

fn slider_with_reset(ui: &mut Ui, value: &mut f32, spec: SliderSpec) -> bool {
    let mut v = f64::from(*value);
    let range = f64::from(*spec.range.start())..=f64::from(*spec.range.end());
    let default = f64::from(spec.default);
    let unit = spec.unit;
    let decimals = spec.decimals;
    let changed = slider_row(ui, &mut v, &range, spec.step, default, |dv| match unit {
        Unit::Px => dv.fixed_decimals(decimals).suffix(" px"),
        Unit::Degrees => dv.fixed_decimals(decimals).suffix("°"),
        Unit::Seconds => dv.fixed_decimals(decimals).suffix(" s"),
        Unit::Times => dv.fixed_decimals(decimals).suffix("×"),
        Unit::Percent => dv
            .custom_formatter(|v, _| format!("{:.0}", v * 100.0))
            .custom_parser(|s| {
                s.trim()
                    .trim_end_matches('%')
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .map(|v| v / 100.0)
            })
            .suffix(" %"),
    });
    if changed {
        *value = v as f32;
    }
    changed
}

/// Linha de slider: trilho, caixa de valor e botão "restaurar".
fn slider_row(
    ui: &mut Ui,
    value: &mut f64,
    range: &RangeInclusive<f64>,
    step: f64,
    default: f64,
    style_value: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> bool {
    let mut changed = false;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if reset_button(ui, (*value - default).abs() > f64::EPSILON) {
            *value = default;
            changed = true;
        }
        ui.spacing_mut().interact_size.x = VALUE_WIDTH;
        let drag = style_value(egui::DragValue::new(value).range(range.clone()).speed(step));
        changed |= ui.add(drag).changed();
        let track = (ui.available_width() - theme::GRID).max(60.0);
        changed |= slider_track(ui, value, range, step, track);
    });
    changed
}

/// Trilho do slider estilo iOS: preenchimento de destaque e botão branco.
fn slider_track(
    ui: &mut Ui,
    value: &mut f64,
    range: &RangeInclusive<f64>,
    step: f64,
    width: f32,
) -> bool {
    let (start, end) = (*range.start(), *range.end());
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(width, theme::MIN_TARGET), Sense::click_and_drag());
    let knob_r = 10.0;
    let track = Rect::from_min_max(
        pos2(rect.left() + knob_r, rect.center().y - 2.0),
        pos2(rect.right() - knob_r, rect.center().y + 2.0),
    );
    let snap = |v: f64| {
        let v = if step > 0.0 {
            (v / step).round() * step
        } else {
            v
        };
        v.clamp(start, end)
    };
    let mut changed = false;
    if response.is_pointer_button_down_on() {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = f64::from(((pos.x - track.left()) / track.width()).clamp(0.0, 1.0));
            let new = snap(start + t * (end - start));
            if (new - *value).abs() > f64::EPSILON {
                *value = new;
                changed = true;
            }
        }
    }
    if response.has_focus() {
        let nudge = ui.input(|i| {
            let right = i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp);
            let left = i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown);
            f64::from(i32::from(right) - i32::from(left))
        });
        if nudge != 0.0 {
            let by = if step > 0.0 {
                step
            } else {
                (end - start) / 100.0
            };
            *value = snap(*value + nudge * by);
            changed = true;
        }
    }
    if changed {
        response.mark_changed();
    }
    let current = *value;
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), current, ""));
    if ui.is_rect_visible(rect) {
        let p = theme::pal();
        let enabled = ui.is_enabled();
        let t = ((*value - start) / (end - start).max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        let x = egui::lerp(track.left()..=track.right(), t);
        let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        ui.painter()
            .rect_filled(track, Rounding::same(2.0), fade(p.fill_3));
        ui.painter().rect_filled(
            Rect::from_min_max(track.min, pos2(x, track.max.y)),
            Rounding::same(2.0),
            fade(p.accent),
        );
        let hover = ui
            .ctx()
            .animate_bool_responsive(response.id, response.hovered() || response.dragged());
        let center = pos2(x, rect.center().y);
        let r = knob_r + hover;
        ui.painter().circle_filled(
            center + vec2(0.0, 1.5),
            r,
            Color32::from_black_alpha(if p.dark { 90 } else { 38 }),
        );
        ui.painter().circle_filled(center, r, fade(Color32::WHITE));
        ui.painter().circle_stroke(
            center,
            r,
            Stroke::new(0.5_f32, Color32::from_black_alpha(40)),
        );
        if response.has_focus() && keyboard_nav(ui.ctx()) {
            ui.painter()
                .circle_stroke(center, r + 3.0, Stroke::new(2.0_f32, p.accent));
        }
    }
    changed
}

/// Botão "restaurar" (seta circular) para voltar ao padrão; invisível (mas
/// ocupa espaço) quando o valor já é o padrão, para manter o alinhamento.
pub fn reset_button(ui: &mut Ui, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(RESET_WIDTH, RESET_WIDTH), Sense::click());
    if !enabled {
        return false;
    }
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id, response.hovered());
    let color = theme::mix(theme::pal().label_3, theme::pal().accent_text, hover);
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect.shrink(2.0),
            Rounding::same(theme::RADIUS_CONTROL),
            theme::mix(theme::pal().card, theme::pal().fill_1, hover),
        );
    }
    paint_reset_icon(ui.painter(), rect.center(), 6.0, color);
    focus_ring(ui, &response, rect.shrink(2.0), theme::RADIUS_CONTROL);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Restaurar o valor padrão")
    });
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Restaurar o valor padrão")
        .clicked()
}

/// Seta circular desenhada à mão (não depende de glifos da fonte).
fn paint_reset_icon(painter: &egui::Painter, center: egui::Pos2, r: f32, color: Color32) {
    use std::f32::consts::PI;
    let stroke = Stroke::new(1.6_f32, color);
    let start = -PI * 0.75;
    let end = PI * 0.95;
    let steps = 18;
    let points: Vec<_> = (0..=steps)
        .map(|i| {
            let a = start + (end - start) * i as f32 / steps as f32;
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
    // Ponta da seta no início do arco.
    let tip = center + vec2(start.cos(), start.sin()) * r;
    painter.line_segment([tip, tip + vec2(-3.5, 0.5)], stroke);
    painter.line_segment([tip, tip + vec2(0.5, 3.5)], stroke);
}

// ------------------------------------------------------------------ foco e acessibilidade

const KB_NAV_ID: &str = "mirax-keyboard-nav";

/// Marca se o último gesto foi de teclado (Tab/setas) ou de mouse; o anel de
/// foco só aparece no primeiro caso. Chamar uma vez por quadro.
pub fn track_input_mode(ctx: &egui::Context) {
    let (pointer, keys) = ctx.input(|i| {
        let keys = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Tab
                        | egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight,
                    pressed: true,
                    ..
                }
            )
        });
        (i.pointer.any_pressed(), keys)
    });
    if keys {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(KB_NAV_ID), true));
    } else if pointer {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(KB_NAV_ID), false));
    }
}

pub fn keyboard_nav(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new(KB_NAV_ID)))
        .unwrap_or(false)
}

/// Anel de foco de teclado em volta de `rect` (widgets pintados à mão).
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() && keyboard_nav(ui.ctx()) {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            Rounding::same(radius + 2.0),
            Stroke::new(2.0_f32, theme::pal().accent),
        );
    }
}

/// Descrição para leitores de tela de um widget pintado à mão.
pub fn describe(response: &Response, kind: egui::WidgetType, label: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(kind, true, label));
}

/// Linha de altura fixa (alvo mínimo) para controles lado a lado dentro de
/// um cartão; evita que um `Layout` da direita para a esquerda ocupe toda a
/// altura restante.
pub fn inline_row<R>(ui: &mut Ui, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(vec2(width, theme::MIN_TARGET), layout, add)
        .inner
}

// ------------------------------------------------------------------ interruptor

/// Interruptor estilo iOS (44 × 26), animado.
pub fn toggle_labeled(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let size = vec2(44.0, theme::MIN_TARGET);
    let (outer, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let value = *on;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), value, label)
    });
    if ui.is_rect_visible(outer) {
        let p = theme::pal();
        let rect = Rect::from_center_size(outer.center(), vec2(44.0, 26.0));
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let press = ui
            .ctx()
            .animate_bool_responsive(response.id.with("p"), response.is_pointer_button_down_on());
        let hover = ui
            .ctx()
            .animate_bool_responsive(response.id.with("h"), response.hovered());
        let off = theme::mix(p.fill_3, p.fill_4, hover * 0.5);
        let mut fill = theme::mix(off, p.accent, t);
        if !ui.is_enabled() {
            fill = fill.gamma_multiply(0.5);
        }
        let radius = rect.height() / 2.0;
        ui.painter().rect_filled(rect, Rounding::same(radius), fill);
        let knob_r = radius - 2.0;
        let stretch = 3.0 * press;
        let left = rect.left() + 2.0;
        let right = rect.right() - 2.0 - 2.0 * knob_r;
        let x0 = egui::lerp(left..=(right - stretch * t), t);
        let knob = Rect::from_min_size(
            pos2(x0, rect.top() + 2.0),
            vec2(2.0 * knob_r + stretch, 2.0 * knob_r),
        );
        let round = Rounding::same(knob_r);
        ui.painter().rect_filled(
            knob.translate(vec2(0.0, 1.0)).expand(0.5),
            round,
            Color32::from_black_alpha(if p.dark { 80 } else { 50 }),
        );
        ui.painter().rect_filled(knob, round, Color32::WHITE);
        focus_ring(ui, &response, rect, radius);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ segmentado

/// Controle segmentado (escolha exclusiva entre poucas opções), com o
/// indicador deslizando até a opção escolhida.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = theme::pal();
    let mut changed = false;
    let font = theme::medium_font(theme::Type::Callout.size());
    let pad = 12.0;
    let height = theme::MIN_TARGET;
    let inset = 2.0;

    let galleys: Vec<_> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER)
        })
        .collect();
    // Espaço curto: aperta o preenchimento (até 6) para o controle caber.
    let text_total: f32 = galleys.iter().map(|g| g.size().x).sum();
    let n = galleys.len() as f32;
    let room = ui.available_width() - 2.0 * inset - text_total;
    let pad = (room / (2.0 * n)).clamp(6.0, pad);
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| (g.size().x + 2.0 * pad).max(36.0))
        .collect();
    let total = widths.iter().sum::<f32>() + 2.0 * inset;

    // Id próprio por controle: vários segmentados podem dividir o mesmo `ui`.
    let base_id = ui.next_auto_id();
    let (outer, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    let track = if p.dark { p.field } else { p.fill_2 };
    ui.painter()
        .rect_filled(outer, Rounding::same(theme::RADIUS_CONTROL), track);

    let mut rects = Vec::with_capacity(options.len());
    let mut x = outer.left() + inset;
    for w in &widths {
        rects.push(Rect::from_min_size(
            pos2(x, outer.top() + inset),
            vec2(*w, height - 2.0 * inset),
        ));
        x += w;
    }
    let anim = ui.style().animation_time;
    let selected_idx = options.iter().position(|(o, _)| *value == *o);
    if let Some(i) = selected_idx {
        let ctx = ui.ctx();
        let left = ctx.animate_value_with_time(base_id.with("ind-x"), rects[i].left(), anim);
        let w = ctx.animate_value_with_time(base_id.with("ind-w"), rects[i].width(), anim);
        let ind = Rect::from_min_size(pos2(left, rects[i].top()), vec2(w, rects[i].height()));
        let radius = Rounding::same(theme::RADIUS_CONTROL - 2.0);
        if p.dark {
            ui.painter().rect_filled(ind, radius, p.fill_3);
        } else {
            ui.painter().rect_filled(
                ind.translate(vec2(0.0, 1.0)),
                radius,
                Color32::from_black_alpha(22),
            );
            ui.painter().rect_filled(ind, radius, p.card);
        }
    }
    for (i, (option, label)) in options.iter().enumerate() {
        let rect = rects[i];
        let response = ui
            .interact(rect, base_id.with(("segmento", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = *value == *option;
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, *label)
        });
        let hover = ui
            .ctx()
            .animate_bool_responsive(response.id, response.hovered() && !selected);
        let color = if selected {
            p.label
        } else {
            theme::mix(p.label_2, p.label, hover)
        };
        let galley = &galleys[i];
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley.clone(), color);
        focus_ring(ui, &response, rect, theme::RADIUS_CONTROL - 2.0);
    }
    changed
}

// ------------------------------------------------------------------ campo de texto

/// Opções de [`text_field`].
#[derive(Default)]
pub struct Field<'a> {
    pub hint: &'a str,
    pub mono: bool,
    /// `None` ocupa a largura disponível.
    pub width: Option<f32>,
    /// Borda vermelha: o conteúdo não é válido.
    pub invalid: bool,
    pub char_limit: Option<usize>,
}

/// Campo de texto de uma linha: fundo próprio, borda fina e anel de foco.
pub fn text_field(ui: &mut Ui, text: &mut dyn egui::TextBuffer, opts: Field<'_>) -> Response {
    let background = ui.painter().add(egui::Shape::Noop);
    let pad = egui::Margin::symmetric(10.0, 7.0);
    let frame = egui::Frame::none().inner_margin(pad).show(ui, |ui| {
        let line = theme::MIN_TARGET - pad.sum().y;
        let inner_w = opts
            .width
            .map_or(ui.available_width(), |w| w - pad.sum().x)
            .max(20.0);
        let mut edit = egui::TextEdit::singleline(text)
            .frame(false)
            .hint_text(opts.hint)
            .desired_width(inner_w);
        if opts.mono {
            edit = edit.font(egui::TextStyle::Monospace);
        }
        if let Some(limit) = opts.char_limit {
            edit = edit.char_limit(limit);
        }
        // Altura fixa de uma linha: não estica com a altura da linha pai.
        ui.allocate_ui(vec2(inner_w, line), |ui| edit.show(ui).response)
            .inner
    });
    let response = frame.inner;
    let outer = frame.response.rect;
    let focused = response.has_focus();
    let (stroke, ring) = if opts.invalid {
        (Stroke::new(1.5_f32, theme::pal().danger), false)
    } else if focused {
        (Stroke::new(1.5_f32, theme::pal().accent), true)
    } else if response.hovered() {
        (Stroke::new(1.0_f32, theme::pal().fill_4), false)
    } else {
        (Stroke::new(1.0_f32, theme::pal().fill_3), false)
    };
    let rect = outer;
    ui.painter().set(
        background,
        egui::epaint::RectShape::new(
            rect,
            Rounding::same(theme::RADIUS_CONTROL),
            theme::pal().field,
            stroke,
        ),
    );
    if ring {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            Rounding::same(theme::RADIUS_CONTROL + 2.0),
            Stroke::new(2.0_f32, theme::accent_alpha(70)),
        );
    }
    response
}

// ------------------------------------------------------------------ pílula

/// Pílula de status com ponto colorido (ex.: "● Ativa").
pub fn status_pill(ui: &mut Ui, text: &str, color: Color32, filled_dot: bool) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, theme::pal().label);
    let size = vec2(galley.size().x + 34.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
    ui.painter()
        .rect_filled(rect, Rounding::same(rect.height() / 2.0), bg);
    let dot = pos2(rect.left() + 14.0, rect.center().y);
    if filled_dot {
        ui.painter().circle_filled(dot, 4.0, color);
    } else {
        ui.painter()
            .circle_stroke(dot, 3.5, Stroke::new(1.5_f32, color));
    }
    ui.painter().galley(
        pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        theme::pal().label,
    );
    response
}

// ------------------------------------------------------------------ botões

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Tonal,
    Destructive,
}

/// Botão com hover e pressão animados e anel de foco.
pub struct Btn {
    text: String,
    kind: ButtonKind,
    compact: bool,
}

impl Btn {
    fn new(text: impl Into<String>, kind: ButtonKind) -> Self {
        Self {
            text: text.into(),
            kind,
            compact: false,
        }
    }

    /// Versão estreita (passos de rotação etc.).
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
}

impl egui::Widget for Btn {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = theme::pal();
        let enabled = ui.is_enabled();
        let font = theme::medium_font(theme::Type::Callout.size());
        let galley = ui
            .painter()
            .layout_no_wrap(self.text.clone(), font, Color32::PLACEHOLDER);
        let pad = if self.compact { 10.0 } else { 16.0 };
        let min_w = if self.compact { 44.0 } else { 64.0 };
        let size = vec2((galley.size().x + 2.0 * pad).max(min_w), theme::MIN_TARGET);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let text = self.text.clone();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text.as_str())
        });
        let hover = ui
            .ctx()
            .animate_bool_responsive(response.id.with("h"), response.hovered() && enabled);
        let press = ui.ctx().animate_bool_responsive(
            response.id.with("p"),
            response.is_pointer_button_down_on() && enabled,
        );
        let tint = if p.dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let (fill, text_color) = match self.kind {
            ButtonKind::Primary => {
                let f = theme::mix(p.accent, tint, 0.10 * hover);
                (theme::mix(f, Color32::BLACK, 0.12 * press), p.on_accent)
            }
            ButtonKind::Tonal => {
                let f = theme::mix(p.fill_1, p.fill_2, hover);
                (theme::mix(f, p.fill_3, press), p.label)
            }
            ButtonKind::Destructive => {
                let f = theme::mix(p.fill_1, p.fill_2, hover);
                let f = theme::mix(f, p.danger, 0.14 * hover + 0.10 * press);
                (f, p.danger)
            }
        };
        let (fill, text_color) = if enabled {
            (fill, text_color)
        } else {
            match self.kind {
                ButtonKind::Primary => (
                    theme::mix(p.card, p.accent, 0.35),
                    p.on_accent.gamma_multiply(0.7),
                ),
                _ => (p.fill_1, p.label_4),
            }
        };
        ui.painter()
            .rect_filled(rect, Rounding::same(theme::RADIUS_CONTROL), fill);
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, text_color);
        // `galley` foi consumido; a cor vem do argumento acima.
        focus_ring(ui, &response, rect, theme::RADIUS_CONTROL);
        if enabled {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Botão de ação principal (preenchido com o destaque).
pub fn primary_button(text: impl Into<String>) -> Btn {
    Btn::new(text, ButtonKind::Primary)
}

/// Botão secundário (tonal).
pub fn button(text: impl Into<String>) -> Btn {
    Btn::new(text, ButtonKind::Tonal)
}

/// Botão destrutivo discreto.
pub fn danger_button(text: impl Into<String>) -> Btn {
    Btn::new(text, ButtonKind::Destructive)
}

// ------------------------------------------------------------------ opção ligável (chip)

/// Pílula ligável (ex.: lados da mira): destaque quando ligada.
pub fn chip(ui: &mut Ui, label: &str, on: bool) -> Response {
    let p = theme::pal();
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::medium_font(theme::Type::Callout.size()),
        Color32::PLACEHOLDER,
    );
    let size = vec2((galley.size().x + 24.0).max(48.0), theme::MIN_TARGET);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let t = ui.ctx().animate_bool_responsive(response.id, on);
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id.with("h"), response.hovered());
    let off = theme::mix(p.fill_1, p.fill_2, hover);
    let fill = theme::mix(off, p.accent, t);
    let pill = Rect::from_center_size(rect.center(), vec2(rect.width(), 28.0));
    ui.painter()
        .rect_filled(pill, Rounding::same(pill.height() / 2.0), fill);
    let color = theme::mix(p.label_2, p.on_accent, t);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    focus_ring(ui, &response, pill, pill.height() / 2.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ seletor (menu)

/// Seletor com menu suspenso próprio. `add_items` desenha as opções com
/// [`menu_item`]; escolher uma opção fecha o menu (use [`close_menu`]).
pub fn select(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    width: f32,
    text: &str,
    add_items: impl FnOnce(&mut Ui),
) {
    let p = theme::pal();
    let id = ui.make_persistent_id(id_salt);
    let (rect, response) = ui.allocate_exact_size(vec2(width, theme::MIN_TARGET), Sense::click());
    let open = ui.memory(|m| m.is_popup_open(id));
    let hover = ui
        .ctx()
        .animate_bool_responsive(id.with("h"), response.hovered() || open);
    ui.painter().rect_filled(
        rect,
        Rounding::same(theme::RADIUS_CONTROL),
        theme::mix(p.fill_1, p.fill_2, hover),
    );
    let galley = ui.painter().layout(
        text.to_owned(),
        theme::medium_font(theme::Type::Callout.size()),
        p.label,
        rect.width() - 40.0,
    );
    ui.painter().galley(
        pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.label,
    );
    icons::paint(
        ui.painter(),
        Icon::ChevronDown,
        pos2(rect.right() - 16.0, rect.center().y),
        14.0,
        p.label_2,
    );
    focus_ring(ui, &response, rect, theme::RADIUS_CONTROL);
    describe(&response, egui::WidgetType::ComboBox, text);
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    egui::popup::popup_below_widget(
        ui,
        id,
        &response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            egui::ScrollArea::vertical()
                .max_height(340.0)
                .show(ui, add_items);
        },
    );
}

pub fn close_menu(ui: &Ui) {
    ui.memory_mut(|m| m.close_popup());
}

/// Opção de um menu: marca de seleção à direita.
pub fn menu_item(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let p = theme::pal();
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::MIN_TARGET),
        Sense::click(),
    );
    describe(&response, egui::WidgetType::SelectableLabel, text);
    let hover = ui
        .ctx()
        .animate_bool_responsive(response.id, response.hovered());
    if hover > 0.0 {
        ui.painter().rect_filled(
            rect,
            Rounding::same(theme::RADIUS_CONTROL - 2.0),
            theme::mix(p.card, p.fill_2, hover),
        );
    }
    let font = if selected {
        theme::medium_font(theme::Type::Callout.size())
    } else {
        theme::Type::Callout.font()
    };
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        p.label,
    );
    if selected {
        icons::paint(
            ui.painter(),
            Icon::Check,
            pos2(rect.right() - 16.0, rect.center().y),
            16.0,
            p.accent_text,
        );
    }
    focus_ring(ui, &response, rect, theme::RADIUS_CONTROL - 2.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Linha separadora fina dentro de um menu.
pub fn menu_separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, theme::pal().separator),
    );
}

/// Texto de atalho ou comando numa "tecla": nunca é cortado nem quebrado.
pub fn keycap(ui: &mut Ui, text: &str) -> Response {
    egui::Frame::none()
        .fill(theme::pal().field)
        .stroke(Stroke::new(1.0_f32, theme::pal().separator))
        .rounding(Rounding::same(theme::RADIUS_CONTROL - 2.0))
        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(text)
                        .monospace()
                        .color(theme::pal().accent_text),
                )
                .extend(),
            );
        })
        .response
}
