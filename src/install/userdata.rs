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

/// Importance d'une donnée à la désinstallation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Importance {
    /// Secrets, profils, certificats, comptes… : difficile ou impossible à recréer (avertissement).
    Important,
    /// Réglages et historique : listés dans le dialogue, mais faciles à refaire.
    Minor,
    /// Journaux, caches, sauvegardes de mise à jour, outils téléchargés : supprimés avec le
    /// programme sans rien demander.
    Disposable,
}

/// Nature d'une donnée (clé de langue côté interface : voir `screens::data_dialog`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataKind {
    SshVault,
    SshProfiles,
    SshHostKeys,
    /// Mots de passe enregistrés sans mot de passe maître (protégés par le système).
    SavedPasswords,
    SigningVaults,
    AuditLog,
    ShareConfig,
    ShareTrash,
    NetProfiles,
    QrLibrary,
    QrStyles,
    HashProfiles,
    /// Projets de signatures e-mail (rusty_signature : dossiers `.rssig`).
    SignatureProjects,
    Settings,
    History,
    Logs,
    UpdateBackups,
    Cache,
    Tools,
    /// Entrée inconnue : jamais supprimée sans demander (prudence).
    Other,
}

impl DataKind {
    pub fn importance(self) -> Importance {
        use DataKind::*;
        match self {
            SshVault | SshProfiles | SshHostKeys | SavedPasswords | SigningVaults | AuditLog | ShareConfig | ShareTrash | NetProfiles | QrLibrary | QrStyles
            | HashProfiles | SignatureProjects | Other => Importance::Important,
            Settings | History => Importance::Minor,
            Logs | UpdateBackups | Cache | Tools => Importance::Disposable,
        }
    }
}

/// Façon de reconnaître une entrée de premier niveau d'un dossier de données.
#[derive(Debug, Clone, Copy)]
pub enum Match {
    /// Nom exact (insensible à la casse).
    Name(&'static str),
    /// Extension (sans point, insensible à la casse).
    Ext(&'static str),
    /// Début du nom (le nom exact du fichier n'est pas figé côté programme).
    Prefix(&'static str),
}

/// Règle de classement : motif -> nature de la donnée.
pub struct Rule {
    pub pattern: Match,
    pub kind: DataKind,
}

const fn name(n: &'static str, kind: DataKind) -> Rule {
    Rule { pattern: Match::Name(n), kind }
}
const fn ext(e: &'static str, kind: DataKind) -> Rule {
    Rule { pattern: Match::Ext(e), kind }
}

/// Règles communes à tous les programmes (fichiers écrits par `rusty_core`), appliquées
/// APRÈS les règles propres au programme (qui ont priorité : ex. le journal d'audit de
/// rusty_seal est un `.log` mais n'est pas jetable).
const COMMON_RULES: &[Rule] = &[
    name("settings.toml", DataKind::Settings),
    name("lang_chosen.txt", DataKind::Settings),
    ext("log", DataKind::Logs),
    name("update", DataKind::UpdateBackups),
    name("cache", DataKind::Cache),
    name("tmp", DataKind::Cache),
];

/// Spécificités d'un programme. Pour en ajouter un : une ligne dans `SPECS`
/// (anciens noms de dossiers inclus, sans suffixe `-data`).
pub struct AppDataSpec {
    pub app: &'static str,
    /// Anciens noms utilisés avant la charte : cherchés comme `<nom>-data` à côté de
    /// l'exécutable et comme `<nom>` dans les dossiers de profil.
    pub legacy_names: &'static [&'static str],
    /// Règles propres au programme (le reste : `COMMON_RULES`, sinon `DataKind::Other`).
    pub rules: &'static [Rule],
}

pub const SPECS: &[AppDataSpec] = &[
    AppDataSpec {
        app: "rusty_bssh",
        legacy_names: &["better_ssh", "betterssh"],
        rules: &[
            name("vault.toml", DataKind::SshVault),
            name("profiles.toml", DataKind::SshProfiles),
            name("known_hosts", DataKind::SshHostKeys),
            // Profil non verrouillé : clé locale (protégée par DPAPI sous Windows) qui ouvre le
            // coffre sans mot de passe maître. La perdre rend les mots de passe illisibles.
            Rule { pattern: Match::Name("local.key"), kind: DataKind::SavedPasswords },
            Rule { pattern: Match::Prefix("secret"), kind: DataKind::SavedPasswords },
            name("config.toml", DataKind::Settings),
            name("history", DataKind::History),
        ],
    },
    AppDataSpec {
        app: "rusty_hcheck",
        legacy_names: &["hash_checker"],
        rules: &[name("profiles.toml", DataKind::HashProfiles)],
    },
    AppDataSpec {
        app: "rusty_seal",
        legacy_names: &[],
        rules: &[ext("rsvc", DataKind::SigningVaults), name("vaults.json", DataKind::SigningVaults), name("audit.log", DataKind::AuditLog)],
    },
    AppDataSpec {
        app: "rusty_share",
        legacy_names: &[],
        rules: &[name("share.toml", DataKind::ShareConfig), name("trash", DataKind::ShareTrash)],
    },
    AppDataSpec { app: "rusty_smart", legacy_names: &[], rules: &[name("bin", DataKind::Tools)] },
    AppDataSpec { app: "rusty_pst", legacy_names: &[], rules: &[] },
    AppDataSpec { app: "rusty_netmac", legacy_names: &[], rules: &[] },
    AppDataSpec { app: "rusty_netprofile", legacy_names: &[], rules: &[name("profiles", DataKind::NetProfiles)] },
    // Bibliothèque PDFium extraite au premier lancement : se recrée toute seule.
    AppDataSpec { app: "rusty_pdf", legacy_names: &[], rules: &[name("pdfium", DataKind::Tools)] },
    // Modèles d'IA, bibliothèques FFmpeg et moteur carte graphique (ONNX Runtime),
    // téléchargés sur demande : se retéléchargent au besoin.
    AppDataSpec {
        app: "rusty_photo",
        legacy_names: &[],
        rules: &[
            name("models", DataKind::Tools),
            Rule { pattern: Match::Prefix("ffmpeg-"), kind: DataKind::Tools },
            Rule { pattern: Match::Prefix("onnxruntime-"), kind: DataKind::Tools },
        ],
    },
    // Concepteur d'interfaces : seulement ses réglages (les projets sont où l'on choisit).
    AppDataSpec { app: "rusty_mockup", legacy_names: &[], rules: &[] },
    // Modèles d'exemple relus depuis le dépôt : se recréent tout seuls.
    AppDataSpec { app: "rusty_checklist", legacy_names: &[], rules: &[name("templates", DataKind::Cache)] },
    // Projets de signatures (le projet par défaut et ceux créés dans le dossier de données) ;
    // l'aperçu ouvert dans le navigateur se recrée.
    AppDataSpec { app: "rusty_signature", legacy_names: &[], rules: &[ext("rssig", DataKind::SignatureProjects), name("apercu.html", DataKind::Cache)] },
    AppDataSpec {
        app: "rusty_qr",
        legacy_names: &[],
        rules: &[
            name("library.json", DataKind::QrLibrary),
            name("profiles.json", DataKind::QrStyles),
            name("logo_cache", DataKind::Cache),
        ],
    },
];

fn matches(m: Match, file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    match m {
        Match::Name(n) => lower == n,
        Match::Prefix(p) => lower.starts_with(p),
        Match::Ext(e) => Path::new(&lower).extension().is_some_and(|x| x == e),
    }
}

/// Nature d'une entrée de premier niveau d'un dossier de données du programme `app`.
pub fn classify(app: &str, file_name: &str) -> DataKind {
    let specific = SPECS.iter().find(|s| s.app == app).map(|s| s.rules).unwrap_or(&[]);
    specific
        .iter()
        .chain(COMMON_RULES)
        .find(|r| matches(r.pattern, file_name))
        .map(|r| r.kind)
        .unwrap_or(DataKind::Other)
}

/// Une entrée de premier niveau d'un dossier de données, classée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataEntry {
    pub name: String,
    pub kind: DataKind,
    pub size: u64,
}

/// Un dossier de données trouvé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataItem {
    pub path: PathBuf,
    pub size: u64,
    /// Contenu classé (hors fichiers de l'installeur).
    pub entries: Vec<DataEntry>,
}

/// Données d'un programme, prêtes à être présentées à l'utilisateur.
#[derive(Debug, Clone)]
pub struct UserData {
    pub app: String,
    pub items: Vec<DataItem>,
}

impl UserData {
    /// Entrées à présenter à l'utilisateur (tout sauf le jetable), importantes en premier.
    pub fn kept_candidates(&self) -> Vec<&DataEntry> {
        let mut v: Vec<&DataEntry> = self.items.iter().flat_map(|i| &i.entries).filter(|e| e.kind.importance() != Importance::Disposable).collect();
        v.sort_by_key(|e| e.kind.importance() != Importance::Important);
        v
    }

    /// Vrai s'il y a quelque chose à demander (données importantes ou réglages).
    pub fn needs_question(&self) -> bool {
        !self.kept_candidates().is_empty()
    }

    #[cfg(test)]
    pub fn has_important(&self) -> bool {
        self.kept_candidates().iter().any(|e| e.kind.importance() == Importance::Important)
    }

    /// Taille de ce qui sera demandé (sans le jetable).
    pub fn question_size(&self) -> u64 {
        self.kept_candidates().iter().map(|e| e.size).sum()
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
    UserData { app: app.to_string(), items: detect(app, install_dir, &profile_roots()) }
}

/// Détection pure, testable sur un arbre temporaire : `<install_dir>/<nom>-data` puis
/// `<racine>/<nom>` pour chaque racine de profil. Seuls les dossiers sûrs et non vides
/// (hors fichiers de l'installeur) sont renvoyés.
pub fn detect(app: &str, install_dir: &Path, profile_roots: &[PathBuf]) -> Vec<DataItem> {
    let mut candidates: Vec<(PathBuf, &Path)> = Vec::new();
    for name in &names_for(app) {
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
        let entries = classify_entries(app, &path);
        // Un dossier qui ne contient que des fichiers de l'installeur n'est pas « des données ».
        if !entries.is_empty() {
            let size = entries.iter().map(|e| e.size).sum();
            items.push(DataItem { path, size, entries });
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

/// Entrées de premier niveau d'un dossier (hors fichiers de l'installeur), classées.
fn classify_entries(app: &str, dir: &Path) -> Vec<DataEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| !is_installer_owned(&e.file_name()))
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            DataEntry { kind: classify(app, &name), size: entry_size(&e.path()), name }
        })
        .collect()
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

/// Supprime les entrées jetables d'un dossier de données (journaux, caches, sauvegardes de
/// mise à jour…) en gardant le reste, puis le dossier s'il est vide. Le dossier doit avoir
/// été validé par `is_safe_dir` ; chaque entrée est un enfant direct, jamais un lien suivi.
/// Renvoie les chemins supprimés.
pub fn purge_disposable(root: &Path, item: &DataItem) -> std::io::Result<Vec<PathBuf>> {
    if !is_safe_dir(root, &item.path) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "chemin refusé (hors racine ou lien)"));
    }
    let mut removed = Vec::new();
    for e in item.entries.iter().filter(|e| e.kind.importance() == Importance::Disposable) {
        // Nom issu de `read_dir` : un seul composant, mais on le revérifie par prudence.
        if Path::new(&e.name).components().count() != 1 {
            continue;
        }
        let path = item.path.join(&e.name);
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() && !meta.file_type().is_symlink() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))?;
        }
        removed.push(path);
    }
    // Échoue (et c'est voulu) s'il reste des données ou des fichiers de l'installeur.
    let _ = std::fs::remove_dir(&item.path);
    Ok(removed)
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

        let found = detect("rusty_bssh", &install, &[profile.clone()]);
        let paths: Vec<_> = found.iter().map(|i| i.path.clone()).collect();
        assert_eq!(found.len(), 3, "{paths:?}");
        assert_eq!(found.iter().map(|i| i.size).sum::<u64>(), 125);
        assert!(!paths.contains(&profile.join("rusty_bssh")));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn nothing_found_in_empty_tree() {
        let (base, install, profile) = tree();
        assert!(detect("rusty_qr", &install, &[profile]).is_empty());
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
            assert!(detect("rusty_qr", &install, &[]).is_empty());
            let err = remove_item(&install, &DataItem { path: link.clone(), size: 0, entries: Vec::new() });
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

    /// Crée `dir/<fichier>` avec un contenu quelconque (dossiers intermédiaires inclus).
    fn put(dir: &Path, rel: &str, bytes: usize) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; bytes]).unwrap();
    }

    fn kinds(app: &str, files: &[&str]) -> Vec<DataKind> {
        files.iter().map(|f| classify(app, f)).collect()
    }

    #[test]
    fn bssh_vault_and_profiles_are_important_logs_disposable() {
        use DataKind::*;
        assert_eq!(
            kinds("rusty_bssh", &["vault.toml", "profiles.toml", "known_hosts", "secrets.bin", "local.key", "config.toml", "history", "rusty_bssh.log", "rusty_bssh.1.log", "update"]),
            vec![SshVault, SshProfiles, SshHostKeys, SavedPasswords, SavedPasswords, Settings, History, Logs, Logs, UpdateBackups]
        );
        assert_eq!(SshVault.importance(), Importance::Important);
        assert_eq!(SshProfiles.importance(), Importance::Important);
        assert_eq!(Logs.importance(), Importance::Disposable);
        assert_eq!(Settings.importance(), Importance::Minor);
    }

    #[test]
    fn every_app_has_a_spec_and_expected_classification() {
        use DataKind::*;
        // Chaque programme de la liste de l'installateur a ses règles (et rien de plus).
        for app in crate::github::KNOWN_REPOS {
            assert!(SPECS.iter().any(|s| s.app == *app), "règles manquantes : {app}");
        }
        assert_eq!(SPECS.len(), crate::github::KNOWN_REPOS.len());
        assert_eq!(kinds("rusty_seal", &["default.rsvc", "Perso.RSVC", "vaults.json", "audit.log", "rusty_seal.log"]), vec![SigningVaults, SigningVaults, SigningVaults, AuditLog, Logs]);
        assert_eq!(kinds("rusty_share", &["share.toml", "trash", "settings.toml", "share.log"]), vec![ShareConfig, ShareTrash, Settings, Logs]);
        assert_eq!(kinds("rusty_smart", &["bin", "settings.toml"]), vec![Tools, Settings]);
        assert_eq!(kinds("rusty_pst", &["settings.toml", "rusty_pst.log"]), vec![Settings, Logs]);
        assert_eq!(kinds("rusty_netmac", &["settings.toml", "update"]), vec![Settings, UpdateBackups]);
        assert_eq!(kinds("rusty_netprofile", &["profiles", "settings.toml"]), vec![NetProfiles, Settings]);
        assert_eq!(kinds("rusty_pdf", &["pdfium", "settings.toml"]), vec![Tools, Settings]);
        assert_eq!(kinds("rusty_qr", &["library.json", "profiles.json", "logo_cache", "lang_chosen.txt"]), vec![QrLibrary, QrStyles, Cache, Settings]);
        assert_eq!(kinds("rusty_hcheck", &["profiles.toml", "settings.toml"]), vec![HashProfiles, Settings]);
    }

    #[test]
    fn unknown_entries_are_never_treated_as_disposable() {
        assert_eq!(classify("rusty_qr", "mystere.dat"), DataKind::Other);
        assert_eq!(classify("rusty_signature", "signatures.rssig"), DataKind::SignatureProjects);
        assert_eq!(classify("rusty_signature", "apercu.html").importance(), Importance::Disposable);
        assert_eq!(classify("rusty_checklist", "templates"), DataKind::Cache);
        assert_eq!(classify("programme_inconnu", "settings.toml"), DataKind::Settings);
        assert_eq!(DataKind::Other.importance(), Importance::Important);
    }

    #[test]
    fn only_disposable_data_means_no_question() {
        let (base, install, profile) = tree();
        let dir = profile.join("rusty_bssh");
        put(&dir, "rusty_bssh.log", 10);
        put(&dir, "update/backup-0.1.0.bin", 50);
        put(&dir, "install.json", 2);
        let data = UserData { app: "rusty_bssh".into(), items: detect("rusty_bssh", &install, &[profile.clone()]) };
        assert_eq!(data.items.len(), 1);
        assert!(!data.needs_question() && !data.has_important());
        // Mode « conserver » : le jetable part, le dossier (avec install.json) est nettoyé ensuite.
        let removed = purge_disposable(&profile, &data.items[0]).unwrap();
        assert_eq!(removed.len(), 2);
        assert!(!dir.join("update").exists() && !dir.join("rusty_bssh.log").exists());
        clean_installer_files(&dir);
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn keep_mode_removes_disposable_and_keeps_important() {
        let (base, install, profile) = tree();
        let dir = profile.join("rusty_bssh");
        put(&dir, "vault.toml", 100);
        put(&dir, "profiles.toml", 40);
        put(&dir, "settings.toml", 5);
        put(&dir, "rusty_bssh.log", 10);
        put(&dir, "update/backup.bin", 50);
        let data = UserData { app: "rusty_bssh".into(), items: detect("rusty_bssh", &install, &[profile.clone()]) };
        assert!(data.needs_question() && data.has_important());
        assert_eq!(data.question_size(), 145);
        assert_eq!(data.kept_candidates()[0].kind.importance(), Importance::Important);
        assert_eq!(data.kept_candidates().last().unwrap().kind, DataKind::Settings);
        purge_disposable(&profile, &data.items[0]).unwrap();
        assert!(dir.join("vault.toml").exists() && dir.join("profiles.toml").exists() && dir.join("settings.toml").exists());
        assert!(!dir.join("rusty_bssh.log").exists() && !dir.join("update").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn legacy_names_are_classified_with_the_app_rules() {
        let (base, install, profile) = tree();
        put(&profile.join("betterssh"), "vault.toml", 7);
        put(&install.join("hash_checker-data"), "profiles.toml", 3);
        let ssh = detect("rusty_bssh", &install, &[profile.clone()]);
        assert_eq!(ssh.len(), 1);
        assert_eq!(ssh[0].entries[0].kind, DataKind::SshVault);
        let hc = detect("rusty_hcheck", &install, &[profile]);
        assert_eq!(hc[0].entries[0].kind, DataKind::HashProfiles);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn purge_refuses_unsafe_folders() {
        let (base, install, _) = tree();
        let item = DataItem { path: install.join("absent-data"), size: 0, entries: Vec::new() };
        assert!(purge_disposable(&install, &item).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
