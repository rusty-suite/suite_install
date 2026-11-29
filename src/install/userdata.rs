//! Données de l'utilisateur laissées par un programme (réglages, coffres, historique…) et
//! leur suppression facultative à la désinstallation.
//!
//! Principes :
//! - on ne supprime que des dossiers que l'on sait nommer (table `SPECS` + emplacements de la
//!   charte), jamais autre chose ;
//! - chaque dossier est vérifié avant tout accès : il doit rester sous sa racine, ne pas être
//!   un lien symbolique ou une jonction, et son chemin réel doit rester sous la racine réelle ;
//! - le choix par défaut est de CONSERVER les données ;
//! - la suppression passe par la corbeille quand c'est possible, sinon elle est définitive.

use std::path::{Path, PathBuf};

/// Fichiers/dossiers du profil écrits par l'installeur lui-même (pas des données utilisateur).
const INSTALLER_OWNED: &[&str] = &["install.json", "lang"];

/// Nom du dossier racine des profils (`<profil>/rusty-suite/<programme>`).
const SUITE_DIR: &str = "rusty-suite";

/// Suffixe du dossier de données portable à côté de l'exécutable (charte : `<nom>-data`).
const PORTABLE_SUFFIX: &str = "-data";

/// Précision affichée avec les données d'un programme (clé de langue côté interface).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataNote {
    /// Coffre chiffré, profils SSH, known_hosts et historique.
    SshVault,
}

/// Spécificités d'un programme. Pour en ajouter un : une ligne dans `SPECS`
/// (anciens noms de dossiers inclus, sans suffixe `-data`).
pub struct AppDataSpec {
    pub app: &'static str,
    /// Anciens noms utilisés avant la charte : cherchés comme `<nom>-data` à côté de
    /// l'exécutable et comme `<nom>` dans les dossiers de profil.
    pub legacy_names: &'static [&'static str],
    pub note: Option<DataNote>,
}

pub const SPECS: &[AppDataSpec] = &[
    AppDataSpec { app: "rusty_bssh", legacy_names: &["better_ssh", "betterssh"], note: Some(DataNote::SshVault) },
    AppDataSpec { app: "rusty_hcheck", legacy_names: &["hash_checker"], note: None },
];

/// Un dossier de données trouvé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataItem {
    pub path: PathBuf,
    pub size: u64,
}

/// Données d'un programme, prêtes à être présentées à l'utilisateur.
#[derive(Debug, Clone)]
pub struct UserData {
    pub app: String,
    pub note: Option<DataNote>,
    pub items: Vec<DataItem>,
}

impl UserData {
    pub fn total_size(&self) -> u64 {
        self.items.iter().map(|i| i.size).sum()
    }
}

/// Ce que l'utilisateur décide de faire des données. Le défaut est de les conserver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataChoice {
    #[default]
    Keep,
    Delete,
}

/// Noms à chercher pour un programme : le sien puis ses anciens noms.
fn names_for(app: &str) -> Vec<String> {
    let mut names = vec![app.to_string()];
    if let Some(spec) = SPECS.iter().find(|s| s.app == app) {
        names.extend(spec.legacy_names.iter().map(|s| s.to_string()));
    }
    names
}

/// Racines de profil de l'utilisateur (sans doublon : sous Windows, config = données itinérantes).
fn profile_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for base in [dirs::data_local_dir(), dirs::data_dir(), dirs::config_dir()].into_iter().flatten() {
        let root = base.join(SUITE_DIR);
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    roots
}

/// Cherche les données d'un programme aux emplacements habituels.
pub fn detect_for_app(app: &str, install_dir: &Path) -> UserData {
    let items = detect(&names_for(app), install_dir, &profile_roots());
    UserData { app: app.to_string(), note: SPECS.iter().find(|s| s.app == app).and_then(|s| s.note), items }
}

/// Détection pure, testable sur un arbre temporaire : `<install_dir>/<nom>-data` puis
/// `<racine>/<nom>` pour chaque racine de profil. Seuls les dossiers sûrs et non vides
/// (hors fichiers de l'installeur) sont renvoyés.
pub fn detect(names: &[String], install_dir: &Path, profile_roots: &[PathBuf]) -> Vec<DataItem> {
    let mut candidates: Vec<(PathBuf, &Path)> = Vec::new();
    for name in names {
        candidates.push((install_dir.join(format!("{name}{PORTABLE_SUFFIX}")), install_dir));
        for root in profile_roots {
            candidates.push((root.join(name), root));
        }
    }
    let mut items: Vec<DataItem> = Vec::new();
    for (path, root) in candidates {
        if items.iter().any(|i| i.path == path) {
            continue;
        }
        if !is_safe_dir(root, &path) {
            continue;
        }
        let size = dir_size_excluding(&path, INSTALLER_OWNED);
        // Un dossier qui ne contient que des fichiers de l'installeur n'est pas « des données ».
        if has_user_content(&path) {
            items.push(DataItem { path, size });
        }
    }
    items
}

/// Un dossier est sûr s'il est directement sous `root`, existe, n'est pas un lien
/// symbolique/une jonction et si son chemin réel reste sous le chemin réel de `root`.
pub fn is_safe_dir(root: &Path, path: &Path) -> bool {
    // Pas de remontée (`..`) et le dossier est un enfant direct de la racine.
    if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) || path.parent() != Some(root) {
        return false;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else { return false };
    // `is_symlink` couvre aussi les jonctions Windows (points de montage).
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return false;
    }
    match (std::fs::canonicalize(root), std::fs::canonicalize(path)) {
        (Ok(r), Ok(p)) => p.starts_with(&r) && p != r,
        _ => false,
    }
}

fn is_installer_owned(name: &std::ffi::OsStr) -> bool {
    INSTALLER_OWNED.iter().any(|o| name == std::ffi::OsStr::new(o))
}

/// Vrai si le dossier contient autre chose que les fichiers de l'installeur.
fn has_user_content(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| !is_installer_owned(&e.file_name()))).unwrap_or(false)
}

/// Taille totale d'un dossier sans suivre les liens, en ignorant les entrées de premier
/// niveau données par `skip`.
fn dir_size_excluding(dir: &Path, skip: &[&str]) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .filter(|e| !skip.iter().any(|s| e.file_name() == std::ffi::OsStr::new(s)))
        .map(|e| entry_size(&e.path()))
        .sum()
}

fn entry_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if meta.file_type().is_symlink() {
        0
    } else if meta.is_dir() {
        dir_size_excluding(path, &[])
    } else {
        meta.len()
    }
}

// ── Suppression ───────────────────────────────────────────────────────────────

/// Comment un dossier a été supprimé (pour le journal).
#[derive(Debug, PartialEq, Eq)]
pub enum Removed {
    Trash,
    Permanent,
}

/// Supprime un dossier de données déjà validé par `detect` : corbeille si possible, sinon
/// suppression définitive. La sûreté est revérifiée juste avant d'agir.
pub fn remove_item(root: &Path, item: &DataItem) -> std::io::Result<Removed> {
    if !is_safe_dir(root, &item.path) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "chemin refusé (hors racine ou lien)"));
    }
    if trash::delete(&item.path).is_ok() {
        return Ok(Removed::Trash);
    }
    std::fs::remove_dir_all(&item.path)?;
    Ok(Removed::Permanent)
}

/// Racine qui contient `path` parmi celles connues (dossier d'installation et profils).
pub fn root_of(path: &Path, install_dir: &Path) -> Option<PathBuf> {
    std::iter::once(install_dir.to_path_buf())
        .chain(profile_roots())
        .find(|r| path.parent() == Some(r.as_path()))
}

/// Supprime le contenu d'un dossier d'installation en gardant les entrées de `keep`
/// (données conservées à côté de l'exécutable). Ne suit jamais les liens.
pub fn remove_dir_except(dir: &Path, keep: &[PathBuf]) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if keep.contains(&path) {
            continue;
        }
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.is_dir() && !meta.file_type().is_symlink() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))?;
        }
    }
    Ok(())
}

/// Supprime les fichiers de l'installeur d'un dossier de profil et le dossier s'il est vide
/// (cas « conserver » : les données de l'utilisateur restent).
pub fn clean_installer_files(dir: &Path) {
    for name in INSTALLER_OWNED {
        let p = dir.join(name);
        if p.is_dir() {
            let _ = std::fs::remove_dir_all(&p);
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
    // Échoue (et c'est voulu) s'il reste des données.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (PathBuf, PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("suite_install_ud_{}_{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')', ' '], ""));
        let _ = std::fs::remove_dir_all(&base);
        let install = base.join("install");
        let profile = base.join("profile").join(SUITE_DIR);
        std::fs::create_dir_all(&install).unwrap();
        std::fs::create_dir_all(&profile).unwrap();
        (base, install, profile)
    }

    #[test]
    fn default_choice_is_keep() {
        assert_eq!(DataChoice::default(), DataChoice::Keep);
    }

    #[test]
    fn finds_portable_profile_and_legacy_data_with_sizes() {
        let (base, install, profile) = tree();
        std::fs::create_dir_all(install.join("rusty_bssh-data")).unwrap();
        std::fs::write(install.join("rusty_bssh-data").join("vault.bin"), vec![0u8; 100]).unwrap();
        std::fs::create_dir_all(install.join("better_ssh-data")).unwrap();
        std::fs::write(install.join("better_ssh-data").join("old.toml"), vec![0u8; 20]).unwrap();
        std::fs::create_dir_all(profile.join("betterssh")).unwrap();
        std::fs::write(profile.join("betterssh").join("known_hosts"), vec![0u8; 5]).unwrap();
        // Dossier du programme avec seulement les fichiers de l'installeur : ignoré.
        std::fs::create_dir_all(profile.join("rusty_bssh").join("lang")).unwrap();
        std::fs::write(profile.join("rusty_bssh").join("install.json"), "{}").unwrap();

        let found = detect(&names_for("rusty_bssh"), &install, &[profile.clone()]);
        let paths: Vec<_> = found.iter().map(|i| i.path.clone()).collect();
        assert_eq!(found.len(), 3, "{paths:?}");
        assert_eq!(found.iter().map(|i| i.size).sum::<u64>(), 125);
        assert!(!paths.contains(&profile.join("rusty_bssh")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn nothing_found_in_empty_tree() {
        let (base, install, profile) = tree();
        assert!(detect(&names_for("rusty_qr"), &install, &[profile]).is_empty());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn unsafe_paths_are_refused() {
        let (base, install, _) = tree();
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        // Remontée hors de la racine et enfant non direct.
        assert!(!is_safe_dir(&install, &install.join("..").join("outside")));
        assert!(!is_safe_dir(&install, &outside));
        // La racine elle-même et un chemin inexistant ne sont pas valides.
        assert!(!is_safe_dir(&install, &install));
        assert!(!is_safe_dir(&install, &install.join("absent")));
        // Un fichier n'est pas un dossier de données.
        std::fs::write(install.join("f-data"), "x").unwrap();
        assert!(!is_safe_dir(&install, &install.join("f-data")));
        std::fs::create_dir_all(install.join("ok-data")).unwrap();
        assert!(is_safe_dir(&install, &install.join("ok-data")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn links_escaping_the_root_are_refused() {
        let (base, install, _) = tree();
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("precious.txt"), "x").unwrap();
        let link = install.join("rusty_qr-data");
        // Lien symbolique, ou jonction Windows (ne demande pas de privilège).
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&outside, &link).is_ok();
        #[cfg(windows)]
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"]).arg(&link).arg(&outside)
            .stdout(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if made {
            assert!(!is_safe_dir(&install, &link), "le lien doit être refusé");
            assert!(detect(&names_for("rusty_qr"), &install, &[]).is_empty());
            let err = remove_item(&install, &DataItem { path: link.clone(), size: 0 });
            assert!(err.is_err());
            assert!(outside.join("precious.txt").exists(), "la cible du lien ne doit pas être touchée");
            // Nettoyage du lien sans suivre sa cible.
            #[cfg(windows)]
            let _ = std::fs::remove_dir(&link);
            #[cfg(unix)]
            let _ = std::fs::remove_file(&link);
        }
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn keep_mode_removes_everything_but_the_kept_data() {
        let (base, install, _) = tree();
        std::fs::write(install.join("app.exe"), "x").unwrap();
        std::fs::create_dir_all(install.join("sub")).unwrap();
        std::fs::write(install.join("sub").join("a"), "x").unwrap();
        let data = install.join("app-data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("vault"), "secret").unwrap();
        remove_dir_except(&install, &[data.clone()]).unwrap();
        assert!(data.join("vault").exists());
        assert!(!install.join("app.exe").exists());
        assert!(!install.join("sub").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn clean_installer_files_keeps_user_data_but_drops_empty_dir() {
        let (base, _, profile) = tree();
        let with_data = profile.join("a");
        std::fs::create_dir_all(with_data.join("lang")).unwrap();
        std::fs::write(with_data.join("install.json"), "{}").unwrap();
        std::fs::write(with_data.join("settings.toml"), "x").unwrap();
        clean_installer_files(&with_data);
        assert!(with_data.join("settings.toml").exists());
        assert!(!with_data.join("install.json").exists() && !with_data.join("lang").exists());
        let only_installer = profile.join("b");
        std::fs::create_dir_all(&only_installer).unwrap();
        std::fs::write(only_installer.join("install.json"), "{}").unwrap();
        clean_installer_files(&only_installer);
        assert!(!only_installer.exists());
        let _ = std::fs::remove_dir_all(base);
    }
}
