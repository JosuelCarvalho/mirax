//! Código de partilha do CS2 (o texto colável no jogo): decodificação e
//! conversão para a `Crosshair` do Mirax.
//!
//! Formatos aceitos (layout conforme a documentação do projeto aberto
//! `akiver/csgo-sharecode`, validado contra os códigos da tabela de pros):
//!
//! - `cs2-v1`: `CS` + 44 caracteres (32 bytes). Formato atual do jogo.
//! - `legacy-v3` e `legacy-v4`: `CSGO-xxxxx-xxxxx-xxxxx-xxxxx-xxxxx`
//!   (18 bytes), de uma fase anterior do CS2. Não trazem a cor do contorno
//!   (vira preto). O `legacy-v1` (CS:GO, tamanhos em unidades do jogo e não
//!   em pixels) não é suportado.
//!
//! Todos guardam um inteiro grande em base 57, com o caractere menos
//! significativo primeiro; os bytes são lidos em big-endian e o byte 0 é a
//! soma (mod 256) dos demais.

use std::fmt;

use crate::{
    color::Rgb,
    crosshair::{Arms, Crosshair, Offset, Outline},
    cs2_pros::REFERENCE_HEIGHT,
    style::CrosshairStyle,
};

const DICTIONARY: &[u8; 57] = b"ABCDEFGHJKLMNOPQRSTUVWXYZabcdefhijkmnopqrstuvwxyz23456789";
const CS2_CHARS: usize = 44;
const CS2_BYTES: usize = 32;
const LEGACY_CHARS: usize = 25;
const LEGACY_BYTES: usize = 18;

/// Altura de tela mínima que o jogo aceita (ele sobe valores menores).
const MIN_SCREEN_HEIGHT: u16 = 240;

/// Mira como o CS2 a guarda (valores em pixels numa altura de tela).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cs2Crosshair {
    /// Comprimento de cada braço, em pixels.
    pub length: u8,
    /// Largura dos braços, em pixels.
    pub thickness: u8,
    /// Espaço vazio entre o braço e a borda do braço perpendicular.
    pub gap: i16,
    /// 0 = sem contorno, 1 = contorno, 2 = meio contorno.
    pub outline: u8,
    pub outline_rgba: [u8; 4],
    pub dot: bool,
    pub t_style: bool,
    /// Só o estilo "apenas ponto" (6) muda o desenho; os demais viram cruz.
    pub dot_only: bool,
    pub rgba: [u8; 4],
    /// Altura da tela em que a mira foi feita (o CS2 escala por ela).
    pub screen_height: u16,
}

/// Motivo de um código de partilha do CS2 ser recusado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cs2CodeError {
    /// Não começa com `CS`.
    BadPrefix,
    /// Tamanho não corresponde a nenhum formato conhecido.
    BadLength,
    /// Caractere fora do alfabeto do código.
    BadChar,
    /// Valor grande demais para o tamanho do formato.
    Overflow,
    /// A soma de verificação não confere (código digitado errado).
    BadChecksum,
    /// Versão do formato desconhecida ou não suportada.
    UnsupportedVersion,
    /// Altura de tela zero (código inválido para o jogo).
    BadScreenHeight,
}

impl fmt::Display for Cs2CodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadPrefix => "o código do CS2 deve começar com CS",
            Self::BadLength => "tamanho de código do CS2 inválido",
            Self::BadChar => "o código do CS2 tem caracteres inválidos",
            Self::Overflow => "código do CS2 corrompido",
            Self::BadChecksum => "código do CS2 com erro (soma de verificação não confere)",
            Self::UnsupportedVersion => "versão de código do CS2 não suportada",
            Self::BadScreenHeight => "código do CS2 com altura de tela inválida",
        })
    }
}

impl std::error::Error for Cs2CodeError {}

impl Cs2Crosshair {
    /// Converte para a mira do Mirax, com tamanho de referência 1080p.
    ///
    /// - Estilos dinâmicos, círculo, quadrado e "quad" viram cruz estática
    ///   (ou T); só "apenas ponto" vira o estilo Ponto. Recuo, divisão
    ///   dinâmica e mira de luneta são ignorados.
    /// - O gap do CS2 conta a partir da borda do braço perpendicular; o do
    ///   Mirax, do centro: soma-se metade da espessura.
    /// - Contorno "meio" (modo 2) vira contorno inteiro de 1 px; a
    ///   transparência do contorno é ignorada.
    pub fn to_crosshair(&self) -> Crosshair {
        let thickness = f32::from(self.thickness);
        let [r, g, b, a] = self.rgba;
        let [or, og, ob, _] = self.outline_rgba;
        Crosshair {
            style: if self.dot_only {
                CrosshairStyle::Dot
            } else if self.t_style {
                CrosshairStyle::T
            } else {
                CrosshairStyle::Cross
            },
            color: Rgb::new(r, g, b),
            opacity: f32::from(a) / 255.0,
            thickness,
            length: f32::from(self.length),
            gap: f32::from(self.gap) + thickness / 2.0,
            dot_size: thickness,
            center_dot: self.dot,
            outline: Outline {
                enabled: self.outline != 0,
                thickness: 1.0,
                color: Rgb::new(or, og, ob),
            },
            rotation: 0.0,
            scale: REFERENCE_HEIGHT / f32::from(self.screen_height.max(1)),
            offset: Offset::default(),
            arms: Arms::ALL,
            antialias: false,
            image_path: None,
            ..Crosshair::default()
        }
        .sanitized()
    }
}

/// Decodifica um código de partilha do CS2 (`CS…` ou `CSGO-…`).
///
/// A altura de tela do código é preservada em `screen_height`; o
/// `to_crosshair` escala a mira a partir dela.
pub fn decode_cs2_share_code(code: &str) -> Result<Cs2Crosshair, Cs2CodeError> {
    let code = code.trim();
    let rest = code.strip_prefix("CS").ok_or(Cs2CodeError::BadPrefix)?;
    // Um código novo pode, por acaso, começar com "GO": decide pelo tamanho.
    if rest.len() == CS2_CHARS {
        let bytes = chars_to_bytes(rest, CS2_BYTES)?;
        check_checksum(&bytes)?;
        return match bytes[1] {
            1 => decode_v1(&bytes),
            _ => Err(Cs2CodeError::UnsupportedVersion),
        };
    }
    if let Some(body) = rest.strip_prefix("GO") {
        let chars: String = body.chars().filter(|&c| c != '-').collect();
        if chars.len() == LEGACY_CHARS {
            let bytes = chars_to_bytes(&chars, LEGACY_BYTES)?;
            check_checksum(&bytes)?;
            return match bytes[1] {
                3 => Ok(decode_legacy(&bytes, false)),
                4 => Ok(decode_legacy(&bytes, true)),
                _ => Err(Cs2CodeError::UnsupportedVersion),
            };
        }
    }
    Err(Cs2CodeError::BadLength)
}

/// Lê o inteiro em base 57 (caractere menos significativo primeiro) como
/// bytes big-endian de tamanho fixo.
fn chars_to_bytes(chars: &str, len: usize) -> Result<Vec<u8>, Cs2CodeError> {
    let mut bytes = vec![0u8; len];
    for c in chars.chars().rev() {
        let digit = DICTIONARY
            .iter()
            .position(|&d| char::from(d) == c)
            .ok_or(Cs2CodeError::BadChar)?;
        // bytes = bytes * 57 + digit
        let mut carry = digit as u32;
        for b in bytes.iter_mut().rev() {
            let v = u32::from(*b) * 57 + carry;
            *b = (v & 0xff) as u8;
            carry = v >> 8;
        }
        if carry != 0 {
            return Err(Cs2CodeError::Overflow);
        }
    }
    Ok(bytes)
}

fn check_checksum(bytes: &[u8]) -> Result<(), Cs2CodeError> {
    let sum = bytes[1..].iter().fold(0u8, |s, &b| s.wrapping_add(b));
    if sum == bytes[0] {
        Ok(())
    } else {
        Err(Cs2CodeError::BadChecksum)
    }
}

fn decode_v1(b: &[u8]) -> Result<Cs2Crosshair, Cs2CodeError> {
    let screen_height = u16::from_le_bytes([b[2], b[3]]);
    if screen_height == 0 {
        return Err(Cs2CodeError::BadScreenHeight);
    }
    Ok(Cs2Crosshair {
        length: b[16],
        thickness: (b[13] & 0x3f).min(32),
        gap: i16::from_le_bytes([b[14], b[15]]).clamp(-3840, 3840),
        outline: (b[13] >> 6).min(2),
        outline_rgba: [b[9], b[10], b[11], b[12]],
        dot: b[4] & 0x40 != 0,
        t_style: b[4] & 0x80 != 0,
        dot_only: b[4] & 0x1f == 6,
        rgba: [b[5], b[6], b[7], b[8]],
        screen_height: screen_height.max(MIN_SCREEN_HEIGHT),
    })
}

fn decode_legacy(b: &[u8], v4: bool) -> Cs2Crosshair {
    let bits = u32::from_le_bytes([b[10], b[11], b[12], b[13]]);
    let outline = if v4 {
        ((bits >> 28) & 3).min(2) as u8
    } else {
        u8::from(b[2] & 0x20 != 0)
    };
    let screen_height = u16::from_le_bytes([b[14], b[15]]);
    Cs2Crosshair {
        length: b[8],
        thickness: (((bits >> 23) & 0x1f) as u8).min(32),
        gap: i16::from(b[7]),
        outline,
        outline_rgba: [0, 0, 0, 255],
        dot: b[2] & 0x40 != 0,
        t_style: b[2] & 0x80 != 0,
        dot_only: b[2] & 0x0f == 6,
        rgba: [b[3], b[4], b[5], b[6]],
        screen_height: screen_height.max(MIN_SCREEN_HEIGHT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cs2_pros::cs2_pros;

    const CODE: &str = "CSEdromTGM7ij4BWeDiWRhvP5pGSYTZoO3TFLyE2uKT4PF";

    #[test]
    fn decodes_every_pro_code() {
        for p in cs2_pros() {
            let d =
                decode_cs2_share_code(p.share_code).unwrap_or_else(|e| panic!("{}: {e}", p.nick));
            let mut expected = p.to_cs2();
            // A altura de tela não é conferida: vem do código, não dos dados crus.
            expected.screen_height = d.screen_height;
            assert_eq!(d, expected, "{}", p.nick);
        }
    }

    #[test]
    fn decoded_pro_converts_like_the_table() {
        let p = &cs2_pros()[0];
        let d = decode_cs2_share_code(p.share_code).unwrap();
        assert_eq!(d.screen_height, p.screen_height);
        assert_eq!(d.to_crosshair(), p.to_crosshair());
    }

    #[test]
    fn ignores_surrounding_whitespace() {
        let a = decode_cs2_share_code(CODE).unwrap();
        assert_eq!(decode_cs2_share_code(&format!("  {CODE}\r\n")).unwrap(), a);
    }

    #[test]
    fn rejects_bad_prefix() {
        assert_eq!(decode_cs2_share_code("XX"), Err(Cs2CodeError::BadPrefix));
        assert_eq!(
            decode_cs2_share_code(&CODE.replacen("CS", "XS", 1)),
            Err(Cs2CodeError::BadPrefix)
        );
    }

    #[test]
    fn rejects_wrong_length() {
        assert_eq!(decode_cs2_share_code("CS"), Err(Cs2CodeError::BadLength));
        assert_eq!(
            decode_cs2_share_code(&CODE[..CODE.len() - 1]),
            Err(Cs2CodeError::BadLength)
        );
        assert_eq!(
            decode_cs2_share_code(&format!("{CODE}A")),
            Err(Cs2CodeError::BadLength)
        );
    }

    #[test]
    fn rejects_chars_outside_alphabet() {
        for bad in ['0', '1', 'I', 'g', 'l', '-', ' ', 'é'] {
            let mut s: Vec<char> = CODE.chars().collect();
            s[10] = bad;
            let s: String = s.into_iter().collect();
            assert!(decode_cs2_share_code(&s).is_err(), "{bad}");
        }
        let mut s = CODE.to_string();
        s.replace_range(10..11, "0");
        assert_eq!(decode_cs2_share_code(&s), Err(Cs2CodeError::BadChar));
    }

    #[test]
    fn rejects_bad_checksum_or_overflow() {
        // Trocar o primeiro caractere de dados muda o valor: checksum ou overflow.
        let mut s = CODE.to_string();
        s.replace_range(3..4, if &CODE[3..4] == "A" { "B" } else { "A" });
        assert!(matches!(
            decode_cs2_share_code(&s),
            Err(Cs2CodeError::BadChecksum | Cs2CodeError::Overflow)
        ));
        // Troca de um caractere do meio: checksum quebra com certeza.
        let mut s = CODE.to_string();
        s.replace_range(30..31, if &CODE[30..31] == "A" { "B" } else { "A" });
        assert!(decode_cs2_share_code(&s).is_err());
    }

    /// Codifica bytes no formato do jogo (só para testes).
    fn encode(bytes: &[u8], chars: usize) -> String {
        let mut n = bytes.to_vec();
        let mut out = String::new();
        for _ in 0..chars {
            let mut rem = 0u32;
            for b in n.iter_mut() {
                let v = rem * 256 + u32::from(*b);
                *b = (v / 57) as u8;
                rem = v % 57;
            }
            out.push(char::from(DICTIONARY[rem as usize]));
        }
        out
    }

    fn with_checksum(mut b: Vec<u8>) -> Vec<u8> {
        b[0] = b[1..].iter().fold(0u8, |s, &x| s.wrapping_add(x));
        b
    }

    #[test]
    fn decodes_legacy_v4_code() {
        let mut b = vec![0u8; 18];
        b[1] = 4;
        b[2] = 4 | 0x40; // estilo 4, ponto
        b[3..7].copy_from_slice(&[10, 20, 30, 255]);
        b[7] = 3; // gap
        b[8] = 5; // comprimento
        let bits: u32 = (2 << 23) | (1 << 28); // espessura 2, contorno inteiro
        b[10..14].copy_from_slice(&bits.to_le_bytes());
        b[14..16].copy_from_slice(&1080u16.to_le_bytes());
        let b = with_checksum(b);
        let c = encode(&b, 25);
        let code = format!(
            "CSGO-{}-{}-{}-{}-{}",
            &c[0..5],
            &c[5..10],
            &c[10..15],
            &c[15..20],
            &c[20..25]
        );
        let want = Cs2Crosshair {
            length: 5,
            thickness: 2,
            gap: 3,
            outline: 1,
            outline_rgba: [0, 0, 0, 255],
            dot: true,
            t_style: false,
            dot_only: false,
            rgba: [10, 20, 30, 255],
            screen_height: 1080,
        };
        assert_eq!(decode_cs2_share_code(&code).unwrap(), want);
        assert_eq!(decode_cs2_share_code(&format!("CSGO{c}")).unwrap(), want);
        // Versão 1 (CS:GO) não é suportada.
        let mut old = b.clone();
        old[1] = 1;
        let c = encode(&with_checksum(old), 25);
        assert_eq!(
            decode_cs2_share_code(&format!("CSGO{c}")),
            Err(Cs2CodeError::UnsupportedVersion)
        );
    }

    #[test]
    fn dot_only_style_becomes_dot() {
        let mut b = vec![0u8; 32];
        b[1] = 1;
        b[2..4].copy_from_slice(&1080u16.to_le_bytes());
        b[4] = 6;
        b[13] = 2;
        let code = format!("CS{}", encode(&with_checksum(b), 44));
        let c = decode_cs2_share_code(&code).unwrap().to_crosshair();
        assert_eq!(c.style, CrosshairStyle::Dot);
    }
}
