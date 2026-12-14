//! Raccourcis Windows (`.lnk`) lus et écrits par l'objet COM du shell (`IShellLinkW`,
//! `IPersistFile`), sans lancer PowerShell (les antivirus signalent ces lancements).
//!
//! L'icône s'écrit et se lit au format « chemin,index », comme `WScript.Shell`
//! (`IconLocation`) : la logique pure de `shortcuts` (`decide`, `icon_location`) reste la
//! même.

use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// Longueur des tampons de chemin (chemins longs compris).
const BUF: usize = 32_768;

/// COM initialisé pour le fil courant le temps d'un appel (libéré seulement si c'est
/// cet appel qui l'a initialisé).
pub struct Com(bool);

impl Com {
    pub fn init() -> Self {
        // SAFETY : appariée avec CoUninitialize dans Drop si elle a réussi.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY : CoInitializeEx a réussi sur ce fil.
            unsafe { CoUninitialize() };
        }
    }
}

fn text(buf: &[u16]) -> String {
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Sépare « chemin,index » (index 0 si absent ou illisible).
pub fn split_icon(icon: &str) -> (&str, i32) {
    match icon.rsplit_once(',') {
        Some((path, idx)) => match idx.trim().parse() {
            Ok(i) => (path, i),
            Err(_) => (icon, 0),
        },
        None => (icon, 0),
    }
}

/// Objet raccourci, chargé depuis `lnk` s'il existe.
fn open(lnk: &Path, load: bool) -> Result<(IShellLinkW, IPersistFile)> {
    // SAFETY : objets COM créés et utilisés sur ce fil (COM initialisé par l'appelant).
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        if load {
            file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ)?;
        }
        Ok((link, file))
    }
}

/// Cible et icône (« chemin,index ») d'un raccourci ; `None` s'il est illisible.
pub fn read(lnk: &Path) -> Option<(Option<PathBuf>, String)> {
    let _com = Com::init();
    read_with_com(lnk)
}

/// Comme [`read`], COM déjà initialisé (balayage de nombreux raccourcis).
pub fn read_with_com(lnk: &Path) -> Option<(Option<PathBuf>, String)> {
    let (link, _) = open(lnk, true).ok()?;
    let mut path = vec![0u16; BUF];
    let mut icon = vec![0u16; BUF];
    let mut index = 0i32;
    // SAFETY : tampons de BUF caractères ; une cible absente (raccourci vers un élément
    // virtuel) laisse le tampon vide.
    unsafe {
        let _ = link.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = link.GetIconLocation(&mut icon, &mut index);
    }
    let target = Some(text(&path)).filter(|t| !t.is_empty()).map(PathBuf::from);
    Some((target, format!("{},{index}", text(&icon))))
}

/// Modifications à écrire dans un raccourci (les champs `None` restent tels quels).
#[derive(Default)]
pub struct Edit<'a> {
    pub target: Option<&'a Path>,
    pub workdir: Option<&'a Path>,
    /// Icône « chemin,index ».
    pub icon: Option<&'a str>,
}

/// Crée ou met à jour le raccourci `lnk` (un raccourci existant garde ses autres réglages :
/// arguments, description, touche).
pub fn write(lnk: &Path, edit: Edit) -> Result<()> {
    let _com = Com::init();
    let (link, file) = open(lnk, lnk.exists())?;
    // SAFETY : appels COM synchrones ; chaînes HSTRING vivantes pendant chaque appel.
    unsafe {
        if let Some(t) = edit.target {
            link.SetPath(&HSTRING::from(t.as_os_str()))?;
        }
        if let Some(d) = edit.workdir {
            link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?;
        }
        if let Some(icon) = edit.icon {
            let (path, index) = split_icon(icon);
            link.SetIconLocation(&HSTRING::from(path), index)?;
        }
        file.Save(&HSTRING::from(lnk.as_os_str()), true).map_err(|e| anyhow!("{}: {e}", lnk.display()))
    }
}

/// Fichiers `.lnk` sous `root` (profondeur limitée, liens de dossiers non suivis).
pub fn find_lnk_files(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() && !kind.is_symlink() {
            if depth > 0 {
                find_lnk_files(&path, depth - 1, out);
            }
        } else if kind.is_file() && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_location_is_split() {
        assert_eq!(split_icon(r"C:\a,b\app.exe,0"), (r"C:\a,b\app.exe", 0));
        assert_eq!(split_icon(r"C:\app.exe,-3"), (r"C:\app.exe", -3));
        assert_eq!(split_icon(r"C:\app.exe"), (r"C:\app.exe", 0));
    }

    /// Machine réelle : écrit, relit, réécrit un raccourci dans un dossier temporaire.
    #[test]
    fn real_shortcut_round_trip() {
        let dir = std::env::temp_dir().join(format!("suite_install_lnk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lnk = dir.join("Téléchargé.lnk");
        let exe = std::env::current_exe().unwrap();
        let icon = format!("{},0", exe.display());
        write(&lnk, Edit { target: Some(&exe), icon: Some(&icon), ..Edit::default() }).unwrap();
        let (target, read_icon) = read(&lnk).unwrap();
        assert_eq!(target.as_deref(), Some(exe.as_path()));
        assert_eq!(read_icon, icon);
        // Icône seule : la cible reste.
        let other = format!("{},1", exe.display());
        write(&lnk, Edit { icon: Some(&other), ..Edit::default() }).unwrap();
        assert_eq!(read(&lnk).unwrap(), (Some(exe.clone()), other));
        let mut found = Vec::new();
        find_lnk_files(&dir, 2, &mut found);
        assert_eq!(found, vec![lnk]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
