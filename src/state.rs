use crate::github::{GithubRelease, GithubRepo};

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Loading,
    LanguageSelect,
    Eula,
    ProgramList,
    Installing,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListMode {
    Install,
    Uninstall,
}

#[derive(Debug, Clone)]
pub struct ProgramEntry {
    pub repo: GithubRepo,
    pub release: Option<GithubRelease>,
    pub languages: Vec<String>,
    /// "langue" or "lang" — whichever folder was found in the repo
    pub lang_folder: String,
    pub selected: bool,
    /// true when a published release with a downloadable Windows binary was verified
    pub installable: bool,
    pub installed_version: Option<String>,
    pub needs_update: bool,
}

impl ProgramEntry {
    pub fn is_installed(&self) -> bool {
        self.installed_version.is_some()
    }
}

/// Numéros d'une version « v1.2.3 » (suffixe « -beta » ignoré) ; None si illisible.
fn version_numbers(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    core.split('.').map(|n| n.parse().ok()).collect()
}

/// true si la version publiée est plus récente que la version installée. Une version
/// installée plus récente (préversion, compilation locale) n'est pas une mise à jour ;
/// si l'une des deux est illisible, toute différence compte comme une mise à jour.
pub fn is_newer(available: &str, installed: &str) -> bool {
    match (version_numbers(available), version_numbers(installed)) {
        (Some(mut a), Some(mut i)) => {
            let n = a.len().max(i.len());
            a.resize(n, 0);
            i.resize(n, 0);
            a > i
        }
        _ => available.trim() != installed.trim(),
    }
}

/// Sélection proposée à l'ouverture de la liste : seulement les programmes à mettre à
/// jour (les autres s'activent à la demande). Premier passage, rien d'installé : tous
/// les programmes installables sont proposés.
pub fn default_selection(programs: &mut [ProgramEntry]) {
    let first_install = !programs.iter().any(ProgramEntry::is_installed);
    for p in programs.iter_mut() {
        p.selected = p.installable && (p.needs_update || (first_install && !p.is_installed()));
    }
}

/// Raccourcis d'un programme déjà installé, lors de sa mise à jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ShortcutMode {
    /// Mettre à jour les raccourcis existants là où ils se trouvent (même déplacés ou
    /// renommés), sans en créer.
    #[default]
    UpdateExisting,
    /// Créer seulement ceux qui manquent (bureau / menu Démarrer cochés), sans doublon.
    AddMissing,
    /// Recréer sur le bureau et dans le menu Démarrer (cases cochées), même s'il en
    /// existe ailleurs.
    Recreate,
    /// Ne pas toucher aux raccourcis.
    Leave,
}

impl ShortcutMode {
    pub const ALL: [ShortcutMode; 4] = [ShortcutMode::UpdateExisting, ShortcutMode::AddMissing, ShortcutMode::Recreate, ShortcutMode::Leave];
}

#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub desktop_shortcut: bool,
    pub quicklaunch_shortcut: bool,
    pub selected_language: String,
    /// Raccourcis des programmes déjà installés (mise à jour).
    pub shortcut_mode: ShortcutMode,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            desktop_shortcut: true,
            quicklaunch_shortcut: false,
            selected_language: "EN_en.default.toml".to_string(),
            shortcut_mode: ShortcutMode::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InstallLogEntry {
    pub app: String,
    pub status: InstallStatus,
    pub actions: Vec<String>,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum InstallStatus {
    Pending,
    Downloading(String),
    Installing(String),
    Done(String),
    Error(String),
}

pub struct AppState {
    pub screen: Screen,
    pub list_mode: ListMode,
    pub eula_accepted: bool,
    pub programs: Vec<ProgramEntry>,
    pub common_languages: Vec<String>,
    pub install_options: InstallOptions,
    pub loading_error: Option<String>,
    /// true when the active operation is an uninstall (vs install)
    pub is_uninstall: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            screen: Screen::Loading,
            list_mode: ListMode::Install,
            eula_accepted: false,
            programs: Vec::new(),
            common_languages: Vec::new(),
            install_options: InstallOptions::default(),
            loading_error: None,
            is_uninstall: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::GithubRepo;

    fn entry(installable: bool, installed: Option<&str>, needs_update: bool) -> ProgramEntry {
        ProgramEntry {
            repo: GithubRepo { name: "p".into(), description: None, default_branch: "main".into() },
            release: None,
            languages: Vec::new(),
            lang_folder: "lang".into(),
            selected: false,
            installable,
            installed_version: installed.map(str::to_owned),
            needs_update,
        }
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("v0.10.0", "v0.9.3"));
        assert!(is_newer("v0.7.1", "0.7.0"));
        assert!(is_newer("v1.0", "v0.9.9"));
        assert!(!is_newer("v0.7.0", "v0.7.0"));
        assert!(!is_newer("v0.7.0", "v0.8.0"), "version installée plus récente");
        assert!(!is_newer("v1.2.0", "v1.2"));
        assert!(is_newer("nightly", "v1.0.0"), "illisible et différent");
    }

    #[test]
    fn only_updates_are_preselected() {
        let mut p = vec![entry(true, Some("v1"), true), entry(true, Some("v2"), false), entry(true, None, false), entry(false, Some("v1"), false)];
        default_selection(&mut p);
        assert_eq!(p.iter().map(|e| e.selected).collect::<Vec<_>>(), vec![true, false, false, false]);
    }

    #[test]
    fn first_install_preselects_everything_installable() {
        let mut p = vec![entry(true, None, false), entry(false, None, false), entry(true, None, false)];
        default_selection(&mut p);
        assert_eq!(p.iter().map(|e| e.selected).collect::<Vec<_>>(), vec![true, false, true]);
    }
}
