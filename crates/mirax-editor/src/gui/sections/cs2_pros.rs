//! Seção "CS2 Pros": miras de jogadores profissionais, agrupadas por time,
//! com busca, filtro por time, aplicação com um clique e cópia do código
//! de compartilhamento do CS2.

use std::collections::HashSet;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, CursorIcon, FontId, Id, Layout, Rect, Rounding, Sense, Stroke,
    Ui,
};
use mirax_domain::{cs2_pros, cs2_pros::FREE_AGENT, Crosshair, Cs2ProCrosshair, Offset};

use crate::gui::{
    icons::{self, Icon},
    theme,
    thumbnails::Thumbnails,
    toast::Toasts,
    widgets,
};

/// Largura mínima de um card (define quantas colunas cabem: 3 na largura
/// padrão do painel, 2 ou 1 se estreito).
const CARD_MIN_WIDTH: f32 = 112.0;
const CARD_GAP: f32 = 8.0;
const CARD_PAD: f32 = 6.0;
const TILE_HEIGHT: f32 = 64.0;
const NICK_HEIGHT: f32 = 26.0;
const CARD_HEIGHT: f32 = CARD_PAD + TILE_HEIGHT + NICK_HEIGHT;
const TEAM_HEADER_HEIGHT: f32 = 28.0;
const TEAM_SPACING: f32 = 14.0;
/// Largura do seletor de time.
const TEAM_PICKER_WIDTH: f32 = 168.0;
/// Ampliação da miniatura em relação ao tamanho em 1080p.
const THUMB_ZOOM: f32 = 3.0;

/// Times em destaque, mostrados primeiro (o resto vem em ordem alfabética).
const FEATURED_TEAMS: [&str; 12] = [
    "Team Vitality",
    "Team Spirit",
    "MOUZ",
    "Falcons Esports",
    "Natus Vincere",
    "FURIA",
    "G2 Esports",
    "FaZe Clan",
    "The MongolZ",
    "Aurora",
    "Team Liquid",
    "MIBR",
];

/// Um pro já convertido (feito uma vez, não a cada quadro).
struct Entry {
    pro: &'static Cs2ProCrosshair,
    crosshair: Crosshair,
    sample: Crosshair,
    key: String,
    /// Nick e time em minúsculas, para a busca.
    haystack: String,
}

struct Team {
    name: &'static str,
    /// Índices em `entries`, com os nicks em ordem alfabética.
    members: Vec<usize>,
}

enum Action {
    Apply(usize),
    Copy(usize),
}

pub struct Cs2ProsSection {
    entries: Vec<Entry>,
    /// Ordem de exibição: destaques, demais em ordem alfabética, sem time.
    teams: Vec<Team>,
    /// Índices em `teams` em ordem alfabética (sem time no fim), para o
    /// seletor.
    picker_order: Vec<usize>,
    query: String,
    team_filter: Option<&'static str>,
    collapsed: HashSet<&'static str>,
}

impl Default for Cs2ProsSection {
    fn default() -> Self {
        let entries: Vec<Entry> = cs2_pros()
            .iter()
            .map(|pro| {
                let crosshair = pro.to_crosshair();
                Entry {
                    sample: thumb_sample(&crosshair),
                    crosshair,
                    key: format!("pro:{}", pro.nick),
                    haystack: format!("{} {}", pro.nick, team_label(pro.team)).to_lowercase(),
                    pro,
                }
            })
            .collect();

        let mut teams: Vec<Team> = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            match teams.iter_mut().find(|t| t.name == e.pro.team) {
                Some(team) => team.members.push(i),
                None => teams.push(Team {
                    name: e.pro.team,
                    members: vec![i],
                }),
            }
        }
        for team in &mut teams {
            team.members
                .sort_by_key(|&i| entries[i].pro.nick.to_lowercase());
        }
        teams.sort_by_key(|t| {
            let featured = FEATURED_TEAMS.iter().position(|f| *f == t.name);
            (
                t.name == FREE_AGENT,
                featured.unwrap_or(FEATURED_TEAMS.len()),
                t.name.to_lowercase(),
            )
        });
        let mut picker_order: Vec<usize> = (0..teams.len()).collect();
        picker_order.sort_by_key(|&i| (teams[i].name == FREE_AGENT, teams[i].name.to_lowercase()));

        Self {
            entries,
            teams,
            picker_order,
            query: String::new(),
            team_filter: None,
            collapsed: HashSet::new(),
        }
    }
}

impl Cs2ProsSection {
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        crosshair: &mut Crosshair,
        thumbs: &mut Thumbnails,
        toasts: &mut Toasts,
    ) {
        widgets::page_header(
            ui,
            "CS2 Pros",
            "Miras de pros tiradas de partidas. Clique para aplicar.",
        );

        self.controls(ui);

        let query = self.query.trim().to_lowercase();
        let visible: Vec<(usize, Vec<usize>)> = self
            .teams
            .iter()
            .enumerate()
            .filter(|(_, t)| self.team_filter.map_or(true, |f| f == t.name))
            .map(|(ti, t)| {
                let members: Vec<usize> = t
                    .members
                    .iter()
                    .copied()
                    .filter(|&i| query.is_empty() || self.entries[i].haystack.contains(&query))
                    .collect();
                (ti, members)
            })
            .filter(|(_, m)| !m.is_empty())
            .collect();
        let shown: usize = visible.iter().map(|(_, m)| m.len()).sum();
        let filtering = !query.is_empty() || self.team_filter.is_some();

        self.summary(ui, shown, filtering);

        if shown == 0 {
            self.empty_state(ui);
            return;
        }

        let mut action = None;
        for (n, (ti, members)) in visible.into_iter().enumerate() {
            let name = self.teams[ti].name;
            if n > 0 {
                ui.add_space(TEAM_SPACING);
            }
            // Buscando ou filtrando, os resultados ficam sempre à vista.
            let open = filtering || !self.collapsed.contains(name);
            if team_header(ui, team_label(name), members.len(), open) && !filtering {
                if open {
                    self.collapsed.insert(name);
                } else {
                    self.collapsed.remove(name);
                }
            }
            if open {
                if let Some(a) = self.grid(ui, &members, crosshair, thumbs) {
                    action = Some(a);
                }
            }
        }

        match action {
            Some(Action::Apply(i)) => {
                let e = &self.entries[i];
                *crosshair = e.crosshair.clone();
                toasts.ok(format!("Mira do {} aplicada.", e.pro.nick));
            }
            Some(Action::Copy(i)) => {
                let pro = self.entries[i].pro;
                ui.ctx().copy_text(pro.share_code.to_owned());
                toasts.ok(format!(
                    "Código do {} copiado — cole em Configurações → Mira no CS2.",
                    pro.nick
                ));
            }
            None => {}
        }
    }

    /// Barra de controle: busca + seletor de time, na largura disponível
    /// (sem nunca pedir mais espaço ao painel).
    fn controls(&mut self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), theme::MIN_TARGET);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = theme::GRID;
            let selected = self.team_filter.map_or("Todos os times", team_label);
            widgets::select(ui, "cs2-pros-time", TEAM_PICKER_WIDTH, selected, |ui| {
                let all = format!("Todos os times ({})", self.entries.len());
                if widgets::menu_item(ui, self.team_filter.is_none(), &all).clicked() {
                    self.team_filter = None;
                    widgets::close_menu(ui);
                }
                widgets::menu_separator(ui);
                for &ti in &self.picker_order {
                    let team = &self.teams[ti];
                    let text = format!("{} ({})", team_label(team.name), team.members.len());
                    let on = self.team_filter == Some(team.name);
                    if widgets::menu_item(ui, on, &text).clicked() {
                        self.team_filter = Some(team.name);
                        widgets::close_menu(ui);
                    }
                }
            });
            let width = ui.available_width();
            widgets::text_field(
                ui,
                &mut self.query,
                widgets::Field {
                    hint: "Buscar jogador ou time",
                    width: Some(width),
                    ..Default::default()
                },
            );
        });
    }

    /// Contador de resultados e a nota sobre a resolução de referência.
    fn summary(&self, ui: &mut Ui, shown: usize, filtering: bool) {
        ui.add_space(6.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
        let count = if filtering {
            format!("{shown} de {} jogadores", self.entries.len())
        } else {
            format!(
                "{} jogadores · {} times",
                self.entries.len(),
                self.teams.len()
            )
        };
        let font = FontId::proportional(theme::SIZE_SMALL);
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            count,
            font.clone(),
            theme::pal().label_2,
        );
        let hint = ui.painter().text(
            rect.right_center(),
            Align2::RIGHT_CENTER,
            "Para tela Full HD",
            font,
            theme::pal().label_3,
        );
        ui.interact(hint, ui.id().with("cs2-pros-1080p"), Sense::hover())
            .on_hover_cursor(CursorIcon::Help)
            .on_hover_text(
                "As miras aparecem com o tamanho que têm no jogo numa tela Full HD \
                 (1920×1080). Se a sua tela for diferente, ajuste em “Posição e \
                 tamanho” → Ampliação.",
            );
        ui.add_space(theme::GRID);
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        widgets::group(ui, "", None, |card| {
            card.full(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(theme::GRID);
                    ui.label(
                        egui::RichText::new("Nenhum jogador encontrado")
                            .font(FontId::new(theme::SIZE_BODY, theme::semibold()))
                            .color(theme::pal().label),
                    );
                    widgets::helper(ui, "Tente outro nickname ou time.");
                    if ui.add(widgets::button("Limpar filtros")).clicked() {
                        self.query.clear();
                        self.team_filter = None;
                    }
                    ui.add_space(theme::GRID);
                });
            });
        });
    }

    /// Grade responsiva de cards; só desenha as linhas visíveis.
    fn grid(
        &self,
        ui: &mut Ui,
        members: &[usize],
        crosshair: &Crosshair,
        thumbs: &mut Thumbnails,
    ) -> Option<Action> {
        let width = ui.available_width();
        let columns = (((width + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP)).floor() as usize).max(1);
        let card_width = (width - CARD_GAP * (columns - 1) as f32) / columns as f32;

        let mut action = None;
        for (r, row) in members.chunks(columns).enumerate() {
            if r > 0 {
                ui.add_space(CARD_GAP);
            }
            let (row_rect, _) = ui.allocate_exact_size(vec2(width, CARD_HEIGHT), Sense::hover());
            if !ui.is_rect_visible(row_rect) {
                continue;
            }
            for (c, &i) in row.iter().enumerate() {
                let rect = Rect::from_min_size(
                    pos2(
                        row_rect.left() + c as f32 * (card_width + CARD_GAP),
                        row_rect.top(),
                    ),
                    vec2(card_width, CARD_HEIGHT),
                );
                let e = &self.entries[i];
                if let Some(a) = card(ui, rect, i, e, e.crosshair == *crosshair, thumbs) {
                    action = Some(a);
                }
            }
        }
        action
    }
}

/// Cabeçalho recolhível de um time: seta, nome, contagem e um fio
/// separador até a borda. Devolve `true` se foi clicado.
fn team_header(ui: &mut Ui, name: &str, count: usize, open: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), TEAM_HEADER_HEIGHT),
        Sense::click(),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    widgets::describe(&response, egui::WidgetType::Button, name);
    let painter = ui.painter();

    let arrow = if hovered {
        theme::pal().label
    } else {
        theme::pal().label_3
    };
    icons::paint(
        painter,
        if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        pos2(rect.left() + 8.0, rect.center().y),
        16.0,
        arrow,
    );

    let name_galley = painter.layout_no_wrap(
        name.to_owned(),
        FontId::new(theme::SIZE_BODY, theme::semibold()),
        theme::pal().label,
    );
    let name_pos = pos2(
        rect.left() + 22.0,
        rect.center().y - name_galley.size().y / 2.0,
    );
    let mut x = name_pos.x + name_galley.size().x + 8.0;
    painter.galley(
        name_pos,
        name_galley,
        if hovered {
            theme::pal().accent_text
        } else {
            theme::pal().label
        },
    );
    let count_galley = painter.layout_no_wrap(
        count.to_string(),
        FontId::proportional(theme::SIZE_SMALL),
        theme::pal().label_3,
    );
    painter.galley(
        pos2(x, rect.center().y - count_galley.size().y / 2.0),
        count_galley.clone(),
        theme::pal().label_3,
    );
    x += count_galley.size().x + 10.0;
    if x < rect.right() {
        painter.hline(
            x..=rect.right(),
            rect.center().y.round() + 0.5,
            Stroke::new(1.0_f32, theme::pal().separator),
        );
    }
    ui.add_space(6.0);
    response.clicked()
}

/// Card de um jogador: miniatura, nickname e (no hover) botão de copiar.
fn card(
    ui: &mut Ui,
    rect: Rect,
    index: usize,
    e: &Entry,
    in_use: bool,
    thumbs: &mut Thumbnails,
) -> Option<Action> {
    let id = Id::new(("cs2-pro", index));
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    widgets::describe(&response, egui::WidgetType::Button, e.pro.nick);
    widgets::focus_ring(ui, &response, rect, theme::RADIUS_CARD);
    // Inclui o hover do botão de copiar (que fica por cima do card).
    let hovered = ui.rect_contains_pointer(rect);

    let fill = if in_use {
        theme::mix(theme::pal().card, theme::pal().accent, 0.10)
    } else if hovered {
        theme::mix(theme::pal().card, theme::pal().fill_2, 0.6)
    } else {
        theme::pal().card
    };
    let stroke = if in_use {
        Stroke::new(1.5_f32, theme::pal().accent)
    } else if hovered {
        Stroke::new(1.0_f32, theme::pal().fill_3)
    } else {
        Stroke::new(1.0_f32, theme::pal().card_stroke)
    };
    ui.painter()
        .rect(rect, Rounding::same(theme::RADIUS_CARD), fill, stroke);

    // Miniatura sobre fundo escuro.
    let tile = Rect::from_min_size(
        rect.min + vec2(CARD_PAD, CARD_PAD),
        vec2(rect.width() - 2.0 * CARD_PAD, TILE_HEIGHT),
    );
    ui.painter()
        .rect_filled(tile, Rounding::same(theme::RADIUS_CONTROL), theme::THUMB_BG);
    thumbs.paint(ui, &e.key, &e.sample, tile.shrink(6.0));
    if in_use {
        ui.painter().text(
            tile.left_top() + vec2(7.0, 5.0),
            Align2::LEFT_TOP,
            "Em uso",
            theme::semibold_font(theme::Type::Footnote.size()),
            theme::pal().accent_text,
        );
    }

    // Nickname centralizado abaixo da miniatura.
    ui.painter().text(
        pos2(rect.center().x, tile.bottom() + NICK_HEIGHT / 2.0),
        Align2::CENTER_CENTER,
        e.pro.nick,
        FontId::new(theme::SIZE_BODY, theme::semibold()),
        if in_use || hovered {
            theme::pal().accent_text
        } else {
            theme::pal().label
        },
    );

    // Botão de copiar no canto da miniatura, só no hover.
    let mut action = None;
    if hovered {
        let button_rect = Rect::from_min_size(
            pos2(tile.right() - COPY_SIZE - 4.0, tile.top() + 4.0),
            vec2(COPY_SIZE, COPY_SIZE),
        );
        if copy_button(ui, button_rect, id.with("copiar"), e.pro.share_code) {
            action = Some(Action::Copy(index));
        }
    }

    if action.is_none() && response.on_hover_text("Clique para aplicar").clicked() {
        action = Some(Action::Apply(index));
    }
    action
}

const COPY_SIZE: f32 = 32.0;

/// Botão quadrado com o ícone de copiar (duas folhas), desenhado à mão.
fn copy_button(ui: &mut Ui, rect: Rect, id: Id, code: &str) -> bool {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    widgets::describe(&response, egui::WidgetType::Button, "Copiar código CS2");
    widgets::focus_ring(ui, &response, rect, theme::RADIUS_CONTROL);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(theme::RADIUS_CONTROL),
        copy_fill(hovered),
    );
    let color = if hovered {
        theme::pal().accent_text
    } else {
        theme::pal().label_2
    };
    let stroke = Stroke::new(1.4_f32, color);
    let c = rect.center();
    let back = Rect::from_min_size(c + vec2(-6.0, -6.0), vec2(8.0, 9.0));
    let front = back.translate(vec2(3.5, 3.5));
    painter.rect_stroke(back, Rounding::same(1.5), stroke);
    painter.rect_filled(front, Rounding::same(1.5), copy_fill(hovered));
    painter.rect_stroke(front, Rounding::same(1.5), stroke);
    response
        .on_hover_text(format!("Copiar código CS2\n{code}"))
        .clicked()
}

/// Fundo do botão de copiar (a folha da frente "tampa" a de trás).
fn copy_fill(hovered: bool) -> egui::Color32 {
    if hovered {
        theme::pal().fill_2
    } else {
        theme::pal().fill_1
    }
}

/// Nome exibido do time.
fn team_label(team: &str) -> &str {
    if team == FREE_AGENT {
        "Sem time"
    } else {
        team
    }
}

/// Miniatura: mesma mira, centralizada e ampliada, sem suavização (fiel
/// aos pixels do jogo).
fn thumb_sample(c: &Crosshair) -> Crosshair {
    Crosshair {
        scale: (c.scale * THUMB_ZOOM).min(*mirax_domain::limits::SCALE.end()),
        offset: Offset::default(),
        ..c.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teams_are_featured_then_alphabetical_with_free_agents_last() {
        let section = Cs2ProsSection::default();
        let names: Vec<&str> = section.teams.iter().map(|t| t.name).collect();
        assert_eq!(&names[..FEATURED_TEAMS.len()], FEATURED_TEAMS);
        let rest = &names[FEATURED_TEAMS.len()..names.len() - 1];
        let mut sorted = rest.to_vec();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert_eq!(rest, sorted);
        assert_eq!(names.last(), Some(&FREE_AGENT));
        assert_eq!(
            section.teams.iter().map(|t| t.members.len()).sum::<usize>(),
            cs2_pros().len()
        );
    }

    #[test]
    fn players_are_alphabetical_within_team() {
        let section = Cs2ProsSection::default();
        for team in &section.teams {
            let nicks: Vec<String> = team
                .members
                .iter()
                .map(|&i| section.entries[i].pro.nick.to_lowercase())
                .collect();
            let mut sorted = nicks.clone();
            sorted.sort();
            assert_eq!(nicks, sorted, "{}", team.name);
        }
    }

    #[test]
    fn picker_is_alphabetical_with_free_agents_last() {
        let section = Cs2ProsSection::default();
        let names: Vec<&str> = section
            .picker_order
            .iter()
            .map(|&i| section.teams[i].name)
            .collect();
        assert_eq!(names.last(), Some(&FREE_AGENT));
        let rest = &names[..names.len() - 1];
        let mut sorted = rest.to_vec();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert_eq!(rest, sorted);
    }
}
