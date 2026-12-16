//! Linux : installation d'un paquet .deb dans le dossier de l'utilisateur, sans droits
//! d'administration.
//!
//! Le chemin normal installe le paquet par le système (`pkexec apt-get install`). Sans droits
//! d'administration (mot de passe refusé, compte non autorisé, `pkexec` absent), le contenu
//! du paquet est extrait sans rien installer dans le système (`dpkg-deb -x`, utilisable par
//! tout utilisateur) puis rangé dans son dossier :
//! - le programme dans le dossier d'installation habituel de l'installeur
//!   (`~/.local/share/Programs/rusty-suite/<programme>/`) ;
//! - le lanceur du menu dans `~/.local/share/applications/`, réécrit pour lancer ce
//!   programme-là (le paquet vise `/usr/bin`) ;
//! - les icônes dans `~/.local/share/icons/hicolor/` ;
//! - un lien `~/.local/bin/<programme>` pour le lancer depuis un terminal.
//!
//! Les mises à jour suivent d'elles-mêmes : le kit remplace le binaire d'un programme qui
//! n'est pas dans `/usr` en le sortant du nouveau paquet.

use std::path::Path;

/// Réécrit un lanceur `.desktop` du paquet pour lancer `exe` au lieu de `/usr/bin/<name>`
/// (lignes `Exec=` et `TryExec=` ; le reste est gardé, arguments compris).
pub fn rewrite_desktop(content: &str, name: &str, exe: &Path) -> String {
    let system = format!("/usr/bin/{name}");
    let exe = exe.to_string_lossy();
    // Chemin entre guillemets s'il contient des espaces (norme des lanceurs).
    let quoted = if exe.contains(' ') { format!("\"{exe}\"") } else { exe.to_string() };
    content
        .lines()
        .map(|l| {
            for key in ["Exec=", "TryExec="] {
                if let Some(rest) = l.strip_prefix(key) {
                    // Chemin entier seulement (fin de ligne ou argument après une espace).
                    if let Some(args) = rest.strip_prefix(&system).filter(|a| a.is_empty() || a.starts_with(' ')) {
                        return format!("{key}{quoted}{args}");
                    }
                }
            }
            l.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Le lanceur lance-t-il bien `exe` ? (avant de le retirer à la désinstallation)
pub fn launches(content: &str, exe: &Path) -> bool {
    let exe = exe.to_string_lossy();
    content.lines().any(|l| l.strip_prefix("Exec=").is_some_and(|v| v.trim_start_matches('"').starts_with(exe.as_ref())))
}

#[cfg(not(windows))]
mod system {
    use super::{launches, rewrite_desktop};
    use std::path::{Path, PathBuf};

    /// Extrait `deb` et range son contenu dans le dossier de l'utilisateur ; renvoie le
    /// chemin du programme installé.
    pub fn install(deb: &Path, name: &str, install_dir: &Path) -> Result<PathBuf, String> {
        let tmp = install_dir.with_file_name(format!(".{name}-deb"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let result = place(deb, name, install_dir, &tmp);
        let _ = std::fs::remove_dir_all(&tmp);
        result
    }

    fn place(deb: &Path, name: &str, install_dir: &Path, tmp: &Path) -> Result<PathBuf, String> {
        let status = std::process::Command::new("dpkg-deb").arg("-x").arg(deb).arg(tmp).status().map_err(|e| format!("dpkg-deb : {e}"))?;
        if !status.success() {
            return Err(format!("dpkg-deb : code {}", status.code().unwrap_or(-1)));
        }
        // Programme.
        let bin = tmp.join("usr/bin").join(name);
        if !bin.is_file() {
            return Err(format!("{name} absent du paquet"));
        }
        std::fs::create_dir_all(install_dir).map_err(|e| e.to_string())?;
        let exe = install_dir.join(name);
        // Remplacé par renommage : un programme en cours d'exécution n'est pas écrasé.
        let staged = install_dir.join(format!(".{name}.new"));
        std::fs::copy(&bin, &staged).map_err(|e| e.to_string())?;
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&staged, &exe).map_err(|e| e.to_string())?;
        let Some(data) = dirs::data_dir() else { return Ok(exe) };
        // Icônes (toutes tailles du paquet).
        copy_tree(&tmp.join("usr/share/icons"), &data.join("icons"));
        // Lanceurs du menu, réécrits pour lancer le programme installé ici.
        if let Ok(entries) = std::fs::read_dir(tmp.join("usr/share/applications")) {
            let apps = data.join("applications");
            let _ = std::fs::create_dir_all(&apps);
            for e in entries.flatten() {
                let Ok(content) = std::fs::read_to_string(e.path()) else { continue };
                let _ = std::fs::write(apps.join(e.file_name()), rewrite_desktop(&content, name, &exe));
            }
        }
        // Lien pour le terminal (sans effet si un autre fichier porte déjà ce nom).
        if let Some(home) = dirs::home_dir() {
            let bin_dir = home.join(".local/bin");
            let link = bin_dir.join(name);
            if std::fs::create_dir_all(&bin_dir).is_ok() && (link.read_link().is_ok() || !link.exists()) {
                let _ = std::fs::remove_file(&link);
                let _ = std::os::unix::fs::symlink(&exe, &link);
            }
        }
        Ok(exe)
    }

    /// Copie récursive (les fichiers existants sont remplacés).
    fn copy_tree(from: &Path, to: &Path) {
        let Ok(entries) = std::fs::read_dir(from) else { return };
        let _ = std::fs::create_dir_all(to);
        for e in entries.flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                copy_tree(&src, &dst);
            } else {
                let _ = std::fs::copy(&src, &dst);
            }
        }
    }

    /// Désinstallation : lanceur, icônes et lien ajoutés pour `exe` (le dossier du programme
    /// est retiré par l'installeur comme sous Windows).
    pub fn remove(name: &str, exe: &Path) {
        let Some(data) = dirs::data_dir() else { return };
        let desktop = data.join("applications").join(format!("{name}.desktop"));
        let ours = std::fs::read_to_string(&desktop).is_ok_and(|c| launches(&c, exe));
        if ours {
            let _ = std::fs::remove_file(&desktop);
            // Icônes du programme, dans toutes les tailles.
            if let Ok(sizes) = std::fs::read_dir(data.join("icons/hicolor")) {
                for s in sizes.flatten() {
                    let _ = std::fs::remove_file(s.path().join("apps").join(format!("{name}.png")));
                }
            }
        }
        if let Some(home) = dirs::home_dir() {
            let link = home.join(".local/bin").join(name);
            if link.read_link().is_ok_and(|t| t == exe) {
                let _ = std::fs::remove_file(&link);
            }
        }
    }
}

#[cfg(not(windows))]
pub use system::{install, remove};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const DESKTOP: &str = "[Desktop Entry]\nType=Application\nName=Rusty PDF\nExec=/usr/bin/rusty_pdf %F\nTryExec=/usr/bin/rusty_pdf\nIcon=rusty_pdf\n";

    #[test]
    fn launcher_points_to_the_user_install() {
        let exe = PathBuf::from("/home/u/.local/share/Programs/rusty-suite/rusty_pdf/rusty_pdf");
        let out = rewrite_desktop(DESKTOP, "rusty_pdf", &exe);
        assert!(out.contains("Exec=/home/u/.local/share/Programs/rusty-suite/rusty_pdf/rusty_pdf %F\n"));
        assert!(out.contains("TryExec=/home/u/.local/share/Programs/rusty-suite/rusty_pdf/rusty_pdf\n"));
        assert!(out.contains("Icon=rusty_pdf\n") && out.contains("Name=Rusty PDF\n"));
        assert!(launches(&out, &exe));
        assert!(!launches(DESKTOP, &exe));
    }

    #[test]
    fn path_with_spaces_is_quoted() {
        let exe = PathBuf::from("/home/Jean Dupont/.local/share/Programs/rusty-suite/rusty_qr/rusty_qr");
        let out = rewrite_desktop("Exec=/usr/bin/rusty_qr\n", "rusty_qr", &exe);
        assert_eq!(out, "Exec=\"/home/Jean Dupont/.local/share/Programs/rusty-suite/rusty_qr/rusty_qr\"\n");
        assert!(launches(&out, &exe));
    }

    #[test]
    fn other_programs_are_left_alone() {
        // « /usr/bin/rusty_pdf » n'est qu'un début de nom ici : la ligne ne change pas.
        let out = rewrite_desktop("Exec=/usr/bin/rusty_pdf_helper\nExec=/opt/autre\n", "rusty_pdf", Path::new("/x/rusty_pdf"));
        assert_eq!(out, "Exec=/usr/bin/rusty_pdf_helper\nExec=/opt/autre\n");
    }

    /// Bout en bout sous Linux : vrai paquet construit par dpkg-deb, installé puis retiré
    /// dans un dossier personnel temporaire.
    #[cfg(not(windows))]
    #[test]
    fn deb_installs_and_uninstalls_in_the_user_folder() {
        use std::os::unix::fs::PermissionsExt;
        if std::process::Command::new("dpkg-deb").arg("--version").output().is_err() {
            eprintln!("dpkg-deb absent : test sauté");
            return;
        }
        let tmp = std::env::temp_dir().join(format!("user_deb_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("root");
        for d in ["usr/bin", "usr/share/applications", "usr/share/icons/hicolor/64x64/apps", "DEBIAN"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("usr/bin/fake_app"), "#!/bin/sh\necho ok\n").unwrap();
        std::fs::set_permissions(root.join("usr/bin/fake_app"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(root.join("usr/share/applications/fake_app.desktop"), "[Desktop Entry]\nName=Fake\nExec=/usr/bin/fake_app %F\nIcon=fake_app\n").unwrap();
        std::fs::write(root.join("usr/share/icons/hicolor/64x64/apps/fake_app.png"), b"png").unwrap();
        std::fs::write(root.join("DEBIAN/control"), "Package: fake-app\nVersion: 1.0\nArchitecture: amd64\nMaintainer: test <test@example.invalid>\nDescription: test\n").unwrap();
        let deb = tmp.join("fake.deb");
        assert!(std::process::Command::new("dpkg-deb").args(["--build", "--root-owner-group"]).arg(&root).arg(&deb).output().unwrap().status.success());
        // Dossier personnel de l'essai (seul ce test lit ces variables dans ce processus).
        let home = tmp.join("home");
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        let install_dir = home.join(".local/share/Programs/rusty-suite/fake_app");
        let exe = install(&deb, "fake_app", &install_dir).unwrap();
        assert_eq!(exe, install_dir.join("fake_app"));
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o111, 0o111, "exécutable");
        let desktop = std::fs::read_to_string(home.join(".local/share/applications/fake_app.desktop")).unwrap();
        assert!(desktop.contains(&format!("Exec={} %F", exe.display())), "{desktop}");
        assert!(home.join(".local/share/icons/hicolor/64x64/apps/fake_app.png").is_file());
        assert_eq!(home.join(".local/bin/fake_app").read_link().unwrap(), exe);
        // Seconde installation (mise à jour) : sans erreur, rien en double.
        install(&deb, "fake_app", &install_dir).unwrap();
        remove("fake_app", &exe);
        assert!(!home.join(".local/share/applications/fake_app.desktop").exists());
        assert!(!home.join(".local/share/icons/hicolor/64x64/apps/fake_app.png").exists());
        assert!(home.join(".local/bin/fake_app").symlink_metadata().is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
