//! Tipografia embutida: Inter (SIL Open Font License 1.1, ver
//! `assets/fonts/OFL.txt`) em Regular, Medium e Semibold. Nada é lido do
//! sistema: o app tem a mesma aparência em qualquer máquina.

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

const REGULAR: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Regular.ttf");
const MEDIUM: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Medium.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-SemiBold.ttf");

/// Família de peso médio.
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Família seminegrito.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Definições de fonte: Inter na frente e, como reserva para símbolos que
/// ela não tem, as fontes que acompanham o egui.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("inter-regular", REGULAR),
        ("inter-medium", MEDIUM),
        ("inter-semibold", SEMIBOLD),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_static(bytes));
    }
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let with_first = |first: &str| {
        let mut family = defaults.clone();
        family.insert(0, first.to_owned());
        family
    };
    fonts
        .families
        .insert(FontFamily::Proportional, with_first("inter-regular"));
    fonts.families.insert(medium(), with_first("inter-medium"));
    fonts
        .families
        .insert(semibold(), with_first("inter-semibold"));
    fonts
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inter_is_first_in_every_family() {
        let fonts = definitions();
        for (family, name) in [
            (FontFamily::Proportional, "inter-regular"),
            (medium(), "inter-medium"),
            (semibold(), "inter-semibold"),
        ] {
            assert_eq!(fonts.families[&family][0], name);
        }
        assert!(fonts.families.contains_key(&FontFamily::Monospace));
    }
}
