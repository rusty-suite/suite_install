//! Programmes déjà ouverts avant une mise à jour : les trouver (processus dont l'exécutable
//! est dans le dossier d'installation du programme) et, si l'utilisateur le demande, les
//! fermer — d'abord poliment (le programme enregistre et quitte), puis de force s'il ne
//! répond pas.

use std::time::{Duration, Instant};

/// Délai laissé au programme pour se fermer seul avant la fermeture forcée.
const GRACE: Duration = Duration::from_secs(5);

/// Un programme ouvert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub app: String,
    pub pid: u32,
}

/// Processus dont l'exécutable est sous l'un des dossiers donnés (chemins comparés sans
/// tenir compte de la casse). `processes` : (pid, chemin de l'exécutable).
pub fn matching(processes: &[(u32, String)], dirs: &[(String, String)]) -> Vec<Running> {
    let mut out = Vec::new();
    for (pid, exe) in processes {
        let exe_l = exe.to_lowercase().replace('/', "\\");
        for (app, dir) in dirs {
            let dir_l = dir.to_lowercase().replace('/', "\\");
            let dir_l = dir_l.trim_end_matches('\\');
            if !dir_l.is_empty() && exe_l.starts_with(&format!("{dir_l}\\")) {
                out.push(Running { app: app.clone(), pid: *pid });
            }
        }
    }
    out
}

/// Lit la sortie CSV de `Get-CimInstance Win32_Process | Select ProcessId,ExecutablePath`.
pub fn parse_process_csv(csv: &str) -> Vec<(u32, String)> {
    csv.lines()
        .skip(1)
        .filter_map(|l| {
            let mut cols = l.splitn(2, ',');
            let pid = cols.next()?.trim().trim_matches('"').parse().ok()?;
            let path = cols.next()?.trim().trim_matches('"').to_string();
            (!path.is_empty()).then_some((pid, path))
        })
        .collect()
}

/// Programmes de la liste qui sont ouverts maintenant.
pub fn detect(apps: &[String]) -> Vec<Running> {
    let dirs: Vec<(String, String)> = apps.iter().map(|a| (a.clone(), super::paths::program_files_dir(a).display().to_string())).collect();
    let mut found = matching(&processes(), &dirs);
    // Jamais l'installeur lui-même.
    let me = std::process::id();
    found.retain(|r| r.pid != me);
    found
}

#[cfg(windows)]
fn processes() -> Vec<(u32, String)> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", "Get-CimInstance Win32_Process | Select-Object ProcessId,ExecutablePath | ConvertTo-Csv -NoTypeInformation"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) => parse_process_csv(&String::from_utf8_lossy(&o.stdout)),
        Err(e) => {
            crate::logger::write("running", "WARN", &format!("Liste des processus impossible : {e}"));
            Vec::new()
        }
    }
}

#[cfg(not(windows))]
fn processes() -> Vec<(u32, String)> {
    let Ok(entries) = std::fs::read_dir("/proc") else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let pid: u32 = e.file_name().to_string_lossy().parse().ok()?;
            let exe = std::fs::read_link(e.path().join("exe")).ok()?;
            Some((pid, exe.display().to_string()))
        })
        .collect()
}

fn alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
}

fn signal(pid: u32, force: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut args = vec!["/PID".to_string(), pid.to_string()];
        if force {
            args.push("/F".into());
        }
        let _ = std::process::Command::new("taskkill").args(&args).creation_flags(0x0800_0000).output();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill").args([if force { "-KILL" } else { "-TERM" }, &pid.to_string()]).output();
    }
}

/// Ferme un programme : demande polie, attente, puis fermeture forcée s'il est encore là.
pub fn close(r: &Running) -> Result<(), String> {
    crate::logger::write("running", "INFO", &format!("Fermeture de {} (PID {})", r.app, r.pid));
    signal(r.pid, false);
    let start = Instant::now();
    while start.elapsed() < GRACE {
        if !alive(r.pid) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    signal(r.pid, true);
    std::thread::sleep(Duration::from_millis(500));
    if alive(r.pid) {
        Err(format!("{} (PID {}) ne se ferme pas", r.app, r.pid))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processes_inside_the_install_folder_are_found() {
        let csv = "\"ProcessId\",\"ExecutablePath\"\r\n\"4\",\"\"\r\n\"1200\",\"C:\\Users\\x\\AppData\\Local\\Programs\\rusty-suite\\rusty_pdf\\rusty_pdf.exe\"\r\n\"1300\",\"C:\\Windows\\explorer.exe\"\r\n\"1400\",\"C:\\Users\\x\\AppData\\Local\\Programs\\rusty-suite\\rusty_pdf_old\\x.exe\"\r\n";
        let procs = parse_process_csv(csv);
        assert_eq!(procs.len(), 3, "processus sans chemin ignorés");
        let dirs = vec![("rusty_pdf".to_string(), "C:/Users/X/AppData/Local/Programs/rusty-suite/rusty_pdf/".to_string())];
        assert_eq!(matching(&procs, &dirs), vec![Running { app: "rusty_pdf".into(), pid: 1200 }], "casse et séparateurs ignorés ; dossier voisin non compté");
        assert!(matching(&procs, &[("x".into(), String::new())]).is_empty());
    }
}
