//! Histórico de desfazer/refazer, puro e genérico (sem egui).
//!
//! A interface chama [`History::observe`] uma vez por quadro com o valor
//! antes e depois dos widgets. Mudanças feitas durante um "gesto" (arraste
//! de slider, digitação) são agrupadas numa única entrada, gravada quando o
//! gesto termina — desfazer volta ao estado anterior ao gesto inteiro.

/// Limite de entradas guardadas (as mais antigas são descartadas).
const DEFAULT_CAPACITY: usize = 100;

#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    /// Valor no início do gesto em andamento, ainda não gravado.
    pending: Option<T>,
    capacity: usize,
}

impl<T: Clone + PartialEq> Default for History<T> {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_CAPACITY)
    }
}

impl<T: Clone + PartialEq> History<T> {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            capacity: capacity.max(1),
        }
    }

    /// Registra o quadro atual. `in_gesture` indica que o usuário ainda está
    /// interagindo (ex.: botão do mouse pressionado); enquanto for `true`, as
    /// mudanças se acumulam numa entrada pendente.
    pub fn observe(&mut self, before: &T, after: &T, in_gesture: bool) {
        if before != after && self.pending.is_none() {
            self.pending = Some(before.clone());
        }
        if !in_gesture {
            self.settle(after);
        }
    }

    /// Grava diretamente um estado anterior (mudança instantânea, fora de gesto).
    pub fn record(&mut self, before: T, current: &T) {
        self.settle(current);
        if before != *current {
            self.push_undo(before);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.pending.is_some()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Volta um passo. Devolve o valor a aplicar, se houver.
    pub fn undo(&mut self, current: &T) -> Option<T> {
        self.settle(current);
        let previous = self.undo.pop()?;
        self.redo.push(current.clone());
        Some(previous)
    }

    /// Refaz o último passo desfeito.
    pub fn redo(&mut self, current: &T) -> Option<T> {
        self.settle(current);
        let next = self.redo.pop()?;
        self.undo.push(current.clone());
        Some(next)
    }

    /// Fecha o gesto pendente, se houver.
    fn settle(&mut self, current: &T) {
        if let Some(start) = self.pending.take() {
            if start != *current {
                self.push_undo(start);
            }
        }
    }

    fn push_undo(&mut self, value: T) {
        if self.undo.last() == Some(&value) {
            return;
        }
        self.undo.push(value);
        if self.undo.len() > self.capacity {
            self.undo.remove(0);
        }
        // Uma nova edição invalida o caminho de "refazer".
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_change_is_undoable() {
        let mut h = History::default();
        h.observe(&1, &2, false);
        assert!(h.can_undo());
        assert_eq!(h.undo(&2), Some(1));
        assert!(!h.can_undo());
    }

    #[test]
    fn gesture_is_coalesced_into_one_entry() {
        let mut h = History::default();
        // Arraste: 10 → 11 → 12 → 13 com o mouse pressionado.
        h.observe(&10, &11, true);
        h.observe(&11, &12, true);
        h.observe(&12, &13, true);
        // Soltou o mouse sem nova mudança.
        h.observe(&13, &13, false);
        assert_eq!(h.undo(&13), Some(10));
        assert_eq!(h.undo(&10), None);
    }

    #[test]
    fn gesture_that_returns_to_start_records_nothing() {
        let mut h = History::default();
        h.observe(&5, &6, true);
        h.observe(&6, &5, true);
        h.observe(&5, &5, false);
        assert!(!h.can_undo());
    }

    #[test]
    fn undo_during_gesture_settles_it_first() {
        let mut h = History::default();
        h.observe(&1, &2, true);
        assert!(h.can_undo());
        assert_eq!(h.undo(&2), Some(1));
    }

    #[test]
    fn redo_restores_and_new_edit_clears_redo() {
        let mut h = History::default();
        h.observe(&1, &2, false);
        h.observe(&2, &3, false);
        assert_eq!(h.undo(&3), Some(2));
        assert!(h.can_redo());
        assert_eq!(h.redo(&2), Some(3));
        assert_eq!(h.undo(&3), Some(2));
        h.observe(&2, &7, false);
        assert!(!h.can_redo());
        assert_eq!(h.undo(&7), Some(2));
        assert_eq!(h.undo(&2), Some(1));
    }

    #[test]
    fn capacity_drops_oldest_entries() {
        let mut h = History::with_capacity(2);
        h.observe(&1, &2, false);
        h.observe(&2, &3, false);
        h.observe(&3, &4, false);
        assert_eq!(h.undo(&4), Some(3));
        assert_eq!(h.undo(&3), Some(2));
        assert_eq!(h.undo(&2), None);
    }

    #[test]
    fn record_ignores_noop() {
        let mut h = History::default();
        h.record(4, &4);
        assert!(!h.can_undo());
        h.record(3, &4);
        assert_eq!(h.undo(&4), Some(3));
    }
}
