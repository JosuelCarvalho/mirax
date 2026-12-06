use std::time::{SystemTime, UNIX_EPOCH};

use mirax_application::Clock;

/// Relógio do sistema.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
}
