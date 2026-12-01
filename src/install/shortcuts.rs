//! Raccourcis créés par l'installeur (bureau, menu Démarrer sous Windows) et rafraîchissement
//! de leur icône.
//!
//! Pourquoi : Windows garde en cache l'icône d'un raccourci. Après une mise à jour qui change
//! l'icône de l'exécutable, le raccourci continue d'afficher l'ancienne. On écrit donc
//! `IconLocation = "<exe>,0"` explicitement puis on prévient l'explorateur (`SHChangeNotify`).
//! Règle absolue : on ne touche qu'à un raccourci que l'installeur a pu créer (emplacement
//! et nom attendus ET cible = exécutable du programme) ; un raccourci de l'utilisateur qui
//! porte le même nom mais pointe ailleurs est laissé tel quel.

use anyhow::Result;
use std::path::{Path, PathBuf};

// ── Décision (logique pure, testée) ───────────────────────────────────────────

/// Ce que l'on fait d'un raccourci existant.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    /// Cible = exécutable du programme et icône à (re)écrire.
    Rewrite,
    /// Cible = exécutable du programme et icône déjà explicite : rien à écrire.
    UpToDate,
    /// Pas un raccourci de l'installeur (cible différente ou illisible) : on n'y touche pas.
    Skip,
}

/// Valeur d'icône attendue pour un exécutable : première icône de l'exe.
pub fn icon_location(exe: &Path) -> String {
    format!("{},0", exe.display())
}

/// Forme comparable d'un chemin : séparateurs unifiés, préfixe `\\?\` retiré, sans
/// séparateur final, en minuscules sous Windows (le système ignore la casse).
fn norm(p: &Path) -> String {
    let mut s = p.to_string_lossy().replace('/', "\\");
    if let Some(rest) = s.strip_prefix("\\\\?\\") {
        s = rest.to_string();
    }
    let s = s.trim_end_matches('\\').to_string();
    if cfg!(windows) { s.to_lowercase() } else { s.replace('\\', "/") }
}

/// Compare deux chemins comme le fait le système : insensible à la casse sous Windows.
fn same_path(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

/// Décide quoi faire d'un raccourci à partir de sa cible et de son icône actuelles.
pub fn decide(target: Option<&Path>, current_icon: &str, exe: &Path) -> Decision {
    match target {
        Some(t) if same_path(t, exe) => {
            if same_path(Path::new(current_icon.trim()), Path::new(&icon_location(exe))) {
                Decision::UpToDate
            } else {
                Decision::Rewrite
            }
        }
        _ => Decision::Skip,
    }
}

/// Lit la sortie « cible\nicône » de la sonde PowerShell.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_probe(output: &str) -> (Option<PathBuf>, String) {
    let mut lines = output.lines();
    let target = lines.next().map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
    let icon = lines.next().unwrap_or("").trim().to_string();
    (target, icon)
}

// ── Raccourcis existants, où qu'ils soient ────────────────────────────────────

/// Raccourci trouvé sur le disque : emplacement et cible.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub lnk: PathBuf,
    pub target: PathBuf,
}

/// Où le raccourci se trouve, pour ne pas en créer un second au même endroit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Desktop,
    StartMenu,
    Other,
}

/// Lit la sortie « raccourci<TAB>cible » du balayage PowerShell.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_scan(output: &str) -> Vec<Found> {
    output
        .lines()
        .filter_map(|l| {
            let (lnk, target) = l.split_once('\t')?;
            let target = target.trim();
            (!target.is_empty()).then(|| Found { lnk: PathBuf::from(lnk.trim()), target: PathBuf::from(target) })
        })
        .collect()
}

/// Raccourcis qui lancent `exe` (comparaison de chemins comme Windows). Le programme passe
/// par `for_app` (anciens emplacements compris) ; gardé pour les tests. Hors tests, un
/// avertissement « jamais utilisé » fait planter rustc 1.94 sous Linux.
#[cfg(test)]
pub fn for_exe(all: &[Found], exe: &Path) -> Vec<Found> {
    all.iter().filter(|f| same_path(&f.target, exe)).cloned().collect()
}

/// Lien d'un raccourci avec le programme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Lance l'exécutable installé.
    Current,
    /// Lance un ancien exécutable du programme (ancien emplacement ou ancien nom) qui
    /// n'existe plus ou se trouve dans le dossier d'installation de la suite : à faire
    /// pointer vers le nouvel exécutable, là où le raccourci se trouve.
    Stale,
}

/// Noms d'exécutable du programme : actuel et anciens (avant la charte).
fn exe_names(app: &str) -> Vec<String> {
    let mut v = vec![app.to_lowercase()];
    if let Some(spec) = crate::install::userdata::SPECS.iter().find(|s| s.app == app) {
        v.extend(spec.legacy_names.iter().map(|n| n.to_lowercase()));
    }
    v
}

/// Dossier qui contient les programmes installés par la suite (`…\Programs\rusty-suite`).
fn suite_root() -> PathBuf {
    let any = crate::install::paths::program_files_dir("x");
    any.parent().map(Path::to_path_buf).unwrap_or(any)
}

/// Ce raccourci est-il celui du programme `app` (exécutable `exe`) ? `exists` dit si un
/// fichier existe (injecté pour les tests).
pub fn classify(target: &Path, app: &str, exe: &Path, suite: &Path, exists: impl Fn(&Path) -> bool) -> Option<Link> {
    if same_path(target, exe) {
        return Some(Link::Current);
    }
    let stem = target.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let ext_ok = target.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(!cfg!(windows));
    if !ext_ok || !exe_names(app).contains(&stem) {
        return None;
    }
    // Même nom d'exécutable : ancien raccourci du programme s'il ne mène plus nulle part, ou
    // s'il vise un autre dossier de la suite (ancienne installation, ancien nom). Une autre
    // copie qui existe ailleurs (version portable gardée par l'utilisateur) n'est pas touchée.
    let in_suite = norm(target).starts_with(&(norm(suite) + if cfg!(windows) { "\\" } else { "/" }));
    (!exists(target) || in_suite).then_some(Link::Stale)
}

/// Raccourcis du programme, actuels et anciens.
pub fn for_app(all: &[Found], app: &str, exe: &Path) -> Vec<(Found, Link)> {
    let suite = suite_root();
    all.iter().filter_map(|f| classify(&f.target, app, exe, &suite, |p| p.exists()).map(|l| (f.clone(), l))).collect()
}

/// Dossier d'un raccourci : bureau (et ses sous-dossiers), menu Démarrer, ou autre
/// (barre des tâches, dossier personnel).
pub fn place_of(lnk: &Path, desktops: &[PathBuf], start_menus: &[PathBuf]) -> Place {
    let sep = if cfg!(windows) { "\\" } else { "/" };
    let under = |roots: &[PathBuf]| roots.iter().any(|r| norm(lnk).starts_with(&(norm(r) + sep)));
    if under(desktops) {
        Place::Desktop
    } else if under(start_menus) {
        Place::StartMenu
    } else {
        Place::Other
    }
}

/// Raccourcis déjà présents : (bureau, menu Démarrer). Un raccourci rangé ailleurs
/// (dossier personnel, barre des tâches…) compte pour le bureau : l'utilisateur l'a
/// déplacé exprès, on n'en recrée pas un sur le bureau.
pub fn existing_places(found: &[(Found, Link)], desktops: &[PathBuf], start_menus: &[PathBuf]) -> (bool, bool) {
    let places: Vec<Place> = found.iter().map(|(f, _)| place_of(&f.lnk, desktops, start_menus)).collect();
    (places.iter().any(|p| *p != Place::StartMenu), places.contains(&Place::StartMenu))
}

/// Tous les raccourcis `.lnk` des bureaux (utilisateur, public, OneDrive), des menus
/// Démarrer (utilisateur et commun), de la barre des tâches et du lancement rapide,
/// sous-dossiers compris, avec leur cible. Un seul appel PowerShell pour tous les programmes.
pub fn scan() -> Vec<Found> {
    #[cfg(windows)]
    {
        let script = r#"
$ws = New-Object -ComObject WScript.Shell
$roots = @(
  [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('CommonDesktopDirectory'),
  (Join-Path $env:USERPROFILE 'Desktop'), $(if ($env:OneDrive) { Join-Path $env:OneDrive 'Desktop' }),
  [Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('CommonPrograms'),
  (Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch')
) | Where-Object { $_ } | Sort-Object -Unique
$seen = @{}
foreach ($r in $roots) {
  if (-not (Test-Path -LiteralPath $r)) { continue }
  Get-ChildItem -LiteralPath $r -Filter *.lnk -Recurse -Depth 6 -File -ErrorAction SilentlyContinue | ForEach-Object {
    if ($seen.ContainsKey($_.FullName)) { return }
    $seen[$_.FullName] = 1
    try { $t = $ws.CreateShortcut($_.FullName).TargetPath; if ($t) { $_.FullName + "`t" + $t } } catch {}
  }
}
"#;
        match run_powershell(script) {
            Ok(out) => parse_scan(&out),
            Err(e) => {
                crate::logger::write("shortcuts", "WARN", &format!("balayage des raccourcis: {e}"));
                Vec::new()
            }
        }
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Dossiers des bureaux et des menus Démarrer (pour `place_of`).
// Les listes ne sont complétées que sous Windows : `mut` inutile ailleurs (un avertissement
// qui fait planter rustc 1.94 sous Linux).
#[cfg_attr(not(windows), allow(unused_mut))]
pub fn roots() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut desktops: Vec<PathBuf> = dirs::desktop_dir().into_iter().collect();
    let mut starts = Vec::new();
    #[cfg(windows)]
    {
        if let Some(home) = dirs::home_dir() {
            desktops.push(home.join("Desktop"));
        }
        if let Some(od) = std::env::var_os("OneDrive") {
            desktops.push(PathBuf::from(od).join("Desktop"));
        }
        if let Some(public) = std::env::var_os("PUBLIC") {
            desktops.push(PathBuf::from(public).join("Desktop"));
        }
        starts.extend(start_menu_programs_dir().ok());
        if let Some(pd) = std::env::var_os("ProgramData") {
            starts.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
    }
    (desktops, starts)
}

/// Supprime les raccourcis du programme, où qu'ils soient, y compris ceux qui visaient un
/// ancien emplacement (désinstallation).
pub fn remove_for_exe(app_name: &str, exe: &Path) -> usize {
    let mut n = 0;
    for (f, _) in for_app(&scan(), app_name, exe) {
        if std::fs::remove_file(&f.lnk).is_ok() {
            crate::logger::write("shortcuts", "INFO", &format!("{app_name}: raccourci supprimé ({})", f.lnk.display()));
            n += 1;
        }
    }
    n
}

// ── Création ──────────────────────────────────────────────────────────────────

/// Raccourci du bureau attendu pour le programme.
fn desktop_lnk(app_name: &str) -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join(format!("{app_name}.lnk")))
}

/// Raccourci du menu Démarrer : `Programmes\Rusty Suite\<app>.lnk` (Windows uniquement).
fn start_menu_lnk(app_name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        start_menu_programs_dir().ok().map(|p| p.join("Rusty Suite").join(format!("{app_name}.lnk")))
    }
    #[cfg(not(windows))]
    {
        let _ = app_name;
        None
    }
}

/// Crée le raccourci du bureau ; renvoie son chemin s'il a été créé.
pub fn create_desktop_shortcut(app_name: &str, exe_path: &Path) -> Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        let lnk = desktop_lnk(app_name).ok_or_else(|| anyhow::anyhow!("Cannot find desktop folder"))?;
        create_lnk(&lnk, exe_path)?;
        Ok(Some(lnk))
    }
    // Les raccourcis ne sont implémentés que pour Windows (.lnk).
    #[cfg(not(windows))]
    {
        let _ = (app_name, exe_path);
        Ok(None)
    }
}

/// Crée le raccourci du menu Démarrer ; renvoie son chemin s'il a été créé.
pub fn create_start_menu_shortcut(app_name: &str, exe_path: &Path) -> Result<Option<PathBuf>> {
    #[cfg(windows)]
    {
        let lnk = start_menu_lnk(app_name).ok_or_else(|| anyhow::anyhow!("Cannot find start menu folder"))?;
        if let Some(folder) = lnk.parent() {
            std::fs::create_dir_all(folder)?;
        }
        create_lnk(&lnk, exe_path)?;
        Ok(Some(lnk))
    }
    #[cfg(not(windows))]
    {
        let _ = (app_name, exe_path);
        Ok(None)
    }
}

#[cfg(windows)]
fn start_menu_programs_dir() -> Result<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders",
    )?;
    let path: String = key.get_value("Programs")?;
    Ok(PathBuf::from(path))
}

/// Échappe une chaîne pour un littéral PowerShell entre apostrophes.
#[cfg(windows)]
fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// Exécute un script PowerShell sans fenêtre ; renvoie sa sortie standard si succès.
#[cfg(windows)]
fn run_powershell(script: &str) -> Result<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell")
        // Sortie en UTF-8 : un raccourci dans un dossier accentué (« Téléchargements ») doit
        // garder son chemin exact, sinon il n'est ni retrouvé ni mis à jour.
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Console]::OutputEncoding = [System.Text.Encoding]::UTF8\n{script}")])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(anyhow::anyhow!("PowerShell failed"))
    }
}

/// Écrit un raccourci avec l'icône explicite : sans `IconLocation`, Windows réutilise une
/// icône en cache qui peut dater d'une ancienne version de l'exécutable.
#[cfg(windows)]
fn create_lnk(lnk_path: &Path, target: &Path) -> Result<()> {
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; $sc = $ws.CreateShortcut('{}'); $sc.TargetPath = '{}'; $sc.IconLocation = '{}'; $sc.Save()",
        ps_quote(&lnk_path.display().to_string()),
        ps_quote(&target.display().to_string()),
        ps_quote(&icon_location(target)),
    );
    run_powershell(&script).map(|_| ()).map_err(|_| anyhow::anyhow!("PowerShell shortcut creation failed"))
}

/// Lit la cible et l'icône d'un raccourci existant.
#[cfg(windows)]
fn probe_lnk(lnk: &Path) -> Option<(Option<PathBuf>, String)> {
    let script = format!(
        "$sc = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $sc.TargetPath; $sc.IconLocation",
        ps_quote(&lnk.display().to_string())
    );
    run_powershell(&script).ok().map(|o| parse_probe(&o))
}

/// Fait pointer un ancien raccourci vers le nouvel exécutable (cible, dossier de travail,
/// icône), là où il se trouve et sous son nom.
#[cfg(windows)]
fn retarget_lnk(lnk: &Path, exe: &Path) -> Result<()> {
    let dir = exe.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let script = format!(
        "$sc = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $sc.TargetPath = '{}'; $sc.WorkingDirectory = '{}'; $sc.IconLocation = '{}'; $sc.Save()",
        ps_quote(&lnk.display().to_string()),
        ps_quote(&exe.display().to_string()),
        ps_quote(&dir),
        ps_quote(&icon_location(exe)),
    );
    run_powershell(&script).map(|_| ())
}

/// Réécrit uniquement l'icône d'un raccourci (cible inchangée).
#[cfg(windows)]
fn set_lnk_icon(lnk: &Path, exe: &Path) -> Result<()> {
    let script = format!(
        "$sc = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $sc.IconLocation = '{}'; $sc.Save()",
        ps_quote(&lnk.display().to_string()),
        ps_quote(&icon_location(exe)),
    );
    run_powershell(&script).map(|_| ())
}

// ── Rafraîchissement des icônes ───────────────────────────────────────────────

/// Raccourcis que l'installeur a pu créer pour ce programme (emplacements attendus).
fn candidate_shortcuts(app_name: &str) -> Vec<PathBuf> {
    desktop_lnk(app_name).into_iter().chain(start_menu_lnk(app_name)).collect()
}

/// Raccourcis à rafraîchir : emplacements attendus et raccourcis déplacés ou renommés
/// du programme (`found`, voir `scan`), actuels ou visant un ancien exécutable.
fn shortcuts_for(app_name: &str, exe: &Path, found: &[Found]) -> Vec<PathBuf> {
    let mut list = candidate_shortcuts(app_name);
    for (f, _) in for_app(found, app_name, exe) {
        if !list.iter().any(|l| same_path(l, &f.lnk)) {
            list.push(f.lnk);
        }
    }
    list
}

/// Après une installation ou une mise à jour : rafraîchit l'icône de tout raccourci de
/// l'installeur pour `exe`, puis prévient le shell. `just_created` = raccourcis qui viennent
/// d'être écrits avec la bonne icône (inutile de les relire, mais ils sont notifiés).
pub fn refresh_after_install(app_name: &str, exe: &Path, just_created: &[PathBuf], found: &[Found]) {
    let mut touched: Vec<PathBuf> = just_created.to_vec();
    touched.extend(refresh_existing(app_name, exe, just_created, found));
    if !touched.is_empty() {
        notify_icon_change(&touched, true);
    }
}

/// Au démarrage de l'installeur : corrige les icônes restées en cache pour les programmes
/// déjà installés. Ne réécrit un raccourci que s'il pointe vers l'exécutable et n'a pas
/// d'icône explicite ; sinon se contente de re-notifier le shell.
pub fn refresh_installed_at_startup() {
    let mut any = false;
    let mut rewritten = Vec::new();
    let found = scan();
    for name in crate::github::KNOWN_REPOS {
        let Some(record) = crate::install::paths::read_install_record(name) else { continue };
        let exe = PathBuf::from(&record.exe_path);
        if !shortcuts_for(name, &exe, &found).iter().any(|l| l.exists()) {
            continue;
        }
        any = true;
        rewritten.extend(refresh_existing(name, &exe, &[], &found));
    }
    if any {
        // ie4uinit (plus lourd) seulement si une icône a réellement été réécrite.
        notify_icon_change(&rewritten, !rewritten.is_empty());
    }
}

/// Réécrit l'icône des raccourcis existants dont la décision est `Rewrite` ; renvoie ceux
/// qui ont été modifiés. Les raccourcis étrangers (`Skip`) ne sont jamais touchés.
#[cfg(windows)]
fn refresh_existing(app_name: &str, exe: &Path, skip: &[PathBuf], found: &[Found]) -> Vec<PathBuf> {
    let mut changed = Vec::new();
    for lnk in shortcuts_for(app_name, exe, found) {
        if !lnk.exists() || skip.iter().any(|s| same_path(s, &lnk)) {
            continue;
        }
        let Some((target, icon)) = probe_lnk(&lnk) else { continue };
        // Ancien raccourci (ancien emplacement, ancien nom) : refait vers le nouvel exécutable.
        let stale = target.as_deref().and_then(|t| classify(t, app_name, exe, &suite_root(), |p| p.exists())) == Some(Link::Stale);
        if stale {
            match retarget_lnk(&lnk, exe) {
                Ok(()) => {
                    crate::logger::write("shortcuts", "INFO", &format!("{app_name}: ancien raccourci refait vers le nouvel exécutable ({})", lnk.display()));
                    changed.push(lnk);
                }
                Err(e) => crate::logger::write("shortcuts", "WARN", &format!("{app_name}: raccourci non refait: {e}")),
            }
            continue;
        }
        if decide(target.as_deref(), &icon, exe) == Decision::Rewrite {
            match set_lnk_icon(&lnk, exe) {
                Ok(()) => {
                    crate::logger::write("shortcuts", "INFO", &format!("{app_name}: icône du raccourci rafraîchie"));
                    changed.push(lnk);
                }
                Err(e) => crate::logger::write("shortcuts", "WARN", &format!("{app_name}: icône du raccourci: {e}")),
            }
        }
    }
    changed
}

/// Linux : entrée `.desktop` du dossier utilisateur uniquement.
#[cfg(not(windows))]
fn refresh_existing(app_name: &str, exe: &Path, _skip: &[PathBuf], _found: &[Found]) -> Vec<PathBuf> {
    let Some(dir) = dirs::data_dir().map(|d| d.join("applications")) else { return Vec::new() };
    let entry = dir.join(format!("{app_name}.desktop"));
    let Ok(content) = std::fs::read_to_string(&entry) else { return Vec::new() };
    // Même règle qu'ailleurs : seulement si l'entrée lance bien l'exécutable du programme.
    let exe_s = exe.to_string_lossy();
    let launches_exe = content.lines().any(|l| l.strip_prefix("Exec=").is_some_and(|v| v.trim().trim_matches('"').starts_with(exe_s.as_ref())));
    if !launches_exe {
        return Vec::new();
    }
    let icon = exe.with_file_name(format!("{app_name}.png"));
    let updated = rewrite_desktop_icon(&content, &icon.to_string_lossy());
    if updated != content && std::fs::write(&entry, updated).is_ok() {
        return vec![entry];
    }
    Vec::new()
}

/// Remplace (ou ajoute) la ligne `Icon=` de la section `[Desktop Entry]`.
#[cfg_attr(windows, allow(dead_code))]
pub fn rewrite_desktop_icon(content: &str, icon: &str) -> String {
    let mut out = Vec::new();
    let mut in_entry = false;
    let mut done = false;
    for line in content.lines() {
        if line.starts_with('[') {
            // Fin de la section principale sans Icon= : on l'insère avant la section suivante.
            if in_entry && !done {
                out.push(format!("Icon={icon}"));
                done = true;
            }
            in_entry = line.trim() == "[Desktop Entry]";
        }
        if in_entry && line.starts_with("Icon=") {
            out.push(format!("Icon={icon}"));
            done = true;
        } else {
            out.push(line.to_string());
        }
    }
    if in_entry && !done {
        out.push(format!("Icon={icon}"));
    }
    out.join("\n") + "\n"
}

/// Prévient le shell que des icônes ont changé. `deep` ajoute `ie4uinit -show` en dernier
/// recours (Windows : rafraîchit le cache d'icônes de l'utilisateur) ou, sous Linux, les
/// commandes de cache de bureau si elles existent, sur les dossiers de l'utilisateur seulement.
fn notify_icon_change(lnks: &[PathBuf], deep: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW};
        // SAFETY : appels documentés ; les chemins larges terminés par NUL vivent pendant l'appel.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null());
            for lnk in lnks {
                let wide: Vec<u16> = lnk.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW, wide.as_ptr().cast(), std::ptr::null());
            }
        }
        if deep {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // Absent sur certaines éditions : l'échec est sans conséquence.
            let _ = std::process::Command::new("ie4uinit.exe").arg("-show").creation_flags(CREATE_NO_WINDOW).status();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = lnks;
        if deep {
            if let Some(share) = dirs::data_dir() {
                let _ = std::process::Command::new("update-desktop-database").arg(share.join("applications")).status();
                let icons = share.join("icons").join("hicolor");
                if icons.exists() {
                    let _ = std::process::Command::new("gtk-update-icon-cache").arg("-f").arg("-t").arg(&icons).status();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_only_shortcuts_pointing_to_the_app_exe() {
        let exe = Path::new(r"C:\Apps\rusty_qr\rusty_qr.exe");
        // Raccourci de l'installeur, icône absente : on réécrit.
        assert_eq!(decide(Some(exe), ",0", exe), Decision::Rewrite);
        assert_eq!(decide(Some(exe), "", exe), Decision::Rewrite);
        // Icône pointant vers un autre fichier : on réécrit aussi.
        assert_eq!(decide(Some(exe), r"C:\old\ico.ico,0", exe), Decision::Rewrite);
        // Raccourci du même nom créé par l'utilisateur vers une autre cible : intouchable.
        assert_eq!(decide(Some(Path::new(r"C:\Other\tool.exe")), ",0", exe), Decision::Skip);
        assert_eq!(decide(None, "", exe), Decision::Skip);
    }

    #[test]
    fn explicit_icon_is_left_alone() {
        let exe = Path::new(r"C:\Apps\rusty_qr\rusty_qr.exe");
        assert_eq!(decide(Some(exe), &icon_location(exe), exe), Decision::UpToDate);
    }

    #[cfg(windows)]
    #[test]
    fn path_comparison_ignores_case_on_windows() {
        let exe = Path::new(r"C:\Apps\rusty_qr\rusty_qr.exe");
        assert_eq!(decide(Some(Path::new(r"c:\apps\RUSTY_QR\rusty_qr.EXE")), "", exe), Decision::Rewrite);
    }

    #[test]
    fn probe_output_is_parsed() {
        let (t, i) = parse_probe("C:\\a\\b.exe\r\nC:\\a\\b.exe,0\r\n");
        assert_eq!(t, Some(PathBuf::from(r"C:\a\b.exe")));
        assert_eq!(i, r"C:\a\b.exe,0");
        assert_eq!(parse_probe("").0, None);
    }

    #[test]
    fn moved_shortcuts_are_found_by_target() {
        let out = "C:\\Users\\u\\Desktop\\Outils\\Smart.lnk\tC:\\Apps\\rusty_smart\\rusty_smart.exe\nC:\\Users\\u\\Desktop\\Autre.lnk\tC:\\Windows\\notepad.exe\nC:\\cassé.lnk\t\n";
        let all = parse_scan(out);
        assert_eq!(all.len(), 2);
        let mine = for_exe(&all, Path::new("C:\\Apps\\rusty_smart\\rusty_smart.exe"));
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].lnk, PathBuf::from("C:\\Users\\u\\Desktop\\Outils\\Smart.lnk"));
        let (d, m) = (vec![PathBuf::from("C:\\Users\\u\\Desktop")], vec![PathBuf::from("C:\\Users\\u\\Start\\Programs")]);
        assert_eq!(place_of(&mine[0].lnk, &d, &m), Place::Desktop);
        assert_eq!(place_of(Path::new("C:\\Users\\u\\Start\\Programs\\Rusty Suite\\x.lnk"), &d, &m), Place::StartMenu);
        assert_eq!(place_of(Path::new("C:\\Users\\u\\AppData\\TaskBar\\x.lnk"), &d, &m), Place::Other);
        // « Desktop2 » n'est pas un sous-dossier de « Desktop ».
        assert_eq!(place_of(Path::new("C:\\Users\\u\\Desktop2\\x.lnk"), &d, &m), Place::Other);
    }

    #[cfg(windows)]
    #[test]
    fn old_locations_and_old_names_are_recognized_but_not_other_copies() {
        let suite = Path::new(r"C:\Users\u\AppData\Local\Programs\rusty-suite");
        let exe = suite.join(r"rusty_bssh\rusty_bssh.exe");
        let none = |_: &Path| false;
        let all = |_: &Path| true;
        assert_eq!(classify(&exe, "rusty_bssh", &exe, suite, all), Some(Link::Current));
        assert_eq!(classify(Path::new(r"\\?\c:\users\u\appdata\local\programs\RUSTY-SUITE\rusty_bssh\rusty_bssh.EXE"), "rusty_bssh", &exe, suite, all), Some(Link::Current));
        // Ancien nom dans un ancien dossier de la suite (encore présent) : ancien raccourci.
        assert_eq!(classify(&suite.join(r"better_ssh\better_ssh.exe"), "rusty_bssh", &exe, suite, all), Some(Link::Stale));
        // Ancien emplacement disparu (programme déplacé) : ancien raccourci.
        assert_eq!(classify(Path::new(r"D:\Outils\rusty_bssh.exe"), "rusty_bssh", &exe, suite, none), Some(Link::Stale));
        // Copie portable qui existe toujours ailleurs : celle de l'utilisateur, intouchable.
        assert_eq!(classify(Path::new(r"D:\Outils\rusty_bssh.exe"), "rusty_bssh", &exe, suite, all), None);
        // Autre programme : rien à voir.
        assert_eq!(classify(Path::new(r"C:\Windows\notepad.exe"), "rusty_bssh", &exe, suite, none), None);
        assert_eq!(classify(Path::new(r"D:\rusty_bssh.txt"), "rusty_bssh", &exe, suite, none), None);
    }

    #[test]
    fn a_shortcut_moved_elsewhere_counts_as_the_desktop_one() {
        let d = vec![PathBuf::from("/home/u/Desktop")];
        let m = vec![PathBuf::from("/home/u/Start")];
        let f = |lnk: &str| (Found { lnk: PathBuf::from(lnk), target: PathBuf::from("/x") }, Link::Current);
        assert_eq!(existing_places(&[f("/home/u/Documents/Outils/x.lnk")], &d, &m), (true, false));
        assert_eq!(existing_places(&[f("/home/u/Start/Rusty Suite/x.lnk")], &d, &m), (false, true));
        assert_eq!(existing_places(&[], &d, &m), (false, false));
    }

    #[test]
    fn desktop_icon_line_is_replaced_or_added() {
        let with = "[Desktop Entry]\nName=Qr\nIcon=old\nExec=/x\n";
        assert_eq!(rewrite_desktop_icon(with, "/new.png"), "[Desktop Entry]\nName=Qr\nIcon=/new.png\nExec=/x\n");
        let without = "[Desktop Entry]\nName=Qr\n";
        assert!(rewrite_desktop_icon(without, "/new.png").contains("Icon=/new.png"));
    }
}
