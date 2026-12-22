// =============================================================================
// i18n.rs — Textes de l'installeur
//
// Les textes sont dans les packs TOML `lang/*.toml` (section `[ui]`), chargés par
// `rusty_core::lang` (charte Rusty Suite, section 05 : 7 langues, repli sur l'anglais).
// Les écrans lisent les textes par clé, comme dans les autres programmes de la suite :
// `t.t("section.cle")` ; le test `keys_used_in_code_exist` vérifie que chaque clé
// écrite dans le code existe en anglais. Une langue est chargée une seule fois puis
// gardée pour toute la durée du programme.
// =============================================================================

use rusty_core::Lang;
use std::collections::HashMap;
use std::sync::Mutex;

/// Packs de langue intégrés au binaire (nom de fichier historique pour l'anglais).
pub const PACKS: rusty_core::lang::Packs = &[
    ("EN_en", include_str!("../lang/EN_en.default.toml")),
    ("FR_fr", include_str!("../lang/FR_fr.toml")),
    ("CH_fr", include_str!("../lang/CH_fr.toml")),
    ("DE_de", include_str!("../lang/DE_de.toml")),
    ("CH_de", include_str!("../lang/CH_de.toml")),
    ("IT_it", include_str!("../lang/IT_it.toml")),
    ("CH_it", include_str!("../lang/CH_it.toml")),
];

/// Stem d'une langue (« FR_fr ») depuis un nom de fichier de pack (« FR_fr.toml »,
/// « EN_en.default.toml ») ou un stem déjà nu.
pub fn stem_of(language: &str) -> &str {
    language
        .strip_suffix(".default.toml")
        .or_else(|| language.strip_suffix(".toml"))
        .unwrap_or(language)
}

static CACHE: Mutex<Option<HashMap<String, &'static Lang>>> = Mutex::new(None);

/// Textes d'une langue (nom de fichier ou stem). Construits une fois par langue puis
/// conservés : au plus 7 langues de base, plus les langues ajoutées sur GitHub.
pub fn get(language: &str) -> &'static Lang {
    let stem = stem_of(language).to_string();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = cache.get_or_insert_with(HashMap::new);
    if let Some(t) = map.get(&stem) {
        return t;
    }
    let lang = Lang::load(PACKS, &crate::data_dir(), &stem);
    let t: &'static Lang = Box::leak(Box::new(lang));
    map.insert(stem, t);
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_have_the_same_keys() {
        assert_eq!(rusty_core::lang::check_packs(PACKS), Vec::<String>::new());
    }

    #[test]
    fn texts_follow_the_charter() {
        for (stem, text) in PACKS {
            assert!(!text.contains('\u{2014}'), "{stem} contient un tiret cadratin");
        }
        let ch_de = PACKS.iter().find(|(s, _)| *s == "CH_de").unwrap().1;
        assert!(!ch_de.contains('\u{df}'), "CH_de doit utiliser « ss »");
    }

    #[test]
    fn every_language_is_translated() {
        let t = get("CH_fr.toml");
        assert_eq!(t.stem, "CH_fr");
        assert!(t.t("eula.text").contains("GPL"));
        assert_ne!(t.t("ui.continue_btn"), get("EN_en").t("ui.continue_btn"));
        assert_eq!(stem_of("EN_en.default.toml"), "EN_en");
    }

    /// Chaque clé de traduction écrite dans le code existe en anglais.
    #[test]
    fn keys_used_in_code_exist() {
        use std::collections::BTreeSet;
        use std::path::Path;
        let lang = get("EN_en");
        let reference: BTreeSet<&String> = lang.keys().collect();
        let sections: BTreeSet<&str> = reference.iter().filter_map(|k| k.split_once('.').map(|(s, _)| s)).collect();
        let mut missing = Vec::new();
        let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for lit in text.split('"').skip(1).step_by(2) {
                    let is_key = lit.contains('.')
                        && lit.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
                        && sections.contains(lit.split('.').next().unwrap())
                        && !lit.ends_with('.')
                        && !matches!(lit.rsplit('.').next(), Some("json" | "toml" | "md" | "exe" | "log" | "txt" | "rs" | "deb" | "desktop" | "png" | "svg" | "ico" | "sh"));
                    if is_key && !lang.has(lit) {
                        missing.push(format!("{}: {lit}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "clés absentes de l'anglais : {missing:#?}");
    }
}
