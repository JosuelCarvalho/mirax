//! Versão de um programa no formato semver `MAJOR.MINOR.PATCH`.

use std::fmt;

/// Objeto de valor: versão semântica sem pré-release nem metadados.
/// A ordem é a numérica (`0.10.0` > `0.9.9`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionParseError(pub String);

impl fmt::Display for VersionParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "versão inválida: '{}'", self.0)
    }
}

impl std::error::Error for VersionParseError {}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Aceita `"0.2.0"` e `"v0.2.0"` (como nas tags do git), com espaços
    /// nas pontas. Pré-releases (`1.0.0-rc.1`) são recusadas.
    pub fn parse(text: &str) -> Result<Self, VersionParseError> {
        let err = || VersionParseError(text.to_owned());
        let t = text.trim();
        let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
        let mut parts = t.split('.');
        let mut next = || -> Result<u64, VersionParseError> {
            let p = parts.next().ok_or_else(err)?;
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(err());
            }
            p.parse().map_err(|_| err())
        };
        let v = Self::new(next()?, next()?, next()?);
        if parts.next().is_some() {
            return Err(err());
        }
        Ok(v)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::str::FromStr for Version {
    type Err = VersionParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_with_and_without_v() {
        assert_eq!(Version::parse("0.2.0"), Ok(Version::new(0, 2, 0)));
        assert_eq!(Version::parse("v0.2.0"), Ok(Version::new(0, 2, 0)));
        assert_eq!(Version::parse(" V10.20.30 "), Ok(Version::new(10, 20, 30)));
    }

    #[test]
    fn rejects_invalid() {
        for bad in [
            "",
            "v",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1..3",
            "-1.2.3",
            "1.2.3-rc.1",
            "+1.2.3",
            "1.2.3 4",
        ] {
            assert!(Version::parse(bad).is_err(), "{bad:?} deveria falhar");
        }
    }

    #[test]
    fn orders_numerically() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert!(v("0.1.1") > v("0.1.0"));
        assert_eq!(v("v0.1.0"), v("0.1.0"));
    }

    #[test]
    fn displays_without_prefix() {
        assert_eq!(Version::new(1, 2, 3).to_string(), "1.2.3");
    }
}
