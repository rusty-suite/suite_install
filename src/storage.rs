// =============================================================================
// storage.rs — où l'installeur range ses fichiers
//
// Inventaire de l'ancien dossier `suite_install-data` (créé à côté de l'exécutable,
// donc visible et modifiable par l'utilisateur) :
//   - settings.toml : langue choisie, mises à jour automatiques  -> À GARDER
//   - lang/         : packs de langue locaux (traductions modifiables) -> À GARDER
//   - journal       : fichiers de log avec rotation (bouton « Journal ») -> À GARDER
//   - update/       : sauvegarde de l'ancien exécutable + marqueurs de mise à jour
//                     de l'installeur, nécessaires après le redémarrage -> À GARDER
//   - téléchargements, certificats, archives : dans le dossier d'AppData de chaque
//     programme (`.tmp`) -> temporaires : inutiles dès l'installation terminée.
//
// Choix :
//   - données durables -> profil utilisateur, jamais à côté de l'exécutable :
//     Windows `%LOCALAPPDATA%\rusty-suite\suite_install\`,
//     Linux `$XDG_DATA_HOME` ou `~/.local/share/rusty-suite/suite_install/` ;
//   - fichiers utiles seulement pendant l'exécution -> dossier temporaire dédié
//     `<temp>/rusty-suite-install-<pid>/`, supprimé à la fermeture (garde `Drop`)
//     et, pour les exécutions interrompues, au démarrage suivant.
//   - Il n'existe aucun registre « de ce qui a été installé » propre à l'installeur :
//     chaque programme garde son `install.json` dans son propre dossier de données.
// =============================================================================

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Dossier parent commun à toutes les applications de la suite, dans le profil.
const SUITE_DIR: &str = "rusty-suite";
/// Préfixe des dossiers temporaires d'une exécution (suivi de l'identifiant du processus).
const TEMP_PREFIX: &str = "rusty-suite-install-";
/// Au-delà de cette durée sans modification, un dossier temporaire est considéré
/// comme laissé par une exécution interrompue (on ne sait pas tester qu'un processus
/// est vivant sans dépendance supplémentaire ; aucune installation ne dure autant).
const STALE_AFTER: Duration = Duration::from_secs(6 * 3600);
/// Suffixe du dossier de données créé autrefois à côté de l'exécutable.
const LEGACY_DIR_SUFFIX: &str = "-data";
/// Contenu de l'ancien dossier qu'on ne migre pas : les marqueurs de mise à jour
/// contiennent des chemins absolus vers l'ancien emplacement.
const LEGACY_SKIPPED: &str = "update";

/// Dossier de données durables de `app` dans le profil, à partir de la base fournie
/// (`dirs::data_local_dir()`), séparé de l'appel système pour pouvoir le tester.
pub fn profile_dir_from(base: Option<PathBuf>, app: &str) -> Option<PathBuf> {
    base.map(|b| b.join(SUITE_DIR).join(app))
}

/// Nom du dossier temporaire d'un processus.
pub fn temp_dir_name(pid: u32) -> String {
    format!("{TEMP_PREFIX}{pid}")
}

/// Vrai si `name` est un dossier temporaire de l'installeur (d'un processus quelconque).
pub fn is_run_temp_name(name: &str) -> bool {
    name.strip_prefix(TEMP_PREFIX).is_some_and(|pid| !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit()))
}

/// Vrai si un dossier modifié à `modified` est périmé à l'instant `now`.
pub fn is_stale(modified: SystemTime, now: SystemTime) -> bool {
    now.duration_since(modified).map(|age| age >= STALE_AFTER).unwrap_or(false)
}

/// Dossier temporaire de l'exécution en cours (`<temp>/rusty-suite-install-<pid>`).
pub fn run_temp_dir() -> PathBuf {
    std::env::temp_dir().join(temp_dir_name(std::process::id()))
}

/// Dossier de données durables de l'installeur (créé au besoin). Si le profil est
/// introuvable, on se rabat sur le dossier temporaire de l'exécution : rien n'est
/// alors conservé, mais rien n'est écrit à côté de l'exécutable non plus.
pub fn data_dir(app: &str) -> PathBuf {
    let dir = profile_dir_from(dirs::data_local_dir(), app).unwrap_or_else(|| run_temp_dir().join("data"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Supprime le dossier temporaire de l'exécution quand elle se termine (retour de
/// `main`). Au mieux : un échec de suppression est ignoré.
pub struct TempGuard {
    dir: PathBuf,
}

impl TempGuard {
    /// Nettoie d'abord les dossiers périmés, puis crée celui de l'exécution.
    pub fn new() -> Self {
        remove_stale(&std::env::temp_dir(), SystemTime::now());
        Self::in_dir(run_temp_dir())
    }

    /// Garde sur un dossier précis (utilisé aussi par les tests).
    pub fn in_dir(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Supprime, dans `parent`, les dossiers temporaires de l'installeur périmés
/// (restes d'une exécution interrompue). Renvoie le nombre de dossiers supprimés.
pub fn remove_stale(parent: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(parent) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_str().is_some_and(is_run_temp_name) {
            continue;
        }
        let stale = entry.metadata().and_then(|m| m.modified()).map(|m| is_stale(m, now)).unwrap_or(false);
        if stale && std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Anciennes versions rangeaient les téléchargements dans `<AppData>/rusty-suite/.tmp` :
/// ce dossier n'est plus utilisé, on le supprime (au mieux) puis, s'il est vide, son parent.
pub fn remove_legacy_downloads() {
    if let Some(base) = dirs::data_dir().map(|d| d.join(SUITE_DIR)) {
        let _ = std::fs::remove_dir_all(base.join(".tmp"));
        let _ = std::fs::remove_dir(&base);
    }
}

/// Ancien dossier de données à côté de l'exécutable, s'il existe.
pub fn legacy_dir(app: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join(format!("{app}{LEGACY_DIR_SUFFIX}"));
    dir.is_dir().then_some(dir)
}

/// Migre l'ancien dossier `<app>-data` vers `target` puis le supprime : réglages, langues
/// et journal sont conservés (sans écraser l'existant) ; `update/` est abandonné.
pub fn migrate_legacy(legacy: &Path, target: &Path) {
    let _ = std::fs::create_dir_all(target);
    if let Ok(entries) = std::fs::read_dir(legacy) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == LEGACY_SKIPPED {
                continue;
            }
            let dest = target.join(&name);
            if dest.exists() {
                continue;
            }
            // `rename` échoue d'un disque à l'autre : on retombe sur une copie.
            if std::fs::rename(entry.path(), &dest).is_err() {
                let _ = copy_recursive(&entry.path(), &dest);
            }
        }
    }
    // Si la suppression échoue (dossier verrouillé), l'essai se répétera au prochain démarrage.
    let _ = std::fs::remove_dir_all(legacy);
}

fn copy_recursive(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("si_storage_test_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn profile_dir_is_under_suite_folder() {
        let p = profile_dir_from(Some(PathBuf::from("base")), "suite_install").unwrap();
        assert_eq!(p, PathBuf::from("base").join("rusty-suite").join("suite_install"));
        assert!(profile_dir_from(None, "x").is_none());
    }

    #[test]
    fn temp_names_are_recognised() {
        assert_eq!(temp_dir_name(42), "rusty-suite-install-42");
        assert!(is_run_temp_name("rusty-suite-install-42"));
        assert!(!is_run_temp_name("rusty-suite-install-"));
        assert!(!is_run_temp_name("rusty-suite-install-abc"));
        assert!(!is_run_temp_name("autre-dossier"));
    }

    #[test]
    fn staleness_follows_age() {
        let now = SystemTime::now();
        assert!(!is_stale(now, now));
        assert!(is_stale(now - STALE_AFTER - Duration::from_secs(1), now));
        // Date de modification dans le futur : on ne supprime pas.
        assert!(!is_stale(now + Duration::from_secs(60), now));
    }

    #[test]
    fn guard_removes_its_dir_on_drop() {
        let base = scratch("guard");
        let dir = base.join("run");
        {
            let g = TempGuard::in_dir(dir.clone());
            std::fs::write(g.path().join("a.bin"), b"x").unwrap();
            assert!(dir.exists());
        }
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn stale_cleanup_only_touches_old_installer_dirs() {
        let base = scratch("stale");
        let old = base.join(temp_dir_name(1));
        let other = base.join("autre");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        // « Maintenant » simulé loin dans le futur : le dossier devient périmé.
        let future = SystemTime::now() + STALE_AFTER + Duration::from_secs(10);
        assert_eq!(remove_stale(&base, SystemTime::now()), 0);
        assert!(old.exists());
        assert_eq!(remove_stale(&base, future), 1);
        assert!(!old.exists());
        assert!(other.exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn legacy_migration_keeps_settings_and_drops_update() {
        let base = scratch("migrate");
        let legacy = base.join("suite_install-data");
        let target = base.join("profil");
        std::fs::create_dir_all(legacy.join("lang")).unwrap();
        std::fs::create_dir_all(legacy.join("update")).unwrap();
        std::fs::write(legacy.join("settings.toml"), b"language = \"FR_fr\"").unwrap();
        std::fs::write(legacy.join("lang").join("FR_fr.toml"), b"k = 1").unwrap();
        std::fs::write(legacy.join("update").join("pending.toml"), b"x").unwrap();
        migrate_legacy(&legacy, &target);
        assert!(!legacy.exists());
        assert!(target.join("settings.toml").exists());
        assert!(target.join("lang").join("FR_fr.toml").exists());
        assert!(!target.join("update").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn legacy_migration_does_not_overwrite_existing() {
        let base = scratch("keep");
        let legacy = base.join("old");
        let target = base.join("new");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(legacy.join("settings.toml"), b"old").unwrap();
        std::fs::write(target.join("settings.toml"), b"new").unwrap();
        migrate_legacy(&legacy, &target);
        assert_eq!(std::fs::read_to_string(target.join("settings.toml")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(base);
    }
}
