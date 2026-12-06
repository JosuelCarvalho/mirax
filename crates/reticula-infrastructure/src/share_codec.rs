use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reticula_application::{PortError, ShareCodec};
use reticula_domain::Crosshair;

use crate::dto::CrosshairDto;

const PREFIX: &str = "RET1-";

/// Código de partilha: `RET1-` + JSON em base64 (URL-safe).
/// O caminho de imagem não é exportado (é local de cada máquina).
pub struct Base64ShareCodec;

impl ShareCodec for Base64ShareCodec {
    fn encode(&self, crosshair: &Crosshair) -> String {
        let mut dto = CrosshairDto::from(crosshair);
        dto.image_path = None;
        let json = serde_json::to_vec(&dto).expect("DTO sempre serializa");
        format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }

    fn decode(&self, code: &str) -> Result<Crosshair, PortError> {
        let payload = code
            .trim()
            .strip_prefix(PREFIX)
            .ok_or_else(|| PortError::Format(format!("o código deve começar com {PREFIX}")))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| PortError::Format("código corrompido".into()))?;
        let dto: CrosshairDto =
            serde_json::from_slice(&bytes).map_err(|e| PortError::Format(e.to_string()))?;
        Ok(dto.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reticula_domain::CrosshairStyle;

    #[test]
    fn roundtrip() {
        let c = Crosshair {
            style: CrosshairStyle::Chevron,
            rotation: 12.0,
            ..Default::default()
        };
        let code = Base64ShareCodec.encode(&c);
        assert!(code.starts_with(PREFIX));
        assert_eq!(Base64ShareCodec.decode(&code).unwrap(), c);
    }

    #[test]
    fn rejects_garbage() {
        assert!(Base64ShareCodec.decode("abc").is_err());
        assert!(Base64ShareCodec.decode("RET1-@@@").is_err());
    }
}
