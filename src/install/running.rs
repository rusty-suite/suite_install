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

/// Programmes de la liste qui sont ouverts maintenant.
pub fn detect(apps: &[String]) -> Vec<Running> {
    let dirs: Vec<(String, String)> = apps.iter().map(|a| (a.clone(), super::paths::program_files_dir(a).display().to_string())).collect();
    let mut found = matching(&processes(), &dirs);
    // Jamais l'installeur lui-même.
    let me = std::process::id();
    found.retain(|r| r.pid != me);
    found
}

/// Processus et chemin de leur exécutable (API Windows : liste des processus, puis chemin
/// complet de chacun ; ceux qu'on ne peut pas ouvrir, protégés, sont ignorés).
#[cfg(windows)]
fn processes() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut out = Vec::new();
    // SAFETY : instantané et poignées fermés après usage ; tampons de la taille annoncée.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            crate::logger::write("running", "WARN", &format!("Liste des processus impossible : {}", std::io::Error::last_os_error()));
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
            if !h.is_null() {
                let mut buf = vec![0u16; 32_768];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 {
                    out.push((e.th32ProcessID, String::from_utf16_lossy(&buf[..len as usize])));
                }
                CloseHandle(h);
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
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
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        // SAFETY : poignée fermée après l'attente (nulle : processus terminé ou inconnu).
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() {
                return false;
            }
            let running = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
            CloseHandle(h);
            running
        }
    }
    #[cfg(not(windows))]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
}

/// Demande de fermeture : polie (Windows : `WM_CLOSE` aux fenêtres du programme, comme
/// `taskkill` sans `/F` ; le programme peut enregistrer avant de quitter) ou forcée.
fn signal(pid: u32, force: bool) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, WPARAM};
        use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
        use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
        unsafe extern "system" fn close_window(hwnd: HWND, target: LPARAM) -> BOOL {
            let mut owner = 0u32;
            // SAFETY : fenêtre fournie par EnumWindows.
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut owner);
                if owner as LPARAM == target {
                    PostMessageW(hwnd, WM_CLOSE, 0 as WPARAM, 0);
                }
            }
            1
        }
        // SAFETY : rappel sans état autre que le numéro passé en paramètre ; poignée du
        // processus fermée après usage.
        unsafe {
            if force {
                let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !h.is_null() {
                    TerminateProcess(h, 1);
                    CloseHandle(h);
                }
            } else {
                EnumWindows(Some(close_window), pid as LPARAM);
            }
        }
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
        let procs: Vec<(u32, String)> = vec![
            (1200, r"C:\Users\x\AppData\Local\Programs\rusty-suite\rusty_pdf\rusty_pdf.exe".into()),
            (1300, r"C:\Windows\explorer.exe".into()),
            (1400, r"C:\Users\x\AppData\Local\Programs\rusty-suite\rusty_pdf_old\x.exe".into()),
        ];
        let dirs = vec![("rusty_pdf".to_string(), "C:/Users/X/AppData/Local/Programs/rusty-suite/rusty_pdf/".to_string())];
        assert_eq!(matching(&procs, &dirs), vec![Running { app: "rusty_pdf".into(), pid: 1200 }], "casse et séparateurs ignorés ; dossier voisin non compté");
        assert!(matching(&procs, &[("x".into(), String::new())]).is_empty());
    }

    /// Machine réelle : ce programme se voit dans la liste, vivant ; un processus fils
    /// sans fenêtre est fermé de force.
    #[cfg(windows)]
    #[test]
    fn real_processes_alive_and_forced_close() {
        let me = std::process::id();
        let exe = std::env::current_exe().unwrap();
        assert!(processes().iter().any(|(pid, path)| *pid == me && std::path::Path::new(path) == exe));
        assert!(alive(me));
        let mut child = std::process::Command::new(&exe).args(["--ignored", "--exact", "aucun_test"]).spawn().unwrap();
        signal(child.id(), true);
        let _ = child.wait();
        assert!(!alive(child.id()));
    }
}
