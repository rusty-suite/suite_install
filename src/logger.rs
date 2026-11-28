// =============================================================================
// logger.rs — Journal de l'installeur
//
// Le journal (fichier avec rotation, rapport de plantage) est fourni par
// `rusty_core::journal` (charte Rusty Suite, section 06). Ce module garde l'appel
// historique `logger::write(module, niveau, message)` utilisé partout dans
// l'installeur et le transmet à la façade `log`.
// =============================================================================

use std::path::PathBuf;
use std::sync::OnceLock;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Installe le journal dans le dossier de données de l'installeur.
pub fn init() {
    LOG_PATH.get_or_init(|| rusty_core::journal::init(crate::APP_ID, crate::VERSION, &crate::data_dir()));
}

/// Chemin du fichier journal (bouton « Journal »).
pub fn path() -> Option<&'static PathBuf> {
    LOG_PATH.get()
}

/// Écrit une ligne : `module` sert de catégorie, `level` vaut INFO, WARN ou ERROR.
pub fn write(module: &str, level: &str, msg: &str) {
    let level = match level {
        "ERROR" => log::Level::Error,
        "WARN" => log::Level::Warn,
        "DEBUG" => log::Level::Debug,
        _ => log::Level::Info,
    };
    log::log!(target: module, level, "{msg}");
}
