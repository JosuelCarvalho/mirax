use std::sync::Arc;

use mirax_domain::ReleaseInfo;

use crate::{
    error::AppResult,
    ports::{InstallOutcome, LinkOpener, UpdateInstaller},
};

/// Caso de uso: instalar uma release (ou abrir a página dela, quando a
/// instalação automática não for possível).
pub struct InstallUpdate {
    installer: Arc<dyn UpdateInstaller>,
    links: Arc<dyn LinkOpener>,
}

impl InstallUpdate {
    pub fn new(installer: Arc<dyn UpdateInstaller>, links: Arc<dyn LinkOpener>) -> Self {
        Self { installer, links }
    }

    pub fn execute(&self, release: &ReleaseInfo) -> AppResult<InstallOutcome> {
        Ok(self.installer.install(release)?)
    }

    /// Abre a página da release no navegador.
    pub fn open_page(&self, release: &ReleaseInfo) -> AppResult<()> {
        Ok(self.links.open(&release.page_url)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::PortError;
    use crate::use_cases::fakes::release;
    use std::sync::Mutex;

    struct FakeInstaller(Result<InstallOutcome, String>);

    impl UpdateInstaller for FakeInstaller {
        fn install(&self, _: &ReleaseInfo) -> Result<InstallOutcome, PortError> {
            self.0.clone().map_err(PortError::Io)
        }
    }

    #[derive(Default)]
    struct RecordingLinks(Mutex<Vec<String>>);

    impl LinkOpener for RecordingLinks {
        fn open(&self, url: &str) -> Result<(), PortError> {
            self.0.lock().unwrap().push(url.into());
            Ok(())
        }
    }

    #[test]
    fn delegates_install_and_open_page() {
        let r = release("0.2.0");
        let links = Arc::new(RecordingLinks::default());
        let uc = InstallUpdate::new(
            Arc::new(FakeInstaller(Ok(InstallOutcome::Installed(r.version)))),
            links.clone(),
        );
        assert_eq!(
            uc.execute(&r).unwrap(),
            InstallOutcome::Installed(r.version)
        );
        uc.open_page(&r).unwrap();
        assert_eq!(*links.0.lock().unwrap(), vec![r.page_url.clone()]);

        let failing = InstallUpdate::new(Arc::new(FakeInstaller(Err("x".into()))), links);
        assert!(failing.execute(&r).is_err());
    }
}
