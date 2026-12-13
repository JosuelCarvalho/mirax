use mirax_application::{InputActivitySource, InputAvailability};
use mirax_domain::InputActivity;

/// Fonte que nunca detecta nada (sem permissão ou sem suporte).
pub struct UnavailableActivitySource {
    reason: InputAvailability,
}

impl UnavailableActivitySource {
    pub fn new(reason: InputAvailability) -> Self {
        Self { reason }
    }
}

impl InputActivitySource for UnavailableActivitySource {
    fn availability(&self) -> InputAvailability {
        self.reason
    }

    fn poll(&mut self) -> InputActivity {
        InputActivity::IDLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_idle_and_reports_reason() {
        let mut s = UnavailableActivitySource::new(InputAvailability::Unsupported);
        assert_eq!(s.poll(), InputActivity::IDLE);
        assert_eq!(s.availability(), InputAvailability::Unsupported);
    }
}
