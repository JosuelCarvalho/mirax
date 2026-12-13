use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use mirax_application::{PortError, ShareCodec};
use mirax_domain::{decode_cs2_share_code, Crosshair, CrosshairStyle, Rgb};

use crate::dto::CrosshairDto;

/// Prefixo da versão 1 do código. Também é o que continua sendo gerado
/// para toda mira que um Mirax antigo entende por inteiro.
const PREFIX: &str = "MRX1-";
/// Versão 2: mesma carga JSON, mas marca miras que usam recursos novos
/// (estilos `segmented`/`scatter` ou pulso). Um Mirax sem esses recursos
/// recusa o código com uma mensagem clara, em vez de mostrar em silêncio
/// uma cruz no lugar da mira compartilhada.
const PREFIX_V2: &str = "MRX2-";
/// Prefixo dos códigos gerados quando o projeto se chamava "Retícula".
/// Continua aceito na importação para não invalidar códigos já compartilhados.
const LEGACY_PREFIX: &str = "RET1-";

/// A mira depende de algo que o formato da versão 1 não conhece?
fn needs_v2(c: &Crosshair) -> bool {
    matches!(c.style, CrosshairStyle::Segmented | CrosshairStyle::Scatter) || c.pulse.enabled
}

/// Código de compartilhamento: prefixo + JSON em base64 (URL-safe).
///
/// - `MRX1-`: miras que só usam recursos da versão 1. Idêntico ao formato
///   antigo (os campos novos vão no JSON, mas versões antigas os ignoram).
/// - `MRX2-`: miras com estilo segmentado/dispersão ou pulso ligado.
///
/// A importação aceita `MRX1-`, `MRX2-`, o legado `RET1-` e os códigos de
/// mira do CS2 (`CS…` / `CSGO-…`, detectados pelo prefixo `CS`); campos
/// ausentes (códigos antigos) recebem o valor padrão.
/// O caminho de imagem não é exportado (é local de cada máquina).
pub struct Base64ShareCodec;

impl ShareCodec for Base64ShareCodec {
    fn encode(&self, crosshair: &Crosshair) -> String {
        let mut dto = CrosshairDto::from(crosshair);
        dto.image_path = None;
        let json = serde_json::to_vec(&dto).expect("DTO sempre serializa");
        let prefix = if needs_v2(crosshair) {
            PREFIX_V2
        } else {
            PREFIX
        };
        format!("{prefix}{}", URL_SAFE_NO_PAD.encode(json))
    }

    fn decode(&self, code: &str) -> Result<Crosshair, PortError> {
        let code = code.trim();
        if code.starts_with("CS") {
            return decode_cs2_share_code(code)
                .map(|c| c.to_crosshair())
                .map_err(|e| PortError::Format(e.to_string()));
        }
        let payload = code
            .strip_prefix(PREFIX)
            .or_else(|| code.strip_prefix(PREFIX_V2))
            .or_else(|| code.strip_prefix(LEGACY_PREFIX))
            .ok_or_else(|| {
                PortError::Format(format!(
                    "o código deve começar com {PREFIX}, {PREFIX_V2} ou CS (código do CS2)"
                ))
            })?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| PortError::Format("código corrompido".into()))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| PortError::Format("código corrompido: confira se copiou tudo".into()))?;
        // `#[serde(default)]` aceitaria `[]` ou `null` como "mira padrão".
        let Some(object) = value.as_object() else {
            return Err(PortError::Format(
                "código inválido: o conteúdo não é uma mira".into(),
            ));
        };
        // Código vindo de fora: cor ilegível é recusada (no state.json do
        // próprio usuário o DTO continua tolerante).
        let bad_color = |v: Option<&serde_json::Value>| {
            v.is_some_and(|v| v.as_str().is_none_or(|s| Rgb::from_hex(s).is_none()))
        };
        if bad_color(object.get("color"))
            || bad_color(object.get("outline").and_then(|o| o.get("color")))
        {
            return Err(PortError::Format(
                "cor inválida: use o formato #rrggbb".into(),
            ));
        }
        // Idem para o estilo: valor desconhecido viraria cruz sem aviso.
        if let Some(style) = object.get("style") {
            let known = style
                .as_str()
                .is_some_and(|s| CrosshairStyle::from_id(s).is_some());
            if !known {
                let shown = style
                    .as_str()
                    .map_or_else(|| style.to_string(), str::to_owned);
                return Err(PortError::Format(format!(
                    "estilo desconhecido: {shown}; este código pode ser de uma versão \
                     mais nova do Mirax"
                )));
            }
        }
        let dto: CrosshairDto = serde_json::from_value(value)
            .map_err(|e| PortError::Format(format!("código inválido: {e}")))?;
        Ok(dto.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirax_domain::Pulse;

    fn code_for(prefix: &str, json: &str) -> String {
        format!("{prefix}{}", URL_SAFE_NO_PAD.encode(json))
    }

    #[test]
    fn rejects_non_object_json() {
        for json in ["[]", "null", "42", "\"texto\"", "true", "[1,2]"] {
            let err = Base64ShareCodec
                .decode(&code_for("MRX2-", json))
                .unwrap_err()
                .to_string();
            assert!(err.contains("código inválido"), "{json}: {err}");
        }
    }

    #[test]
    fn rejects_garbled_json_and_bad_base64_clearly() {
        let err = Base64ShareCodec
            .decode(&code_for("RET1-", "{oops"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("código corrompido"), "{err}");
        let err = Base64ShareCodec.decode("RET1-abc").unwrap_err().to_string();
        assert!(err.contains("corrompido"), "{err}");
    }

    #[test]
    fn rejects_unknown_style_but_accepts_known_and_missing() {
        for json in [r#"{"style":"segmented_circle"}"#, r#"{"style":7}"#] {
            let err = Base64ShareCodec
                .decode(&code_for("MRX2-", json))
                .unwrap_err()
                .to_string();
            assert!(err.contains("estilo desconhecido"), "{json}: {err}");
            assert!(err.contains("versão mais nova"), "{err}");
        }
        let ok = Base64ShareCodec
            .decode(&code_for("MRX2-", r#"{"style":"segmented"}"#))
            .unwrap();
        assert_eq!(ok.style, CrosshairStyle::Segmented);
        assert!(Base64ShareCodec.decode(&code_for("MRX2-", "{}")).is_ok());
    }

    #[test]
    fn rejects_invalid_colors_but_keeps_missing_ones_default() {
        for json in [
            r#"{"color":"zzz"}"#,
            r##"{"color":"#12345"}"##,
            r#"{"color":7}"#,
            r#"{"outline":{"color":"nope"}}"#,
        ] {
            let err = Base64ShareCodec
                .decode(&code_for("MRX1-", json))
                .unwrap_err()
                .to_string();
            assert!(err.contains("cor inválida"), "{json}: {err}");
        }
        let ok = Base64ShareCodec
            .decode(&code_for("MRX1-", r##"{"color":"#ff0000"}"##))
            .unwrap();
        assert_eq!(ok.color, Rgb::RED);
        assert!(Base64ShareCodec.decode(&code_for("MRX1-", "{}")).is_ok());
    }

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
    fn decodes_cs2_codes() {
        let pro = &mirax_domain::cs2_pros()[0];
        let code = format!("  {}\n", pro.share_code);
        assert_eq!(Base64ShareCodec.decode(&code).unwrap(), pro.to_crosshair());
        assert!(Base64ShareCodec.decode("CSabc").is_err());
        let msg = Base64ShareCodec.decode("CS").unwrap_err().to_string();
        assert!(msg.contains("CS2"), "{msg}");
    }

    #[test]
    fn old_shapes_keep_the_v1_prefix() {
        let c = Crosshair {
            style: CrosshairStyle::Circle,
            ..Default::default()
        };
        assert!(Base64ShareCodec.encode(&c).starts_with(PREFIX));
    }

    #[test]
    fn new_features_use_the_v2_prefix_and_roundtrip() {
        let segmented = Crosshair {
            style: CrosshairStyle::Segmented,
            count: 7,
            segment_gap: 12.0,
            ..Default::default()
        };
        let scatter = Crosshair {
            style: CrosshairStyle::Scatter,
            count: 5,
            ..Default::default()
        };
        let pulsing = Crosshair {
            pulse: Pulse {
                enabled: true,
                period: 2.5,
                amplitude: 4.0,
            },
            ..Default::default()
        };
        for c in [segmented, scatter, pulsing] {
            let code = Base64ShareCodec.encode(&c);
            assert!(code.starts_with(PREFIX_V2), "{code}");
            assert_eq!(Base64ShareCodec.decode(&code).unwrap(), c);
        }
    }

    #[test]
    fn decodes_a_code_made_before_the_new_fields_existed() {
        // JSON de um MRX1 gerado pela versão 0.1.4 (sem count/segment_gap/pulse).
        let json = r##"{"style":"chevron","color":"#00FFFF","opacity":1.0,"thickness":2.0,"length":6.0,"gap":3.0,"dot_size":3.0,"radius":10.0,"center_dot":false,"outline":{"enabled":true,"thickness":1.0,"color":"#000000"},"rotation":12.0,"scale":1.0,"offset_x":0,"offset_y":0,"arms":{"top":true,"bottom":true,"left":true,"right":true},"antialias":false}"##;
        let code = format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(json));
        let c = Base64ShareCodec.decode(&code).unwrap();
        assert_eq!(c.style, CrosshairStyle::Chevron);
        assert_eq!(c.rotation, 12.0);
        assert_eq!(c.count, Crosshair::default().count);
        assert_eq!(c.pulse, Pulse::default());
    }

    #[test]
    fn v1_code_with_new_style_is_still_accepted() {
        let c = Crosshair {
            style: CrosshairStyle::Scatter,
            ..Default::default()
        };
        let code = Base64ShareCodec.encode(&c);
        let as_v1 = format!("{PREFIX}{}", &code[PREFIX_V2.len()..]);
        assert_eq!(Base64ShareCodec.decode(&as_v1).unwrap(), c);
    }

    #[test]
    fn out_of_range_new_fields_are_sanitized() {
        let json = r#"{"style":"segmented","count":500,"segment_gap":1e9,"pulse":{"enabled":true,"period":0,"amplitude":-5}}"#;
        let code = format!("{PREFIX_V2}{}", URL_SAFE_NO_PAD.encode(json));
        let c = Base64ShareCodec.decode(&code).unwrap();
        assert_eq!(c.count, 12);
        assert_eq!(c.segment_gap, 60.0);
        assert!(c.pulse.period >= 0.4 && c.pulse.amplitude >= 0.5);
    }

    #[test]
    fn every_known_prefix_is_accepted() {
        let mirax = Crosshair {
            style: CrosshairStyle::Chevron,
            ..Default::default()
        };
        let pulsing = Crosshair {
            pulse: Pulse {
                enabled: true,
                ..Pulse::default()
            },
            ..Default::default()
        };
        let v1 = Base64ShareCodec.encode(&mirax);
        let v2 = Base64ShareCodec.encode(&pulsing);
        let legacy = format!("{LEGACY_PREFIX}{}", &v1[PREFIX.len()..]);
        assert!(v1.starts_with("MRX1-") && v2.starts_with("MRX2-"));
        assert_eq!(Base64ShareCodec.decode(&v1).unwrap(), mirax);
        assert_eq!(Base64ShareCodec.decode(&v2).unwrap(), pulsing);
        assert_eq!(Base64ShareCodec.decode(&legacy).unwrap(), mirax);
        let pro = &mirax_domain::cs2_pros()[0];
        assert_eq!(
            Base64ShareCodec.decode(pro.share_code).unwrap(),
            pro.to_crosshair()
        );
        // Formato antigo `CSGO-xxxxx-...` (versão 4 do CS2).
        let csgo = "CSGO-rzHc8-DLSvk-ySemo-krZRy-ziPkO";
        let c = Base64ShareCodec.decode(csgo).unwrap();
        assert_eq!(c.thickness, 2.0);
    }

    #[test]
    fn rejects_garbage() {
        assert!(Base64ShareCodec.decode("abc").is_err());
        assert!(Base64ShareCodec.decode("MRX1-@@@").is_err());
        assert!(Base64ShareCodec.decode("RET1-@@@").is_err());
        assert!(Base64ShareCodec.decode("MRX2-@@@").is_err());
        assert!(Base64ShareCodec.decode("XYZ1-e30").is_err());
    }
}
