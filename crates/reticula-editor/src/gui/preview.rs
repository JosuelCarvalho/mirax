//! Pré-visualização ao vivo (elemento principal da janela): rasteriza a
//! mira com o mesmo renderizador do overlay (pixel a pixel idêntico) e a
//! desenha sobre um fundo de teste. Zoom e fundo ficam numa barra compacta.

use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Align, Color32, ColorImage, FontId, Layout, Painter, Rect, RichText,
    Rounding, Sense, Stroke, TextureHandle, TextureOptions, Ui,
};
use reticula_application::CrosshairRenderer;
use reticula_domain::Crosshair;

use super::{theme, widgets};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Background {
    Dark,
    Light,
    Scene,
    Checker,
}

const BACKGROUNDS: [(Background, &str); 4] = [
    (Background::Scene, "Cena"),
    (Background::Dark, "Escuro"),
    (Background::Light, "Claro"),
    (Background::Checker, "Xadrez"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Zoom(u8);

const ZOOMS: [(Zoom, &str); 4] = [
    (Zoom(1), "1×"),
    (Zoom(2), "2×"),
    (Zoom(4), "4×"),
    (Zoom(8), "8×"),
];

pub struct PreviewPanel {
    renderer: Arc<dyn CrosshairRenderer>,
    texture: Option<TextureHandle>,
    /// Mira que gerou a textura atual (evita rasterizar a cada quadro).
    rendered_for: Option<Crosshair>,
    zoom: Zoom,
    background: Background,
}

impl PreviewPanel {
    pub fn new(renderer: Arc<dyn CrosshairRenderer>) -> Self {
        Self {
            renderer,
            texture: None,
            rendered_for: None,
            zoom: Zoom(4),
            background: Background::Scene,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, crosshair: &Crosshair, visible_in_overlay: bool) {
        // Barra compacta da prévia: fundo à esquerda, zoom à direita.
        ui.horizontal(|ui| {
            ui.label(RichText::new("Fundo").color(theme::TEXT_SECONDARY));
            widgets::segmented(ui, &mut self.background, &BACKGROUNDS);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::segmented(ui, &mut self.zoom, &ZOOMS);
                ui.label(RichText::new("Zoom").color(theme::TEXT_SECONDARY));
            });
        });
        ui.add_space(theme::GRID);

        self.refresh_texture(ui.ctx(), crosshair);

        let caption_height = 24.0;
        let size = ui.available_size() - vec2(0.0, caption_height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect.expand(8.0));
        paint_background(&painter, rect, self.background);

        let zoom = f32::from(self.zoom.0);
        let mut real_size = None;
        if let Some(texture) = &self.texture {
            let ppp = ui.ctx().pixels_per_point();
            let [w, h] = texture.size();
            real_size = Some((w, h));
            // Tamanho em pontos para que 1 texel = `zoom` pixels físicos.
            let size = vec2(w as f32, h as f32) * zoom / ppp;
            // Centro alinhado à grade de pixels físicos: mantém a nitidez.
            let c = rect.center();
            let center = pos2((c.x * ppp).round() / ppp, (c.y * ppp).round() / ppp);
            let image_rect = Rect::from_center_size(center, size);
            painter.with_clip_rect(rect).image(
                texture.id(),
                image_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // Cantos arredondados: "máscara" com a cor do painel + borda fina.
        let r = theme::RADIUS_CARD + 2.0;
        painter.rect_stroke(
            rect.expand(4.0),
            Rounding::same(r + 4.0),
            Stroke::new(8.0_f32, theme::BG_WINDOW),
        );
        painter.rect_stroke(
            rect,
            Rounding::same(r),
            Stroke::new(1.0_f32, theme::CARD_STROKE),
        );

        if !visible_in_overlay {
            hidden_chip(&painter, rect);
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut text = String::from("Em 1×, cada pixel da prévia é um pixel da tela.");
            if let Some((w, h)) = real_size {
                text.push_str(&format!("  ·  Área da mira: {w}×{h} px"));
            }
            widgets::helper(ui, text);
        });
    }

    fn refresh_texture(&mut self, ctx: &egui::Context, crosshair: &Crosshair) {
        if self.rendered_for.as_ref() == Some(crosshair) && self.texture.is_some() {
            return;
        }
        let rendered = self.renderer.render(crosshair);
        self.rendered_for = Some(crosshair.clone());

        if rendered.width == 0 || rendered.height == 0 {
            self.texture = None;
            return;
        }
        let image = ColorImage::from_rgba_premultiplied(
            [rendered.width as usize, rendered.height as usize],
            &rendered.rgba,
        );
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::NEAREST),
            None => {
                self.texture = Some(ctx.load_texture("mira", image, TextureOptions::NEAREST));
            }
        }
    }
}

/// Aviso sobre a prévia quando a mira está oculta no overlay.
fn hidden_chip(painter: &Painter, rect: Rect) {
    let galley = painter.layout_no_wrap(
        "Mira oculta no overlay".to_owned(),
        FontId::proportional(13.0),
        theme::TEXT,
    );
    let size = galley.size() + vec2(28.0, 12.0);
    let chip = Rect::from_min_size(rect.min + vec2(12.0, 12.0), size);
    painter.rect_filled(
        chip,
        Rounding::same(size.y / 2.0),
        Color32::from_black_alpha(170),
    );
    painter.circle_stroke(
        pos2(chip.left() + 12.0, chip.center().y),
        3.5,
        Stroke::new(1.5_f32, theme::WARNING),
    );
    painter.galley(
        pos2(chip.left() + 22.0, chip.center().y - galley.size().y / 2.0),
        galley,
        theme::TEXT,
    );
}

// ------------------------------------------------------------------ fundos

fn paint_background(painter: &Painter, rect: Rect, bg: Background) {
    match bg {
        Background::Dark => {
            painter.rect_filled(rect, 0.0, Color32::from_rgb(24, 26, 30));
        }
        Background::Light => {
            painter.rect_filled(rect, 0.0, Color32::from_rgb(232, 232, 228));
        }
        Background::Checker => paint_checker(painter, rect),
        Background::Scene => paint_scene(painter, rect),
    }
}

fn paint_checker(painter: &Painter, rect: Rect) {
    const CELL: f32 = 16.0;
    let light = Color32::from_gray(200);
    let dark = Color32::from_gray(120);
    painter.rect_filled(rect, 0.0, light);
    let cols = (rect.width() / CELL).ceil() as i32;
    let rows = (rect.height() / CELL).ceil() as i32;
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 1 {
                let min = rect.min + vec2(col as f32 * CELL, row as f32 * CELL);
                painter.rect_filled(Rect::from_min_size(min, vec2(CELL, CELL)), 0.0, dark);
            }
        }
    }
}

/// Cena simples de jogo: céu, chão, prédios e caixas, para avaliar o
/// contraste da mira sobre cores variadas.
fn paint_scene(painter: &Painter, rect: Rect) {
    let horizon = rect.top() + rect.height() * 0.55;
    let (w, h) = (rect.width(), rect.height());
    let at = |fx: f32, fy: f32| pos2(rect.left() + w * fx, rect.top() + h * fy);
    let block =
        |fx0: f32, fy0: f32, fx1: f32, fy1: f32| Rect::from_min_max(at(fx0, fy0), at(fx1, fy1));

    // Céu em duas faixas e chão.
    painter.rect_filled(
        Rect::from_min_max(rect.min, pos2(rect.right(), horizon)),
        0.0,
        Color32::from_rgb(120, 170, 220),
    );
    painter.rect_filled(
        block(0.0, 0.0, 1.0, 0.2),
        0.0,
        Color32::from_rgb(90, 140, 205),
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(rect.left(), horizon), rect.max),
        0.0,
        Color32::from_rgb(150, 125, 90),
    );
    painter.rect_filled(
        block(0.0, 0.8, 1.0, 1.0),
        0.0,
        Color32::from_rgb(125, 102, 72),
    );

    // Nuvem.
    painter.rect_filled(
        block(0.12, 0.12, 0.30, 0.17),
        6.0,
        Color32::from_rgb(235, 240, 248),
    );
    painter.rect_filled(
        block(0.66, 0.08, 0.80, 0.12),
        6.0,
        Color32::from_rgb(235, 240, 248),
    );

    // Prédios no horizonte.
    let buildings = [
        (0.02, 0.30, 0.14, Color32::from_rgb(70, 75, 85)),
        (0.16, 0.38, 0.27, Color32::from_rgb(95, 92, 88)),
        (0.58, 0.26, 0.70, Color32::from_rgb(60, 62, 70)),
        (0.72, 0.40, 0.86, Color32::from_rgb(110, 100, 90)),
        (0.88, 0.33, 0.98, Color32::from_rgb(80, 85, 95)),
    ];
    for (x0, top, x1, color) in buildings {
        painter.rect_filled(block(x0, top, x1, 0.55), 0.0, color);
    }

    // Parede clara atrás do centro e caixas no chão.
    painter.rect_filled(
        block(0.36, 0.34, 0.54, 0.55),
        0.0,
        Color32::from_rgb(215, 205, 185),
    );
    painter.rect_filled(
        block(0.30, 0.60, 0.42, 0.76),
        2.0,
        Color32::from_rgb(160, 110, 55),
    );
    painter.rect_filled(
        block(0.60, 0.52, 0.72, 0.70),
        2.0,
        Color32::from_rgb(70, 110, 60),
    );
    painter.rect_filled(
        block(0.46, 0.48, 0.52, 0.53),
        0.0,
        Color32::from_rgb(30, 30, 34),
    );

    // Linha do horizonte.
    painter.hline(
        rect.x_range(),
        horizon,
        egui::Stroke::new(1.0_f32, Color32::from_rgb(85, 80, 70)),
    );
}
