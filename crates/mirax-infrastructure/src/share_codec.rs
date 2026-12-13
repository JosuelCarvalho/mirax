use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use mirax_application::{PortError, ShareCodec};
use mirax_domain::Crosshair;

use crate::dto::CrosshairDto;

const PREFIX: &str = "MRX1-";
/// Prefixo dos códigos gerados quando o projeto se chamava "Retícula".
/// Continua aceito na importação para não invalidar códigos já compartilhados.
const LEGACY_PREFIX: &str = "RET1-";

/// Código de compartilhamento: `MRX1-` + JSON em base64 (URL-safe).
/// Na importação também aceita o prefixo legado `RET1-`.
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
        let code = code.trim();
        let payload = code
            .strip_prefix(PREFIX)
            .or_else(|| code.strip_prefix(LEGACY_PREFIX))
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
    use mirax_domain::CrosshairStyle;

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
    fn encodes_with_mirax_prefix() {
        let code = Base64ShareCodec.encode(&Crosshair::default());
        assert!(code.starts_with("MRX1-"));
    }

    #[test]
    fn decodes_legacy_prefix() {
        let c = Crosshair {
            style: CrosshairStyle::Diamond,
            gap: 5.0,
            ..Default::default()
        };
        let code = Base64ShareCodec.encode(&c);
        let legacy = format!("{LEGACY_PREFIX}{}", &code[PREFIX.len()..]);
        assert_eq!(Base64ShareCodec.decode(&legacy).unwrap(), c);
        assert_eq!(
            Base64ShareCodec.decode(&format!("  {legacy}\n")).unwrap(),
            c
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(Base64ShareCodec.decode("abc").is_err());
        assert!(Base64ShareCodec.decode("MRX1-@@@").is_err());
        assert!(Base64ShareCodec.decode("RET1-@@@").is_err());
        assert!(Base64ShareCodec.decode("XYZ1-e30").is_err());
    }
}
