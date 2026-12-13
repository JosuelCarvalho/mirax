//! Pré-visualização ao vivo (elemento principal da janela): rasteriza a
//! mira com o mesmo renderizador do overlay (pixel a pixel idêntico) e a
//! desenha sobre um fundo de teste. Fundo, zoom e o enquadramento do
//! cenário ficam numa barra compacta acima.
//!
//! Fundos com imagem ("Cena" e "Minhas capturas") podem ser arrastados e
//! aproximados com a roda do mouse (lógica pura em [`super::scene_view`]);
//! a mira fica sempre no centro, como no jogo. As imagens são decodificadas
//! numa thread de apoio (caso de uso `PreviewBackgrounds`) e guardadas em
//! cache como texturas.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, pos2, vec2, Color32, ColorImage, CursorIcon, FontId, Painter, Rect, RichText, Rounding,
    Sense, Stroke, TextureHandle, TextureOptions, Ui,
};
use mirax_application::{CrosshairRenderer, DecodedImage, PreviewBackgrounds};
use mirax_domain::{pulse, Crosshair};

use super::scene_view::{self, SceneView, Size};
use super::{theme, widgets};

/// Fundo "Cena": imagem original gerada por IA para o projeto
/// (`assets/scene/cena.jpg`). Para trocar, substitua o arquivo (JPG ou PNG
/// de qualquer tamanho; é exibido cobrindo a prévia). Se não decodificar,
/// a prévia usa o cenário desenhado em [`paint_scene`].
const SCENE_IMAGE: &[u8] = include_bytes!("../../../../assets/scene/cena.jpg");

/// Quantas capturas mostrar na faixa de miniaturas.
const MAX_SCREENSHOTS: usize = 24;
/// Maior lado das miniaturas (pixels).
const THUMB_SIDE: u32 = 192;
const THUMB_SIZE: egui::Vec2 = egui::Vec2::new(96.0, 54.0);

const EMPTY_SHOTS: &str = "Nenhuma captura do CS2 ainda — no jogo, aperte F12 para tirar uma.";
const PAN_HINT: &str =
    "Arraste para mover o cenário · role para aproximar · duplo clique recentraliza";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Background {
    Scene,
    Captures,
    Dark,
    Light,
    Checker,
}

const BACKGROUNDS: [(Background, &str); 5] = [
    (Background::Scene, "Cena"),
    (Background::Captures, "Minhas capturas"),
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

/// Imagem em cache (ou a caminho).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ImageKey {
    Scene,
    Thumb(PathBuf),
    Full(PathBuf),
}

enum ImageSource {
    Embedded(&'static [u8]),
    File(PathBuf),
}

struct LoadRequest {
    key: ImageKey,
    source: ImageSource,
    max_side: Option<u32>,
}

type LoadResult = (ImageKey, Result<DecodedImage, String>);

/// Decodifica imagens fora da thread da interface.
struct ImageWorker {
    requests: Sender<LoadRequest>,
    results: Receiver<LoadResult>,
}

impl ImageWorker {
    fn spawn(uc: Arc<PreviewBackgrounds>, ctx: egui::Context) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<LoadRequest>();
        let (res_tx, res_rx) = mpsc::channel();
        thread::Builder::new()
            .name("mirax-imagens".into())
            .spawn(move || {
                while let Ok(req) = req_rx.recv() {
                    let result = match req.source {
                        ImageSource::Embedded(bytes) => uc.decode(bytes, req.max_side),
                        ImageSource::File(path) => uc.load(&path, req.max_side),
                    };
                    if res_tx
                        .send((req.key, result.map_err(|e| e.to_string())))
                        .is_err()
                    {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("thread de imagens");
        Self {
            requests: req_tx,
            results: res_rx,
        }
    }
}

/// Texturas carregadas + o que está pendente ou falhou.
#[derive(Default)]
struct ImageCache {
    textures: HashMap<ImageKey, TextureHandle>,
    pending: HashSet<ImageKey>,
    failed: HashSet<ImageKey>,
}

pub struct PreviewPanel {
    renderer: Arc<dyn CrosshairRenderer>,
    backgrounds: Arc<PreviewBackgrounds>,
    texture: Option<TextureHandle>,
    /// Mira (e expansão do pulso) que geraram a textura atual (evita
    /// rasterizar a cada quadro).
    rendered_for: Option<(Crosshair, f32)>,
    zoom: Zoom,
    background: Background,

    worker: Option<ImageWorker>,
    images: ImageCache,
    /// Capturas encontradas (procuradas ao abrir "Minhas capturas").
    screenshots: Option<Vec<PathBuf>>,
    /// Captura (ou imagem escolhida) em uso — lembrada durante a sessão.
    selected: Option<PathBuf>,
    choosing_path: bool,
    path_input: String,
    path_error: Option<String>,
    view: SceneView,
}

impl PreviewPanel {
    pub fn new(renderer: Arc<dyn CrosshairRenderer>, backgrounds: Arc<PreviewBackgrounds>) -> Self {
        Self {
            renderer,
            backgrounds,
            texture: None,
            rendered_for: None,
            zoom: Zoom(4),
            background: Background::Scene,
            worker: None,
            images: ImageCache::default(),
            screenshots: None,
            selected: None,
            choosing_path: false,
            path_input: String::new(),
            path_error: None,
            view: SceneView::default(),
        }
    }

    /// `dynamic_px`: expansão da simulação da mira dinâmica (px reais); soma-se
    /// à do pulso (autônomo, no relógio da interface) num único `render_expanded`.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        crosshair: &Crosshair,
        dynamic_px: f32,
        visible_in_overlay: bool,
    ) {
        self.receive_images(ui.ctx());
        self.toolbar(ui);
        if self.background == Background::Captures {
            ui.add_space(theme::GRID);
            self.captures_bar(ui);
        }
        ui.add_space(theme::GRID);

        self.refresh_texture(ui.ctx(), crosshair, dynamic_px);

        let caption_height = 24.0;
        let size = ui.available_size() - vec2(0.0, caption_height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect.expand(8.0));
        let zoom = f32::from(self.zoom.0);
        let ppp = ui.ctx().pixels_per_point();

        // Fundo: imagem enquadrável ou cor/padrão fixo.
        let scenery = self.scenery_texture(ui.ctx());
        let movable = scenery.is_some();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(24, 26, 30));
        match &scenery {
            Some(texture) => {
                let [w, h] = texture.size();
                let image: Size = (w as f32, h as f32);
                let view: Size = (rect.width(), rect.height());
                let base = match self.background {
                    Background::Captures => scene_view::true_scale_size(image, zoom, ppp),
                    _ => scene_view::cover_size(image, view),
                };
                self.handle_pan_zoom(ui, &response, rect, base, view);
                let ((x, y), (w, h)) = self.view.image_rect(base);
                let min = rect.center() + vec2(x, y);
                painter.with_clip_rect(rect).image(
                    texture.id(),
                    Rect::from_min_size(min, vec2(w, h)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            None => self.paint_plain_background(&painter, rect),
        }

        let mut real_size = None;
        if let Some(texture) = &self.texture {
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
            Stroke::new(8.0_f32, theme::pal().window),
        );
        painter.rect_stroke(
            rect,
            Rounding::same(r),
            Stroke::new(1.0_f32, theme::pal().card_stroke),
        );

        if !visible_in_overlay {
            hidden_chip(&painter, rect);
        }

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let text = if movable {
                PAN_HINT.to_owned()
            } else {
                let mut text = String::from("Em 1×, cada pixel da prévia é um pixel da tela.");
                if let Some((w, h)) = real_size {
                    text.push_str(&format!("  ·  Área da mira: {w}×{h} px"));
                }
                text
            };
            widgets::helper(ui, text);
        });
    }

    /// Barra da prévia: fundo; zoom da mira e "Recentralizar".
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Fundo").color(theme::pal().label_2));
            let before = self.background;
            // Painel estreito: as cinco opções viram um menu.
            if ui.available_width() < 400.0 {
                let current = BACKGROUNDS
                    .iter()
                    .find(|(b, _)| *b == self.background)
                    .map_or("", |(_, label)| *label);
                widgets::select(ui, "fundo-da-previa", 170.0, current, |ui| {
                    for (background, label) in BACKGROUNDS {
                        if widgets::menu_item(ui, self.background == background, label).clicked() {
                            self.background = background;
                            widgets::close_menu(ui);
                        }
                    }
                });
            } else {
                widgets::segmented(ui, &mut self.background, &BACKGROUNDS);
            }
            if before != self.background {
                self.view.reset();
                if self.background == Background::Captures && self.screenshots.is_none() {
                    self.refresh_screenshots();
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Zoom da mira").color(theme::pal().label_2));
            widgets::segmented(ui, &mut self.zoom, &ZOOMS);
            let movable = matches!(self.background, Background::Scene | Background::Captures);
            if movable
                && ui
                    .add_enabled(!self.view.is_default(), widgets::button("Recentralizar"))
                    .on_hover_text("Volta o cenário para a posição e o tamanho iniciais.")
                    .clicked()
            {
                self.view.reset();
            }
        });
    }

    /// Faixa de "Minhas capturas": miniaturas (mais recentes primeiro) e
    /// "Escolher imagem…".
    fn captures_bar(&mut self, ui: &mut Ui) {
        let shots = self.screenshots.clone().unwrap_or_default();
        // Sem capturas: o aviso aparece no centro da prévia.
        if !shots.is_empty() {
            egui::ScrollArea::horizontal()
                .id_salt("capturas")
                .max_height(THUMB_SIZE.y + 8.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for path in &shots {
                            self.thumbnail(ui, path);
                        }
                    });
                });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(widgets::button("Escolher imagem…"))
                .on_hover_text("Use qualquer imagem PNG ou JPG do seu computador.")
                .clicked()
            {
                self.choosing_path = !self.choosing_path;
            }
            if ui
                .add(widgets::button("Procurar de novo"))
                .on_hover_text("Procura novas capturas do CS2 (F12 no jogo).")
                .clicked()
            {
                self.refresh_screenshots();
            }
        });
        if self.choosing_path {
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.path_input)
                        .hint_text(crate::gui::platform::PREVIEW_PATH_HINT)
                        .desired_width(ui.available_width() - 70.0),
                );
                let submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add(widgets::primary_button("Usar")).clicked() || submit {
                    self.use_path();
                }
            });
            if let Some(err) = &self.path_error {
                ui.label(
                    RichText::new(err)
                        .size(theme::SIZE_SMALL)
                        .color(theme::pal().warning),
                );
            }
        }
    }

    fn thumbnail(&mut self, ui: &mut Ui, path: &PathBuf) {
        let key = ImageKey::Thumb(path.clone());
        self.request(
            key.clone(),
            ImageSource::File(path.clone()),
            Some(THUMB_SIDE),
        );
        let (rect, response) = ui.allocate_exact_size(THUMB_SIZE, Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(6.0), theme::THUMB_BG);
        if let Some(tex) = self.images.textures.get(&key) {
            let [w, h] = tex.size();
            // Recorte central para caber no quadro 16:9.
            let (cw, ch) =
                scene_view::cover_size((w as f32, h as f32), (rect.width(), rect.height()));
            let uv_w = rect.width() / cw;
            let uv_h = rect.height() / ch;
            let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(uv_w, uv_h));
            painter.image(tex.id(), rect, uv, Color32::WHITE);
        } else if !self.images.failed.contains(&key) {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "…",
                theme::Type::Caption.font(),
                theme::pal().label_3,
            );
        }
        let selected = self.selected.as_ref() == Some(path);
        let stroke = if selected {
            Stroke::new(2.0_f32, theme::pal().accent)
        } else if response.hovered() {
            Stroke::new(1.0_f32, theme::pal().label_2)
        } else {
            Stroke::new(1.0_f32, theme::pal().card_stroke)
        };
        painter.rect_stroke(rect, Rounding::same(6.0), stroke);
        if response.clicked() && !selected {
            self.selected = Some(path.clone());
            self.view.reset();
        }
        response.on_hover_text(
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
    }

    fn use_path(&mut self) {
        let text = self.path_input.trim();
        let path = if let Some(rest) = text.strip_prefix("~/") {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(rest))
                .unwrap_or_else(|| PathBuf::from(text))
        } else {
            PathBuf::from(text)
        };
        if text.is_empty() {
            self.path_error = Some("Digite o caminho de uma imagem PNG ou JPG.".into());
        } else if !path.is_file() {
            self.path_error = Some("Não encontramos esse arquivo. Confira o caminho.".into());
        } else {
            let key = ImageKey::Full(path.clone());
            self.images.failed.remove(&key);
            self.path_error = None;
            self.selected = Some(path);
            self.choosing_path = false;
            self.view.reset();
        }
    }

    fn refresh_screenshots(&mut self) {
        let shots = self.backgrounds.screenshots(MAX_SCREENSHOTS);
        if self.selected.is_none() {
            self.selected = shots.first().cloned();
        }
        self.screenshots = Some(shots);
    }

    /// Textura do cenário atual, se o fundo for uma imagem já carregada.
    fn scenery_texture(&mut self, ctx: &egui::Context) -> Option<TextureHandle> {
        let key = match self.background {
            Background::Scene => {
                self.ensure_worker(ctx);
                self.request(ImageKey::Scene, ImageSource::Embedded(SCENE_IMAGE), None);
                ImageKey::Scene
            }
            Background::Captures => {
                let path = self.selected.clone()?;
                let key = ImageKey::Full(path.clone());
                self.request(key.clone(), ImageSource::File(path), None);
                key
            }
            _ => return None,
        };
        self.images.textures.get(&key).cloned()
    }

    fn paint_plain_background(&self, painter: &Painter, rect: Rect) {
        match self.background {
            Background::Dark => {
                painter.rect_filled(rect, 0.0, Color32::from_rgb(24, 26, 30));
            }
            Background::Light => {
                painter.rect_filled(rect, 0.0, Color32::from_rgb(232, 232, 228));
            }
            Background::Checker => paint_checker(painter, rect),
            // Cena ainda carregando (ou imagem inválida): cenário desenhado.
            Background::Scene => paint_scene(painter, rect),
            Background::Captures => {
                let text = match &self.selected {
                    None => EMPTY_SHOTS.to_owned(),
                    Some(p) if self.images.failed.contains(&ImageKey::Full(p.clone())) => {
                        "Não foi possível abrir esta imagem. Escolha outra.".to_owned()
                    }
                    Some(_) => "Carregando…".to_owned(),
                };
                painter.text(
                    rect.center() + vec2(0.0, 48.0),
                    egui::Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(14.0),
                    theme::pal().label_2,
                );
            }
        }
    }

    /// Arrastar, roda do mouse e duplo clique sobre o cenário.
    fn handle_pan_zoom(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        rect: Rect,
        base: Size,
        view: Size,
    ) {
        if response.double_clicked() {
            self.view.reset();
        }
        if response.dragged() {
            let d = response.drag_delta();
            self.view.drag((d.x, d.y), base, view);
        }
        if response.hovered() {
            let icon = if response.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(icon);
            let (scroll, pinch, pointer) =
                ui.input(|i| (i.raw_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
            let factor = (scroll * 0.002).exp() * pinch;
            if (factor - 1.0).abs() > f32::EPSILON {
                let p = pointer.unwrap_or(rect.center()) - rect.center();
                self.view.zoom_at(factor, (p.x, p.y), base, view);
            }
        }
        // A janela pode ter mudado de tamanho.
        self.view.clamp(base, view);
    }

    fn ensure_worker(&mut self, ctx: &egui::Context) {
        if self.worker.is_none() {
            self.worker = Some(ImageWorker::spawn(self.backgrounds.clone(), ctx.clone()));
        }
    }

    /// Pede a imagem ao worker, se ainda não estiver carregada/pedida.
    fn request(&mut self, key: ImageKey, source: ImageSource, max_side: Option<u32>) {
        let c = &self.images;
        if c.textures.contains_key(&key) || c.pending.contains(&key) || c.failed.contains(&key) {
            return;
        }
        let Some(worker) = &self.worker else { return };
        if worker
            .requests
            .send(LoadRequest {
                key: key.clone(),
                source,
                max_side,
            })
            .is_ok()
        {
            self.images.pending.insert(key);
        }
    }

    fn receive_images(&mut self, ctx: &egui::Context) {
        self.ensure_worker(ctx);
        let Some(worker) = &self.worker else { return };
        while let Ok((key, result)) = worker.results.try_recv() {
            self.images.pending.remove(&key);
            match result {
                Ok(img) => {
                    let image = ColorImage::from_rgba_unmultiplied(
                        [img.width as usize, img.height as usize],
                        &img.rgba,
                    );
                    let name = format!("fundo-{key:?}");
                    let tex = ctx.load_texture(name, image, TextureOptions::LINEAR);
                    self.images.textures.insert(key, tex);
                }
                Err(e) => {
                    eprintln!("mirax: não foi possível abrir a imagem de fundo ({e})");
                    if matches!(key, ImageKey::Full(_)) && self.background == Background::Captures {
                        self.path_error = Some("Não foi possível abrir esta imagem.".into());
                    }
                    self.images.failed.insert(key);
                }
            }
        }
    }

    fn refresh_texture(&mut self, ctx: &egui::Context, crosshair: &Crosshair, dynamic_px: f32) {
        // Pulso: relógio da própria interface, e novos quadros só enquanto
        // o pulso está ligado (sem ele a prévia continua parada). A mira
        // dinâmica simulada soma a sua parte à do pulso.
        let pulse_px = if pulse::is_active(crosshair) {
            ctx.request_repaint_after(Duration::from_millis(33));
            pulse::expansion_px(crosshair, ctx.input(|i| i.time) as f32)
        } else {
            0.0
        };
        let expansion = pulse::quantize_px(crosshair, pulse_px + dynamic_px);
        if self
            .rendered_for
            .as_ref()
            .is_some_and(|(c, e)| c == crosshair && *e == expansion)
            && self.texture.is_some()
        {
            return;
        }
        let rendered = self.renderer.render_expanded(crosshair, expansion);
        self.rendered_for = Some((crosshair.clone(), expansion));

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
        theme::pal().label,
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
        Stroke::new(1.5_f32, theme::pal().warning),
    );
    painter.galley(
        pos2(chip.left() + 22.0, chip.center().y - galley.size().y / 2.0),
        galley,
        theme::pal().label,
    );
}

// ------------------------------------------------------------------ fundos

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

/// Cenário desenhado de reserva (enquanto a imagem da cena carrega ou se
/// ela não puder ser decodificada): céu, chão, prédios e caixas.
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
