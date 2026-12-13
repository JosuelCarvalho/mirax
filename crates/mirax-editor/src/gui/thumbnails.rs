//! Miniaturas de miras (estilos e presets), rasterizadas pelo mesmo
//! renderizador do overlay e guardadas como texturas. Cada entrada só é
//! refeita quando a mira que a gerou muda.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui::{
    self, pos2, vec2, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Ui,
};
use mirax_application::CrosshairRenderer;
use mirax_domain::{Arms, Crosshair, CrosshairStyle, Offset, Pulse};

pub struct Thumbnails {
    renderer: Arc<dyn CrosshairRenderer>,
    entries: HashMap<String, Entry>,
}

struct Entry {
    source: Crosshair,
    texture: Option<TextureHandle>,
}

/// Escala usada nas miniaturas: mais pixels = traço nítido em telas HiDPI.
const THUMB_SCALE: f32 = 2.0;

impl Thumbnails {
    pub fn new(renderer: Arc<dyn CrosshairRenderer>) -> Self {
        Self {
            renderer,
            entries: HashMap::new(),
        }
    }

    /// Mira de exemplo do estilo, com as cores atuais do usuário.
    pub fn style_sample(style: CrosshairStyle, current: &Crosshair) -> Crosshair {
        Crosshair {
            style,
            color: current.color,
            opacity: current.opacity.max(0.6),
            thickness: 2.0,
            length: 7.0,
            gap: 3.0,
            dot_size: if style == CrosshairStyle::Scatter {
                3.0
            } else {
                5.0
            },
            radius: 9.0,
            count: if style == CrosshairStyle::Scatter {
                6
            } else {
                4
            },
            segment_gap: 24.0,
            pulse: Pulse::default(),
            center_dot: false,
            outline: current.outline,
            rotation: 0.0,
            scale: THUMB_SCALE,
            offset: Offset::default(),
            arms: Arms::ALL,
            antialias: true,
            image_path: None,
        }
    }

    /// Versão de um preset para miniatura: centralizada e ampliada (o que
    /// importa ali é a forma e a cor).
    pub fn preset_sample(c: &Crosshair) -> Crosshair {
        Crosshair {
            scale: THUMB_SCALE,
            offset: Offset::default(),
            antialias: true,
            ..c.clone()
        }
    }

    /// Desenha a miniatura de `sample` centralizada em `rect`.
    pub fn paint(&mut self, ui: &Ui, key: &str, sample: &Crosshair, rect: Rect) {
        let Some(texture) = self.texture(ui.ctx(), key, sample) else {
            return;
        };
        let [w, h] = texture.size();
        let ppp = ui.ctx().pixels_per_point();
        let natural = vec2(w as f32, h as f32) / ppp;
        let fit = (rect.width() / natural.x)
            .min(rect.height() / natural.y)
            .min(1.0);
        let image_rect = Rect::from_center_size(rect.center(), natural * fit);
        ui.painter().image(
            texture.id(),
            image_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    fn texture(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        sample: &Crosshair,
    ) -> Option<TextureHandle> {
        if let Some(entry) = self.entries.get(key) {
            if entry.source == *sample {
                return entry.texture.clone();
            }
        }
        let rendered = self.renderer.render(sample);
        let texture = (rendered.width > 0 && rendered.height > 0).then(|| {
            let image = ColorImage::from_rgba_premultiplied(
                [rendered.width as usize, rendered.height as usize],
                &rendered.rgba,
            );
            ctx.load_texture(format!("miniatura:{key}"), image, TextureOptions::LINEAR)
        });
        self.entries.insert(
            key.to_owned(),
            Entry {
                source: sample.clone(),
                texture: texture.clone(),
            },
        );
        texture
    }

    /// Descarta miniaturas que não foram pedidas (ex.: preset apagado).
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.entries.retain(|k, _| keep(k));
    }
}
