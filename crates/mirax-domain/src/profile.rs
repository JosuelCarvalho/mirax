//! Perfis por jogo: regras "janela em foco → preset".
//!
//! Tudo aqui é puro: não sabe como a janela em foco é descoberta (isso é a
//! porta `ActiveWindowSource`, na aplicação) nem como as regras são gravadas.

/// Janela em foco, no que importa para casar regras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    /// Identificador estável do programa: nome do executável no Windows
    /// (`cs2.exe`) ou `app_id` da janela no Wayland (`steam_app_730`).
    pub id: String,
    /// Título da janela (informativo; as regras não o usam).
    pub title: String,
}

impl ActiveWindow {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
        }
    }

    /// É uma janela do próprio Mirax (editor ou overlay)?
    pub fn is_mirax(&self) -> bool {
        matches!(normalize(&self.id).as_str(), "mirax" | "mirax-overlay")
    }
}

/// Uma regra: se o programa em foco casa com `pattern`, usa o preset `preset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRule {
    /// Nome do processo ou `app_id`. Sem diferenciar maiúsculas, ignorando
    /// um `.exe` no final; `*` casa qualquer trecho (ex.: `steam_app_*`).
    pub pattern: String,
    /// Nome do preset (embutido ou do usuário) a aplicar.
    pub preset: String,
}

impl ProfileRule {
    pub fn new(pattern: impl Into<String>, preset: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            preset: preset.into(),
        }
    }

    pub fn matches(&self, window: &ActiveWindow) -> bool {
        let pattern = normalize(&self.pattern);
        !pattern.is_empty() && glob_match(&pattern, &normalize(&window.id))
    }
}

/// Configuração do recurso: liga/desliga e a lista de regras.
/// A primeira regra que casa vence; sem regra, vale a mira padrão do estado.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameProfiles {
    pub enabled: bool,
    pub rules: Vec<ProfileRule>,
}

impl GameProfiles {
    pub const MAX_RULES: usize = 64;

    /// Primeira regra que casa com a janela.
    pub fn rule_for(&self, window: &ActiveWindow) -> Option<&ProfileRule> {
        self.rules.iter().find(|r| r.matches(window))
    }

    /// Acrescenta uma regra. Um padrão que já existe tem o preset trocado
    /// (em vez de duplicar). Erro: texto para mostrar ao usuário.
    pub fn add_rule(&mut self, pattern: &str, preset: &str) -> Result<(), String> {
        let (pattern, preset) = (pattern.trim(), preset.trim());
        if pattern.is_empty() {
            return Err("Informe o nome do programa (processo ou app_id).".into());
        }
        if preset.is_empty() {
            return Err("Escolha o preset da regra.".into());
        }
        let key = normalize(pattern);
        if let Some(existing) = self.rules.iter_mut().find(|r| normalize(&r.pattern) == key) {
            existing.preset = preset.to_owned();
            return Ok(());
        }
        if self.rules.len() >= Self::MAX_RULES {
            return Err(format!("Limite de {} regras atingido.", Self::MAX_RULES));
        }
        self.rules.push(ProfileRule::new(pattern, preset));
        Ok(())
    }

    /// Remove a regra da posição `index` (ignora índice inexistente).
    pub fn remove_rule(&mut self, index: usize) {
        if index < self.rules.len() {
            self.rules.remove(index);
        }
    }

    /// Descarta regras vazias e acima do limite.
    pub fn sanitized(mut self) -> Self {
        self.rules
            .retain(|r| !r.pattern.trim().is_empty() && !r.preset.trim().is_empty());
        self.rules.truncate(Self::MAX_RULES);
        self
    }
}

/// Minúsculas, sem espaços nas pontas e sem `.exe` final.
fn normalize(s: &str) -> String {
    let lower = s.trim().to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

/// Casamento com `*` (zero ou mais caracteres); o resto é literal.
fn glob_match(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: &str) -> ActiveWindow {
        ActiveWindow::new(id, "")
    }

    #[test]
    fn exact_match_ignores_case_and_exe_suffix() {
        let rule = ProfileRule::new("CS2", "x");
        assert!(rule.matches(&win("cs2.exe")));
        assert!(rule.matches(&win("CS2")));
        assert!(ProfileRule::new("cs2.exe", "x").matches(&win("cs2")));
        assert!(!rule.matches(&win("cs2launcher.exe")));
    }

    #[test]
    fn wildcard_matches_prefix_infix_and_suffix() {
        assert!(ProfileRule::new("steam_app_*", "x").matches(&win("steam_app_730")));
        assert!(ProfileRule::new("*valorant*", "x").matches(&win("VALORANT-Win64-Shipping.exe")));
        assert!(ProfileRule::new("*", "x").matches(&win("qualquer")));
        assert!(!ProfileRule::new("steam_app_*", "x").matches(&win("steam")));
        assert!(ProfileRule::new("a*b*c", "x").matches(&win("aXXbYYc")));
        assert!(!ProfileRule::new("a*b*c", "x").matches(&win("aXXcYYb")));
    }

    #[test]
    fn empty_pattern_never_matches() {
        assert!(!ProfileRule::new("  ", "x").matches(&win("")));
        assert!(!ProfileRule::new("", "x").matches(&win("cs2")));
    }

    #[test]
    fn first_matching_rule_wins() {
        let p = GameProfiles {
            enabled: true,
            rules: vec![ProfileRule::new("cs2", "A"), ProfileRule::new("*", "B")],
        };
        assert_eq!(p.rule_for(&win("cs2")).unwrap().preset, "A");
        assert_eq!(p.rule_for(&win("outro")).unwrap().preset, "B");
        assert!(GameProfiles::default().rule_for(&win("cs2")).is_none());
    }

    #[test]
    fn add_rule_validates_and_replaces_same_pattern() {
        let mut p = GameProfiles::default();
        assert!(p.add_rule(" ", "A").is_err());
        assert!(p.add_rule("cs2", " ").is_err());
        p.add_rule(" cs2.exe ", "A").unwrap();
        p.add_rule("CS2", "B").unwrap();
        assert_eq!(p.rules, vec![ProfileRule::new("cs2.exe", "B")]);
    }

    #[test]
    fn add_rule_respects_limit() {
        let mut p = GameProfiles::default();
        for i in 0..GameProfiles::MAX_RULES {
            p.add_rule(&format!("jogo{i}"), "A").unwrap();
        }
        assert!(p.add_rule("extra", "A").is_err());
    }

    #[test]
    fn remove_rule_ignores_bad_index() {
        let mut p = GameProfiles::default();
        p.add_rule("a", "A").unwrap();
        p.remove_rule(5);
        assert_eq!(p.rules.len(), 1);
        p.remove_rule(0);
        assert!(p.rules.is_empty());
    }

    #[test]
    fn sanitized_drops_blank_rules() {
        let p = GameProfiles {
            enabled: true,
            rules: vec![ProfileRule::new("", "A"), ProfileRule::new("cs2", "A")],
        }
        .sanitized();
        assert_eq!(p.rules.len(), 1);
    }
}
