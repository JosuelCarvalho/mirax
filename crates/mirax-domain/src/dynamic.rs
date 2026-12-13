//! Mira dinâmica: o espaçamento (gap) das miras em cruz, ou o raio das formas
//! redondas, cresce ao atirar ou se mover e volta suavemente, como nas miras
//! dinâmicas dos jogos. A intensidade, em pixels, vale igual para os dois.
//!
//! Tudo aqui é puro: o modelo recebe a atividade como um valor
//! ([`InputActivity`]) e o tempo como um [`Duration`] monotônico injetado
//! por quem chama, sem relógio nem dispositivo — por isso é testável.
//!
//! A atividade é só "atirando?" e "movendo?": nenhuma tecla ou posição é
//! guardada.

use std::time::Duration;

use crate::{
    crosshair::Crosshair,
    profile::{ActiveWindow, GameProfiles},
    style::{CrosshairStyle, Param},
};

/// Faixas válidas (a interface usa estes limites nos sliders).
pub mod limits {
    use std::ops::RangeInclusive;

    /// Expansão máxima (gap ou raio), em pixels.
    pub const INTENSITY: RangeInclusive<f32> = 0.0..=30.0;
    /// Tempo para a mira voltar ao repouso, em milissegundos.
    pub const RETURN_MS: RangeInclusive<u32> = 80..=1500;
}

/// Constante de tempo do ataque (subida rápida), em milissegundos.
const ATTACK_MS: f32 = 40.0;
/// O retorno é exponencial; `return_ms` é o tempo até restar ~2 % (e^-4).
const DECAY_TIME_CONSTANTS: f32 = 4.0;
/// Nível relativo do movimento (atirar vale 1,0).
const MOVING_LEVEL: f32 = 0.5;
/// Abaixo disto o nível é considerado repouso (a animação para).
const SETTLE_EPSILON: f32 = 0.01;

/// Configuração (persistida). Desligada por padrão.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicCrosshair {
    pub enabled: bool,
    /// Expansão máxima (do gap ou do raio, conforme o estilo), em pixels da
    /// tela.
    pub intensity: f32,
    /// Tempo para voltar ao repouso, em milissegundos.
    pub return_ms: u32,
    /// Só reage quando a janela em foco é um jogo (não o Mirax nem outro
    /// programa). Ligado por padrão; desligado = reage sempre.
    pub only_in_game: bool,
}

impl Default for DynamicCrosshair {
    fn default() -> Self {
        Self {
            enabled: false,
            intensity: 8.0,
            return_ms: 300,
            only_in_game: true,
        }
    }
}

impl DynamicCrosshair {
    /// Força os valores para dentro das faixas válidas.
    pub fn sanitized(self) -> Self {
        let intensity = if self.intensity.is_finite() {
            self.intensity
                .clamp(*limits::INTENSITY.start(), *limits::INTENSITY.end())
        } else {
            Self::default().intensity
        };
        Self {
            intensity,
            return_ms: self
                .return_ms
                .clamp(*limits::RETURN_MS.start(), *limits::RETURN_MS.end()),
            ..self
        }
    }

    /// A entrada deve alimentar a animação agora? `window_known` diz se o
    /// sistema sabe informar a janela em foco; sem isso (ou com a janela
    /// desconhecida) o portão fica aberto, como se `only_in_game` fosse falso.
    /// Com perfis por jogo ligados e com regras, só a janela que casa com
    /// alguma regra conta; sem regras, qualquer janela que não seja do Mirax.
    pub fn reacts_to(
        &self,
        window_known: bool,
        window: Option<&ActiveWindow>,
        profiles: &GameProfiles,
    ) -> bool {
        if !self.only_in_game || !window_known {
            return true;
        }
        let Some(window) = window else {
            return true;
        };
        if window.is_mirax() {
            return false;
        }
        if profiles.enabled && !profiles.rules.is_empty() {
            return profiles.rule_for(window).is_some();
        }
        true
    }

    /// O estilo reage à mira dinâmica? Reage quem tem espaço central (gap) ou
    /// raio; só Ponto e Imagem ficam parados.
    pub fn affects(style: CrosshairStyle) -> bool {
        style.uses(Param::Gap) || style.uses(Param::Radius)
    }

    /// Mira com o gap (ou o raio, nos estilos sem gap) aumentado em `extra_px`
    /// pixels da tela (já considera a escala). Estilos que não reagem voltam
    /// inalterados.
    pub fn apply(&self, c: &Crosshair, extra_px: f32) -> Crosshair {
        if extra_px <= 0.0 || !Self::affects(c.style) {
            return c.clone();
        }
        let scale = if c.scale.is_finite() && c.scale > 0.0 {
            c.scale
        } else {
            1.0
        };
        let mut out = c.clone();
        if c.style.uses(Param::Gap) {
            out.gap += extra_px / scale;
        } else {
            out.radius += extra_px / scale;
        }
        out
    }
}

/// O que o jogador está fazendo agora, segundo a entrada. Só booleanos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputActivity {
    /// Botão esquerdo do mouse pressionado.
    pub firing: bool,
    /// Alguma tecla de movimento (WASD) pressionada.
    pub moving: bool,
}

impl InputActivity {
    pub const IDLE: Self = Self {
        firing: false,
        moving: false,
    };

    /// Nível-alvo (0 a 1) para esta atividade.
    fn target(self) -> f32 {
        if self.firing {
            1.0
        } else if self.moving {
            MOVING_LEVEL
        } else {
            0.0
        }
    }
}

/// Animação: sobe rápido até o alvo e decai exponencialmente.
#[derive(Debug, Clone, Default)]
pub struct DynamicAnimator {
    level: f32,
    last: Option<Duration>,
}

impl DynamicAnimator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Avança até `now` (relógio monotônico injetado) e devolve a expansão
    /// extra do gap, em pixels.
    pub fn update(
        &mut self,
        now: Duration,
        activity: InputActivity,
        cfg: &DynamicCrosshair,
    ) -> f32 {
        let dt_ms = match self.last {
            Some(last) => now.saturating_sub(last).as_secs_f32() * 1000.0,
            None => 0.0,
        };
        self.last = Some(now);

        let target = activity.target();
        if target > self.level {
            let alpha = 1.0 - (-dt_ms / ATTACK_MS).exp();
            self.level += (target - self.level) * alpha;
        } else {
            let tau = cfg.return_ms.max(1) as f32 / DECAY_TIME_CONSTANTS;
            self.level = target + (self.level - target) * (-dt_ms / tau).exp();
            if target == 0.0 && self.level < SETTLE_EPSILON {
                self.level = 0.0;
            }
        }
        self.extra_px(cfg)
    }

    /// Expansão atual em pixels.
    pub fn extra_px(&self, cfg: &DynamicCrosshair) -> f32 {
        self.level * cfg.intensity.max(0.0)
    }

    /// Ainda há expansão a decair (a animação precisa de novos quadros).
    pub fn is_active(&self) -> bool {
        self.level > 0.0
    }

    /// Volta ao repouso imediatamente.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRE: InputActivity = InputActivity {
        firing: true,
        moving: false,
    };
    const MOVE: InputActivity = InputActivity {
        firing: false,
        moving: true,
    };

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn cfg() -> DynamicCrosshair {
        DynamicCrosshair {
            enabled: true,
            intensity: 10.0,
            return_ms: 400,
            ..DynamicCrosshair::default()
        }
    }

    #[test]
    fn disabled_by_default() {
        assert!(!DynamicCrosshair::default().enabled);
    }

    #[test]
    fn idle_stays_at_zero() {
        let mut a = DynamicAnimator::new();
        assert_eq!(a.update(ms(0), InputActivity::IDLE, &cfg()), 0.0);
        assert_eq!(a.update(ms(500), InputActivity::IDLE, &cfg()), 0.0);
        assert!(!a.is_active());
    }

    #[test]
    fn gate_rules() {
        let on = DynamicCrosshair::default();
        assert!(on.only_in_game);
        let none = GameProfiles::default();
        let editor = ActiveWindow::new("mirax", "");
        let game = ActiveWindow::new("cs2.exe", "");
        assert!(!on.reacts_to(true, Some(&editor), &none));
        assert!(!on.reacts_to(true, Some(&ActiveWindow::new("Mirax.exe", "")), &none));
        assert!(on.reacts_to(true, Some(&game), &none));
        // Detecção indisponível ou janela desconhecida: sempre reage.
        assert!(on.reacts_to(false, Some(&editor), &none));
        assert!(on.reacts_to(true, None, &none));
        // Opção desligada: sempre reage.
        let off = DynamicCrosshair {
            only_in_game: false,
            ..on
        };
        assert!(off.reacts_to(true, Some(&editor), &none));
        // Com regras habilitadas, só a janela que casa.
        let mut rules = GameProfiles {
            enabled: true,
            ..GameProfiles::default()
        };
        rules.add_rule("cs2", "X").unwrap();
        assert!(on.reacts_to(true, Some(&game), &rules));
        assert!(!on.reacts_to(true, Some(&ActiveWindow::new("firefox", "")), &rules));
        // Regras desligadas: não exige casar.
        rules.enabled = false;
        assert!(on.reacts_to(true, Some(&ActiveWindow::new("firefox", "")), &rules));
    }

    #[test]
    fn first_update_does_not_jump() {
        let mut a = DynamicAnimator::new();
        assert_eq!(a.update(ms(123_456), FIRE, &cfg()), 0.0);
    }

    #[test]
    fn attack_is_fast_and_reaches_intensity() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &cfg());
        let after_40 = a.update(ms(40), FIRE, &cfg());
        // Uma constante de tempo: ~63 % da intensidade.
        assert!((after_40 - 6.32).abs() < 0.05, "{after_40}");
        let after_300 = a.update(ms(300), FIRE, &cfg());
        assert!(after_300 > 9.9 && after_300 <= 10.0, "{after_300}");
    }

    #[test]
    fn decay_is_exponential_and_returns_within_configured_time() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &cfg());
        a.update(ms(500), FIRE, &cfg()); // ~máximo
        let peak = a.extra_px(&cfg());
        let half = a.update(ms(600), InputActivity::IDLE, &cfg());
        // tau = 100 ms: após 100 ms resta 1/e.
        assert!((half - peak * (-1.0f32).exp()).abs() < 0.05, "{half}");
        // Em return_ms (400 ms) resta ~2 %.
        let end = a.update(ms(1000), InputActivity::IDLE, &cfg());
        assert!(end < peak * 0.03, "{end}");
    }

    #[test]
    fn settles_to_exact_zero_and_stops_being_active() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &cfg());
        a.update(ms(300), FIRE, &cfg());
        assert!(a.is_active());
        a.update(ms(400), InputActivity::IDLE, &cfg());
        assert_eq!(a.update(ms(5000), InputActivity::IDLE, &cfg()), 0.0);
        assert!(!a.is_active());
    }

    #[test]
    fn rest_is_reached_and_animation_stops_within_a_bounded_time() {
        // Atirou e soltou; sem nenhuma entrada o relógio avança e o nível
        // chega a zero (com return_ms mínimo e com um longo).
        for return_ms in [80, 400, 1500] {
            let c = DynamicCrosshair { return_ms, ..cfg() };
            let mut a = DynamicAnimator::new();
            a.update(ms(0), FIRE, &c);
            a.update(ms(300), FIRE, &c);
            assert!(a.is_active());
            let mut t = 300;
            while a.is_active() {
                t += 16;
                a.update(ms(t), InputActivity::IDLE, &c);
                assert!(
                    t < 300 + 3 * u64::from(return_ms),
                    "não assentou: {return_ms}"
                );
            }
            assert_eq!(a.extra_px(&c), 0.0);
        }
    }

    #[test]
    fn moving_is_weaker_than_firing() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), MOVE, &cfg());
        let moving = a.update(ms(1000), MOVE, &cfg());
        assert!((moving - 5.0).abs() < 0.05, "{moving}");
        let firing = a.update(ms(2000), FIRE, &cfg());
        assert!(firing > moving);
    }

    #[test]
    fn stopping_fire_while_moving_decays_to_moving_level() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &cfg());
        a.update(ms(500), FIRE, &cfg());
        let later = a.update(ms(3000), MOVE, &cfg());
        assert!((later - 5.0).abs() < 0.05, "{later}");
    }

    #[test]
    fn longer_return_time_decays_slower() {
        let slow = DynamicCrosshair {
            return_ms: 1200,
            ..cfg()
        };
        let (mut a, mut b) = (DynamicAnimator::new(), DynamicAnimator::new());
        for (an, c) in [(&mut a, cfg()), (&mut b, slow)] {
            an.update(ms(0), FIRE, &c);
            an.update(ms(500), FIRE, &c);
        }
        let fast = a.update(ms(700), InputActivity::IDLE, &cfg());
        let slow_v = b.update(ms(700), InputActivity::IDLE, &slow);
        assert!(slow_v > fast);
    }

    #[test]
    fn clock_going_backwards_is_ignored() {
        let mut a = DynamicAnimator::new();
        a.update(ms(1000), FIRE, &cfg());
        assert_eq!(a.update(ms(500), FIRE, &cfg()), 0.0);
    }

    #[test]
    fn zero_intensity_never_expands() {
        let off = DynamicCrosshair {
            intensity: 0.0,
            ..cfg()
        };
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &off);
        assert_eq!(a.update(ms(500), FIRE, &off), 0.0);
    }

    #[test]
    fn reset_returns_to_rest() {
        let mut a = DynamicAnimator::new();
        a.update(ms(0), FIRE, &cfg());
        a.update(ms(300), FIRE, &cfg());
        a.reset();
        assert!(!a.is_active());
        assert_eq!(a.extra_px(&cfg()), 0.0);
    }

    #[test]
    fn sanitized_clamps_and_rejects_nan() {
        let c = DynamicCrosshair {
            enabled: true,
            intensity: 999.0,
            return_ms: 1,
            ..DynamicCrosshair::default()
        }
        .sanitized();
        assert_eq!(c.intensity, 30.0);
        assert_eq!(c.return_ms, 80);
        let n = DynamicCrosshair {
            intensity: f32::NAN,
            ..DynamicCrosshair::default()
        }
        .sanitized();
        assert_eq!(n.intensity, DynamicCrosshair::default().intensity);
    }

    #[test]
    fn apply_adds_gap_in_screen_pixels_regardless_of_scale() {
        let c = Crosshair {
            scale: 2.0,
            ..Crosshair::default()
        };
        let out = cfg().apply(&c, 8.0);
        assert_eq!(out.gap, c.gap + 4.0); // 4 * escala 2 = 8 px
    }

    #[test]
    fn apply_grows_the_radius_of_round_styles_and_skips_dot_and_image() {
        use crate::style::CrosshairStyle as S;
        let round = Crosshair {
            style: S::Circle,
            scale: 2.0,
            ..Crosshair::default()
        };
        let out = cfg().apply(&round, 8.0);
        assert_eq!(out.radius, round.radius + 4.0);
        assert_eq!(out.gap, round.gap);
        for style in [S::Circle, S::Segmented, S::Scatter, S::Triangle, S::Square] {
            assert!(DynamicCrosshair::affects(style), "{style:?}");
        }
        for style in [S::Cross, S::T, S::X, S::Chevron, S::Diamond, S::Brackets] {
            assert!(DynamicCrosshair::affects(style), "{style:?}");
        }
        for style in [S::Dot, S::Image] {
            assert!(!DynamicCrosshair::affects(style), "{style:?}");
            let c = Crosshair {
                style,
                ..Crosshair::default()
            };
            assert_eq!(cfg().apply(&c, 8.0), c);
        }
    }

    #[test]
    fn apply_is_noop_without_extra_or_for_styles_without_gap() {
        let c = Crosshair::default();
        assert_eq!(cfg().apply(&c, 0.0), c);
        let d = Crosshair {
            style: crate::style::CrosshairStyle::Dot,
            ..Crosshair::default()
        };
        assert_eq!(cfg().apply(&d, 5.0), d);
    }
}
