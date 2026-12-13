//! Componentes reutilizáveis: cartões agrupados, linhas com coluna de
//! rótulo alinhada, sliders com unidade e "restaurar", interruptor,
//! controle segmentado e pílulas de status.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, FontId, Layout, Rect, Response, RichText,
    Rounding, Sense, Stroke, Ui, WidgetText,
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
const RESET_WIDTH: f32 = 24.0;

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

/// Marca "?" discreta: o texto explicativo aparece ao passar o mouse.
pub fn help_tip(ui: &mut Ui, text: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    let color = if response.hovered() {
        theme::pal().accent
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
            let mut changed = false;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if reset_button(ui, *value != default) {
                    *value = default;
                    changed = true;
                }
                ui.spacing_mut().interact_size.x = VALUE_WIDTH;
                ui.spacing_mut().slider_width =
                    (ui.available_width() - VALUE_WIDTH - theme::GRID).max(60.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    changed |= ui
                        .add(egui::Slider::new(value, range).suffix(" px"))
                        .changed();
                });
            });
            changed
        })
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
                        toggle(ui, value).changed()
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
    let mut changed = false;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if reset_button(ui, (*value - spec.default).abs() > f32::EPSILON) {
            *value = spec.default;
            changed = true;
        }
        ui.spacing_mut().interact_size.x = VALUE_WIDTH;
        ui.spacing_mut().slider_width =
            (ui.available_width() - VALUE_WIDTH - theme::GRID).max(60.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let decimals = spec.decimals;
            let mut slider = egui::Slider::new(value, spec.range.clone()).step_by(spec.step);
            slider = match spec.unit {
                Unit::Px => slider.fixed_decimals(decimals).suffix(" px"),
                Unit::Degrees => slider.fixed_decimals(decimals).suffix("°"),
                Unit::Times => slider.fixed_decimals(decimals).suffix("×"),
                Unit::Percent => slider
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
            };
            changed |= ui.add(slider).changed();
        });
    });
    changed
}

/// Botão "↺" para voltar ao padrão; invisível (mas ocupa espaço) quando
/// o valor já é o padrão, para manter o alinhamento.
pub fn reset_button(ui: &mut Ui, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(RESET_WIDTH, RESET_WIDTH), Sense::click());
    if !enabled {
        return false;
    }
    let color = if response.hovered() {
        theme::pal().accent
    } else {
        theme::pal().label_3
    };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(6.0), theme::pal().fill_1);
    }
    paint_reset_icon(ui.painter(), rect.center(), 6.0, color);
    let response = response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Restaurar o valor padrão");
    response.clicked()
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

// ------------------------------------------------------------------ interruptor

/// Interruptor estilo iOS/macOS.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let size = vec2(40.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, "")
    });
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let off_fill = if response.hovered() {
            theme::pal().fill_2
        } else {
            theme::pal().fill_1
        };
        let mut fill = theme::mix(off_fill, theme::pal().accent, t);
        if !ui.is_enabled() {
            fill = fill.gamma_multiply(0.5);
        }
        let radius = rect.height() / 2.0;
        ui.painter().rect_filled(rect, Rounding::same(radius), fill);
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        let knob = pos2(knob_x, rect.center().y);
        ui.painter().circle_filled(
            knob + vec2(0.0, 1.0),
            radius - 3.0,
            Color32::from_black_alpha(60),
        );
        ui.painter()
            .circle_filled(knob, radius - 3.0, Color32::from_gray(248));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ------------------------------------------------------------------ segmentado

/// Controle segmentado (escolha exclusiva entre poucas opções).
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    let font = theme::Type::Callout.font();
    let pad = vec2(10.0, 4.0);
    let height = 26.0;

    let galleys: Vec<_> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), theme::pal().label)
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| (g.size().x + 2.0 * pad.x).max(32.0))
        .collect();
    let total = widths.iter().sum::<f32>() + 4.0;

    // Id próprio por controle: vários segmentados podem dividir o mesmo `ui`.
    let base_id = ui.next_auto_id();
    let (outer, _) = ui.allocate_exact_size(vec2(total, height + 4.0), Sense::hover());
    ui.painter()
        .rect_filled(outer, Rounding::same(8.0), theme::pal().field);

    let mut x = outer.left() + 2.0;
    for (i, (option, _)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(pos2(x, outer.top() + 2.0), vec2(widths[i], height));
        x += widths[i];
        let id = base_id.with(("segmento", i));
        let response = ui
            .interact(rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = *value == *option;
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
        if selected {
            ui.painter()
                .rect_filled(rect, Rounding::same(6.0), theme::pal().fill_3);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, Rounding::same(6.0), theme::pal().fill_1);
        }
        let color = if selected {
            theme::pal().label
        } else {
            theme::pal().label_2
        };
        let galley = &galleys[i];
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley.clone(), color);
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
    let mut edit = egui::TextEdit::singleline(text)
        .frame(false)
        .hint_text(opts.hint)
        .desired_width(opts.width.unwrap_or(f32::INFINITY))
        .margin(vec2(10.0, 7.0));
    if opts.mono {
        edit = edit.font(egui::TextStyle::Monospace);
    }
    if let Some(limit) = opts.char_limit {
        edit = edit.char_limit(limit);
    }
    let response = edit.show(ui).response;
    let focused = response.has_focus();
    let (stroke, ring) = if opts.invalid {
        (Stroke::new(1.5_f32, theme::pal().danger), false)
    } else if focused {
        (Stroke::new(1.5_f32, theme::pal().accent), true)
    } else if response.hovered() {
        (Stroke::new(1.0_f32, theme::pal().fill_3), false)
    } else {
        (Stroke::new(1.0_f32, theme::pal().card_stroke), false)
    };
    let rect = response.rect;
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

/// Botão de ação principal (preenchido com o acento).
pub fn primary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(text.into())
            .color(theme::pal().on_accent)
            .strong(),
    )
    .fill(theme::pal().accent)
    .min_size(vec2(0.0, 30.0))
}

/// Botão secundário (cinza).
pub fn button(text: impl Into<WidgetText>) -> egui::Button<'static> {
    egui::Button::new(text).min_size(vec2(0.0, 30.0))
}

/// Botão destrutivo discreto.
pub fn danger_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(theme::pal().danger))
        .min_size(vec2(0.0, 30.0))
}
