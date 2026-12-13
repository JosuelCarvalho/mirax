use std::sync::Arc;

use mirax_domain::{ReleaseInfo, Version};

use crate::{
    error::AppResult,
    ports::{Clock, ReleaseSource, UpdatePrefsRepository},
};

/// Intervalo mínimo entre consultas automáticas.
pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

/// Caso de uso: descobrir se há uma versão mais nova que a atual.
///
/// Sem `force`, só consulta a fonte se a verificação automática estiver
/// ligada e a última consulta tiver mais de 24 h; dentro do intervalo
/// responde com a release lembrada da última consulta.
pub struct CheckForUpdates {
    source: Arc<dyn ReleaseSource>,
    prefs: Arc<dyn UpdatePrefsRepository>,
    clock: Arc<dyn Clock>,
    current: Version,
}

impl CheckForUpdates {
    pub fn new(
        source: Arc<dyn ReleaseSource>,
        prefs: Arc<dyn UpdatePrefsRepository>,
        clock: Arc<dyn Clock>,
        current: Version,
    ) -> Self {
        Self {
            source,
            prefs,
            clock,
            current,
        }
    }

    pub fn current_version(&self) -> Version {
        self.current
    }

    /// Release mais nova que a atual, se houver.
    pub fn execute(&self, force: bool) -> AppResult<Option<ReleaseInfo>> {
        let mut prefs = self.prefs.load()?;
        let now = self.clock.now();
        if !force {
            if !prefs.auto_check {
                return Ok(None);
            }
            let recent = prefs
                .last_check
                .is_some_and(|last| now.saturating_sub(last) < CHECK_INTERVAL_SECS);
            if recent {
                return Ok(self.newer(prefs.latest));
            }
        }
        let latest = self.source.latest()?;
        prefs.last_check = Some(now);
        prefs.latest = latest.clone();
        self.prefs.save(&prefs)?;
        Ok(self.newer(latest))
    }

    fn newer(&self, release: Option<ReleaseInfo>) -> Option<ReleaseInfo> {
        release.filter(|r| r.version > self.current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{PortError, UpdatePrefs};
    use crate::use_cases::fakes::{release, FakeClock, InMemoryUpdatePrefs};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct FakeSource {
        calls: AtomicUsize,
        result: Mutex<Result<Option<ReleaseInfo>, String>>,
    }

    impl FakeSource {
        fn new(result: Result<Option<ReleaseInfo>, String>) -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                result: Mutex::new(result),
            })
        }
        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl ReleaseSource for FakeSource {
        fn latest(&self) -> Result<Option<ReleaseInfo>, PortError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.lock().unwrap().clone().map_err(PortError::Io)
        }
    }

    const DAY: u64 = CHECK_INTERVAL_SECS;

    fn setup(
        source: Arc<FakeSource>,
        prefs: UpdatePrefs,
        now: u64,
    ) -> (CheckForUpdates, Arc<InMemoryUpdatePrefs>, Arc<FakeClock>) {
        let repo = Arc::new(InMemoryUpdatePrefs::new(prefs));
        let clock = Arc::new(FakeClock::new(now));
        let uc = CheckForUpdates::new(source, repo.clone(), clock.clone(), Version::new(0, 1, 0));
        (uc, repo, clock)
    }

    #[test]
    fn returns_only_newer_releases() {
        let src = FakeSource::new(Ok(Some(release("0.2.0"))));
        let (uc, repo, _) = setup(src, UpdatePrefs::default(), 1_000);
        assert_eq!(
            uc.execute(false).unwrap().unwrap().version,
            Version::new(0, 2, 0)
        );
        assert_eq!(repo.get().last_check, Some(1_000));

        let src = FakeSource::new(Ok(Some(release("0.1.0"))));
        let (uc, _, _) = setup(src, UpdatePrefs::default(), 1_000);
        assert_eq!(uc.execute(false).unwrap(), None);

        let src = FakeSource::new(Ok(None));
        let (uc, _, _) = setup(src, UpdatePrefs::default(), 1_000);
        assert_eq!(uc.execute(false).unwrap(), None);
    }

    #[test]
    fn checks_at_most_once_a_day_and_remembers_result() {
        let src = FakeSource::new(Ok(Some(release("0.3.0"))));
        let (uc, _, clock) = setup(src.clone(), UpdatePrefs::default(), 10);
        assert!(uc.execute(false).unwrap().is_some());
        assert_eq!(src.calls(), 1);

        // Dentro de 24 h: não consulta, mas lembra da novidade.
        clock.set(10 + DAY - 1);
        assert_eq!(
            uc.execute(false).unwrap().unwrap().version,
            Version::new(0, 3, 0)
        );
        assert_eq!(src.calls(), 1);

        // Passadas 24 h: consulta de novo.
        clock.set(10 + DAY);
        uc.execute(false).unwrap();
        assert_eq!(src.calls(), 2);
    }

    #[test]
    fn force_ignores_interval_and_auto_check() {
        let src = FakeSource::new(Ok(Some(release("0.2.0"))));
        let prefs = UpdatePrefs {
            auto_check: false,
            last_check: Some(100),
            latest: None,
            ..Default::default()
        };
        let (uc, _, _) = setup(src.clone(), prefs, 101);
        assert_eq!(uc.execute(false).unwrap(), None);
        assert_eq!(src.calls(), 0);
        assert!(uc.execute(true).unwrap().is_some());
        assert_eq!(src.calls(), 1);
    }

    #[test]
    fn source_error_does_not_update_last_check() {
        let src = FakeSource::new(Err("sem rede".into()));
        let (uc, repo, _) = setup(src, UpdatePrefs::default(), 5);
        assert!(uc.execute(false).is_err());
        assert_eq!(repo.get().last_check, None);
    }
}
