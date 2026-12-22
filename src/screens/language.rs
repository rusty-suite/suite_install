//! Écran 1 — choix de la langue d'installation (et de l'installeur lui-même).

use crate::i18n::PACKS;
use rusty_core::Lang;
use rusty_ui::{self as ui, ButtonKind, Text};

/// Langues de base intégrées au binaire, toujours disponibles. Nom de fichier du pack
/// (convention des applications installées) et stem correspondant.
pub const BASE_LANGUAGES: [(&str, &str); 7] = [
    ("EN_en.default.toml", "EN_en"),
    ("FR_fr.toml", "FR_fr"),
    ("CH_fr.toml", "CH_fr"),
    ("DE_de.toml", "DE_de"),
    ("CH_de.toml", "CH_de"),
    ("IT_it.toml", "IT_it"),
    ("CH_it.toml", "CH_it"),
];

/// Libellé d'un pack : nom de la langue pour les langues de base, sinon « xx-XX ».
pub fn language_label(file_name: &str) -> String {
    match BASE_LANGUAGES.iter().find(|(f, _)| *f == file_name) {
        Some((_, stem)) => rusty_core::lang::language_name(PACKS, stem),
        None => crate::i18n::stem_of(file_name).replace('_', "-"),
    }
}

/// Renvoie `true` quand l'utilisateur continue.
pub fn show(ui: &mut egui::Ui, selected: &mut String, extra_languages: &[String], t: &Lang) -> bool {
    let mut proceed = false;
    ui.label(Text::Heading.rich(t.t("ui.select_lang_subtitle")).color(ui::tokens::TEXT_PRIMARY));
    ui::card(ui, |ui| {
        for (file, _) in BASE_LANGUAGES {
            language_row(ui, selected, file);
        }
    });
    let extras: Vec<&String> = extra_languages.iter().filter(|l| !BASE_LANGUAGES.iter().any(|(f, _)| f == l)).collect();
    if !extras.is_empty() {
        ui.label(Text::Overline.rich(t.t("ui.other_languages")).color(ui::tokens::TEXT_MUTED));
        ui.horizontal_wrapped(|ui| {
            for file in extras {
                language_row(ui, selected, file);
            }
        });
    }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui::button(ui, &t.t("ui.continue_btn"), ButtonKind::Primary).clicked() {
            proceed = true;
        }
    });
    proceed
}

fn language_row(ui: &mut egui::Ui, selected: &mut String, file: &str) {
    let active = selected == file;
    ui.horizontal(|ui| {
        let kind = if active { ButtonKind::Secondary } else { ButtonKind::Quiet };
        if ui::button(ui, &language_label(file), kind).clicked() {
            *selected = file.to_string();
        }
        if active {
            ui.label(ui::icons::rich(ui::icons::CHECK, 16.0).color(ui::tokens::SUCCESS));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_use_language_names() {
        assert_eq!(language_label("CH_fr.toml"), "Français (Suisse)");
        assert_eq!(language_label("ES_es.toml"), "ES-es");
    }
}
