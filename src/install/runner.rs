use crate::github::{self, GithubRelease};
use crate::install::userdata::{self, DataChoice};
use crate::install::{certificates, paths, shortcuts};
use crate::state::{InstallLogEntry, InstallOptions, InstallStatus};
use egui::Context;
use sha2::{Digest, Sha256};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

pub type Log = Arc<Mutex<Vec<InstallLogEntry>>>;
type ProgramInstall = (String, Option<GithubRelease>, String, String, String);
// (name, release, branch, language_file, lang_folder)

// ── Repaint pump ──────────────────────────────────────────────────────────────

/// Spawns a background thread that calls `ctx.request_repaint()` every 50 ms.
/// Returns a flag: set it to `false` to stop the pump.
fn start_repaint_pump(ctx: &Context) -> Arc<AtomicBool> {
    let running = Arc::new(AtomicBool::new(true));
    let running2 = Arc::clone(&running);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        while running2.load(Ordering::Relaxed) {
            ctx.request_repaint();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        ctx.request_repaint(); // final repaint when pump stops
    });
    running
}

// ── Log helpers ───────────────────────────────────────────────────────────────

fn set_status(log: &Log, app: &str, status: InstallStatus) {
    crate::logger::write("runner", "STATUS", &format!("{app}: {status:?}"));
    let mut l = log.lock().unwrap();
    if let Some(entry) = l.iter_mut().find(|e| e.app == app) {
        entry.status = status;
    } else {
        l.push(InstallLogEntry { app: app.to_string(), status, actions: Vec::new(), bytes_done: 0, bytes_total: 0 });
    }
}

fn action(log: &Log, app: &str, message: impl Into<String>) {
    let message = message.into();
    crate::logger::write("runner", "ACTION", &format!("{app}: {message}"));
    let mut l = log.lock().unwrap();
    if let Some(entry) = l.iter_mut().find(|e| e.app == app) {
        entry.actions.push(message);
    } else {
        l.push(InstallLogEntry {
            app: app.to_string(),
            status: InstallStatus::Pending,
            actions: vec![message],
            bytes_done: 0,
            bytes_total: 0,
        });
    }
}

fn set_bytes(log: &Log, app: &str, done: u64, total: u64) {
    let mut l = log.lock().unwrap();
    if let Some(entry) = l.iter_mut().find(|e| e.app == app) {
        entry.bytes_done = done;
        entry.bytes_total = total;
    }
}

// ── Public API ────────────────────────────────────────────────────────────────

pub fn install_programs(
    programs: Vec<ProgramInstall>,
    options: InstallOptions,
    log_out: Log,
    lang: String,
    ctx: Context,
) {
    std::thread::spawn(move || {
        let t = crate::i18n::get(&lang);
        crate::logger::write("runner", "INFO", &format!(
            "=== Installation démarrée — {} programme(s) — langue: {lang} ===",
            programs.len()
        ));

        // Repaint pump: ensures UI updates every 50 ms regardless of thread scheduling.
        let pump = start_repaint_pump(&ctx);

        // Pre-check phase (sequential — needs connectivity before downloads).
        run_precheck(&programs, &log_out, t, &ctx);

        // Install all programs in parallel — one thread per program.
        let handles: Vec<_> = programs
            .into_iter()
            .map(|(name, release, branch, language, lang_folder)| {
                let log   = Arc::clone(&log_out);
                let opts  = options.clone();
                let ctx2  = ctx.clone();
                std::thread::spawn(move || {
                    install_single(name, release, branch, language, lang_folder, log, opts, t, ctx2);
                })
            })
            .collect();

        for h in handles {
            h.join().ok();
        }

        pump.store(false, Ordering::Relaxed); // stop pump after all threads finish
        crate::logger::write("runner", "INFO", "=== Installation terminée ===");
    });
}

/// `plan` : un choix sur les données par programme (voir `decisions::Decisions::plan`).
pub fn uninstall_programs(plan: Vec<(String, DataChoice)>, log_out: Log, lang: String, ctx: Context) {
    std::thread::spawn(move || {
        let t = crate::i18n::get(&lang);
        crate::logger::write("runner", "INFO", &format!(
            "=== Désinstallation démarrée — {} programme(s) ===", plan.len()
        ));

        let pump = start_repaint_pump(&ctx);

        // Uninstall all programs in parallel.
        let handles: Vec<_> = plan
            .into_iter()
            .map(|(name, data_choice)| {
                let log  = Arc::clone(&log_out);
                let ctx2 = ctx.clone();
                std::thread::spawn(move || {
                    uninstall_single(name, data_choice, log, t, ctx2);
                })
            })
            .collect();

        for h in handles {
            h.join().ok();
        }

        cleanup_empty_roots();
        pump.store(false, Ordering::Relaxed);
        crate::logger::write("runner", "INFO", "=== Désinstallation terminée ===");
    });
}

// ── Per-program install ───────────────────────────────────────────────────────

fn install_single(
    name: String,
    release: Option<GithubRelease>,
    branch: String,
    language: String,
    lang_folder: String,
    log: Log,
    options: InstallOptions,
    t: &'static rusty_core::Lang,
    ctx: Context,
) {
    macro_rules! fail {
        ($msg:expr) => {{
            crate::logger::write("runner", "ERROR", &format!("{name}: {}", $msg));
            set_status(&log, &name, InstallStatus::Error($msg));
            ctx.request_repaint();
            return;
        }};
    }

    // ── Start ─────────────────────────────────────────────────────────────────
    // Mise à jour d'un programme déjà installé : les raccourcis suivent `shortcut_mode`.
    let was_installed = paths::read_install_record(&name).is_some();
    action(&log, &name, t.t("log.starting_install").replace("{branch}", &branch));
    set_status(&log, &name, InstallStatus::Downloading(name.clone()));
    ctx.request_repaint();

    // ── 1. Directories ────────────────────────────────────────────────────────
    let install_dir = paths::program_files_dir(&name);
    let appdata_dir = paths::appdata_dir(&name);
    let tmp_dir     = paths::temp_dir(&name);

    crate::logger::write("runner", "INFO", &format!(
        "{name}: install='{}' appdata='{}' tmp='{}'",
        install_dir.display(), appdata_dir.display(), tmp_dir.display()
    ));

    action(&log, &name, t.t("log.creating_install_dir").replace("{path}", &install_dir.display().to_string()));
    if let Err(e) = std::fs::create_dir_all(&install_dir) {
        fail!(format!("mkdir install: {e}"));
    }

    action(&log, &name, t.t("log.creating_data_dir").replace("{path}", &appdata_dir.display().to_string()));
    if let Err(e) = std::fs::create_dir_all(&appdata_dir) {
        fail!(format!("mkdir appdata: {e}"));
    }

    // ── 2. Certificate ────────────────────────────────────────────────────────
    let cert_url = github::certificate_url(&name, &branch);
    action(&log, &name, t.t("log.checking_cert").replace("{url}", &cert_url));
    if certificates::cert_exists(&cert_url) {
        set_status(&log, &name, InstallStatus::Installing(t.t("status.certificate").replace("{name}", &name)));
        ctx.request_repaint();
        action(&log, &name, t.t("log.installing_cert"));
        if let Err(e) = certificates::install_certificate(&cert_url, &name, &tmp_dir) {
            fail!(t.t("err.certificate").replace("{error}", &e.to_string()));
        }
    }

    // ── 3. Binary download (with retry) ──────────────────────────────────────
    action(&log, &name, t.t("log.searching_asset"));
    const MAX_RETRIES: u32 = 3;
    let exe_path = {
        let mut last_err = String::new();
        let mut result: Option<std::path::PathBuf> = None;
        for attempt in 0..=MAX_RETRIES {
            if attempt > 0 {
                let wait = 1u64 << (attempt - 1);
                let retry_msg = t.t("log.retry_attempt")
                    .replace("{n}", &attempt.to_string())
                    .replace("{max}", &MAX_RETRIES.to_string())
                    .replace("{error}", &last_err);
                action(&log, &name, &retry_msg);
                crate::logger::write("runner", "WARN", &format!("{name}: {retry_msg}"));
                action(&log, &name, t.t("log.retry_wait").replace("{n}", &wait.to_string()));
                std::thread::sleep(std::time::Duration::from_secs(wait));
            }
            match download_binary(&name, release.as_ref(), &install_dir, &log, t) {
                Ok(p) => { result = Some(p); break; }
                Err(e) => { last_err = e; }
            }
        }
        match result {
            Some(p) => p,
            None => { fail!(last_err); }
        }
    };
    ctx.request_repaint();

    // ── 4. Language file ──────────────────────────────────────────────────────
    action(&log, &name, t.t("log.copying_lang").replace("{lang}", &language));
    if let Err(e) = copy_lang_file(&name, &branch, &language, &lang_folder, &appdata_dir) {
        crate::logger::write("runner", "WARN",
            &format!("{name}: copie langue '{language}' impossible: {e}"));
    }
    // Les programmes conformes à la charte sont portables : ils lisent leurs réglages
    // dans `<dossier d'installation>/<nom>-data/settings.toml` (rusty_core). On y écrit
    // la langue choisie, sans jamais écraser des réglages déjà présents.
    if let Err(e) = write_language_setting(&install_dir.join(format!("{name}-data")), &language) {
        crate::logger::write("runner", "WARN", &format!("{name}: langue non enregistrée dans les réglages: {e}"));
    }

    // ── 5. Shortcuts ──────────────────────────────────────────────────────────
    set_status(&log, &name, InstallStatus::Installing(t.t("status.shortcuts").replace("{name}", &name)));
    ctx.request_repaint();
    // Chemins des raccourcis écrits ici : ils portent déjà l'icône explicite, mais le shell
    // doit être prévenu (cache d'icônes) ; les autres raccourcis de l'installeur sont corrigés.
    let mut created = Vec::new();
    // Raccourcis existants du programme, même déplacés, renommés, ou visant un ancien
    // emplacement / un ancien nom (refaits vers le nouvel exécutable par le rafraîchissement).
    let scanned = shortcuts::scan();
    let mine = shortcuts::for_app(&scanned, &name, &exe_path);
    let (desktops, starts) = shortcuts::roots();
    let existing = shortcuts::existing_places(&mine, &desktops, &starts);
    let plan = shortcut_plan(was_installed, options.shortcut_mode, (options.desktop_shortcut, options.quicklaunch_shortcut), existing);
    let found: Vec<shortcuts::Found> = mine.iter().map(|(f, _)| f.clone()).collect();
    if !found.is_empty() {
        action(&log, &name, t.t("log.shortcuts_found").replace("{n}", &found.len().to_string()));
    }
    if plan.desktop {
        action(&log, &name, t.t("log.creating_desktop"));
        match shortcuts::create_desktop_shortcut(&name, &exe_path) {
            Ok(lnk) => created.extend(lnk),
            Err(e) => crate::logger::write("runner", "WARN", &format!("{name}: raccourci bureau: {e}")),
        }
    }
    if plan.start_menu {
        action(&log, &name, t.t("log.creating_start"));
        match shortcuts::create_start_menu_shortcut(&name, &exe_path) {
            Ok(lnk) => created.extend(lnk),
            Err(e) => crate::logger::write("runner", "WARN", &format!("{name}: raccourci démarrer: {e}")),
        }
    }
    if plan.refresh {
        // Installation comme mise à jour : l'icône de l'exécutable a pu changer, et les
        // anciens raccourcis sont refaits vers le nouvel exécutable.
        shortcuts::refresh_after_install(&name, &exe_path, &created, &scanned);
    } else {
        action(&log, &name, t.t("log.shortcuts_left"));
    }

    // ── 6. Install record ─────────────────────────────────────────────────────
    action(&log, &name, t.t("log.writing_record"));
    let version = release.as_ref()
        .map(|r| r.tag_name.clone())
        .unwrap_or_else(|| "unknown".to_string());
    let record = paths::InstallRecord {
        version,
        exe_path: exe_path.to_string_lossy().to_string(),
        installed_at: chrono_now(),
    };
    if let Err(e) = paths::write_install_record(&name, &record) {
        crate::logger::write("runner", "WARN", &format!("{name}: install.json: {e}"));
    }

    // Le téléchargement n'est plus utile : on libère le dossier temporaire sans attendre la fermeture.
    let _ = std::fs::remove_dir_all(&tmp_dir);

    set_status(&log, &name, InstallStatus::Done(name.clone()));
    action(&log, &name, t.t("log.install_done"));
    ctx.request_repaint();
}

// ── Per-program uninstall ─────────────────────────────────────────────────────

fn uninstall_single(
    name: String,
    data_choice: DataChoice,
    log: Log,
    t: &'static rusty_core::Lang,
    ctx: Context,
) {
    action(&log, &name, t.t("log.starting_uninstall").replace("{name}", &name));
    set_status(&log, &name, InstallStatus::Installing(t.t("status.uninstalling").replace("{name}", &name)));
    ctx.request_repaint();

    let install_dir = paths::program_files_dir(&name);
    let appdata_dir = paths::appdata_dir(&name);
    let tmp_dir     = paths::temp_dir(&name);

    // Données de l'utilisateur : le jetable (journaux, caches, sauvegardes de mise à jour) part
    // toujours avec le programme ; le reste est conservé, intact, sauf demande contraire
    // (alors le dossier entier va à la corbeille si possible).
    let data = userdata::detect_for_app(&name, &install_dir);
    for item in &data.items {
        let shown = item.path.display().to_string();
        let root = userdata::root_of(&item.path, &install_dir).unwrap_or_default();
        if data_choice == DataChoice::Keep {
            match userdata::purge_disposable(&root, item) {
                Ok(removed) => {
                    for p in removed {
                        action(&log, &name, t.t("log.data_disposable").replace("{path}", &p.display().to_string()));
                    }
                }
                Err(e) => {
                    let msg = t.t("log.cannot_remove").replace("{path}", &shown).replace("{error}", &e.to_string());
                    crate::logger::write("runner", "ERROR", &format!("{name}: {msg}"));
                    action(&log, &name, msg);
                }
            }
            if item.path.exists() {
                action(&log, &name, t.t("log.data_kept").replace("{path}", &shown));
            }
            continue;
        }
        match userdata::remove_item(&root, item) {
            Ok(userdata::Removed::Trash) => action(&log, &name, t.t("log.data_trashed").replace("{path}", &shown)),
            Ok(userdata::Removed::Permanent) => action(&log, &name, t.t("log.data_deleted").replace("{path}", &shown)),
            Err(e) => {
                let msg = t.t("log.cannot_remove").replace("{path}", &shown).replace("{error}", &e.to_string());
                crate::logger::write("runner", "ERROR", &format!("{name}: {msg}"));
                action(&log, &name, msg);
            }
        }
    }

    // Install dir : si des données portables sont conservées, on en retire tout le reste.
    // Linux : programme installé par son paquet .deb (dans /usr/bin) : il se retire par le
    // gestionnaire de paquets (lanceur et icône compris), droits demandés par le système.
    #[cfg(not(windows))]
    if paths::read_install_record(&name).is_some_and(|r| r.exe_path.starts_with("/usr/")) {
        let package = deb_package(&name);
        action(&log, &name, t.t("log.removing").replace("{path}", &package));
        match std::process::Command::new("pkexec").args(["apt-get", "remove", "-y", &package]).status() {
            Ok(s) if s.success() => crate::logger::write("runner", "INFO", &format!("{name}: paquet {package} retiré")),
            Ok(s) => {
                let msg = t.t("log.cannot_remove").replace("{path}", &package).replace("{error}", &format!("apt-get : code {}", s.code().unwrap_or(-1)));
                crate::logger::write("runner", "ERROR", &format!("{name}: {msg}"));
                action(&log, &name, msg);
            }
            Err(e) => {
                let msg = t.t("log.cannot_remove").replace("{path}", &package).replace("{error}", &e.to_string());
                action(&log, &name, msg);
            }
        }
    }

    action(&log, &name, t.t("log.removing").replace("{path}", &install_dir.display().to_string()));
    if install_dir.exists() {
        let kept: Vec<_> = if data_choice == DataChoice::Keep {
            data.items.iter().map(|i| i.path.clone()).filter(|p| p.parent() == Some(install_dir.as_path()) && p.exists()).collect()
        } else {
            Vec::new()
        };
        let result = if kept.is_empty() { std::fs::remove_dir_all(&install_dir) } else { userdata::remove_dir_except(&install_dir, &kept) };
        match result {
            Ok(_) => crate::logger::write("runner", "INFO", &format!("{name}: dossier install supprimé")),
            Err(e) => {
                let msg = t.t("log.cannot_remove")
                    .replace("{path}", &install_dir.display().to_string())
                    .replace("{error}", &e.to_string());
                crate::logger::write("runner", "ERROR", &format!("{name}: {msg}"));
                action(&log, &name, msg);
            }
        }
    } else {
        action(&log, &name, t.t("log.dir_already_removed").replace("{path}", &install_dir.display().to_string()));
    }
    ctx.request_repaint();

    // Shortcuts
    action(&log, &name, t.t("log.removing_shortcuts"));
    // Raccourcis déplacés ou renommés aussi (retrouvés par leur cible).
    if let Some(record) = paths::read_install_record(&name) {
        shortcuts::remove_for_exe(&name, std::path::Path::new(&record.exe_path));
        // Linux, programme installé pour l'utilisateur : lanceur, icônes et lien du paquet.
        #[cfg(not(windows))]
        if !record.exe_path.starts_with("/usr/") {
            super::user_deb::remove(&name, std::path::Path::new(&record.exe_path));
        }
    }
    remove_shortcut_desktop(&name);
    remove_shortcut_start_menu(&name);

    // Tmp
    action(&log, &name, t.t("log.removing").replace("{path}", &tmp_dir.display().to_string()));
    if tmp_dir.exists() { let _ = std::fs::remove_dir_all(&tmp_dir); }

    // AppData : l'enregistrement d'installation et les langues copiées sont à l'installeur ;
    // le reste (données) n'est supprimé que sur demande.
    action(&log, &name, t.t("log.removing").replace("{path}", &appdata_dir.display().to_string()));
    if appdata_dir.exists() {
        if data_choice == DataChoice::Delete {
            if let Err(e) = std::fs::remove_dir_all(&appdata_dir) {
                let msg = t.t("log.cannot_remove")
                    .replace("{path}", &appdata_dir.display().to_string())
                    .replace("{error}", &e.to_string());
                crate::logger::write("runner", "ERROR", &format!("{name}: {msg}"));
                action(&log, &name, msg);
            }
        } else {
            userdata::clean_installer_files(&appdata_dir);
        }
    }

    set_status(&log, &name, InstallStatus::Done(name.clone()));
    action(&log, &name, t.t("log.uninstall_done"));
    ctx.request_repaint();
}

// ── Pre-check phase ───────────────────────────────────────────────────────────

fn run_precheck(programs: &[ProgramInstall], log: &Log, t: &rusty_core::Lang, ctx: &Context) {
    let key: &str = &t.t("precheck.title");

    {
        let mut l = log.lock().unwrap();
        l.insert(0, crate::state::InstallLogEntry {
            app: key.to_string(),
            status: crate::state::InstallStatus::Installing(key.to_string()),
            actions: Vec::new(),
            bytes_done: 0,
            bytes_total: 0,
        });
    }

    // 1. Connectivity
    action(log, key, t.t("precheck.checking_conn"));
    let conn_ms = match crate::github::check_connectivity() {
        Ok(ms) => {
            action(log, key, t.t("precheck.conn_ok").replace("{ms}", &ms.to_string()));
            crate::logger::write("runner", "INFO", &format!("GitHub joignable en {ms}ms"));
            Some(ms)
        }
        Err(e) => {
            action(log, key, t.t("precheck.conn_failed").replace("{error}", &e));
            crate::logger::write("runner", "WARN", &format!("GitHub inaccessible: {e}"));
            None
        }
    };

    // 2. Total download size — also seed bytes_total per program so the progress bar works
    let total_bytes: u64 = programs.iter()
        .filter_map(|(_, release, _, _, _)| release.as_ref())
        .filter_map(|r| github::pick_platform_asset(&r.assets))
        .map(|a| a.size)
        .sum();

    for (prog_name, release, _, _, _) in programs {
        if let Some(rel) = release {
            if let Some(asset) = github::pick_platform_asset(&rel.assets) {
                set_bytes(log, prog_name, 0, asset.size);
            }
        }
    }

    if total_bytes > 0 {
        let msg = t.t("precheck.total_size").replace("{size}", &human_size(total_bytes));
        action(log, key, &msg);
        crate::logger::write("runner", "INFO", &msg);
    }

    // 3. Speed test + ETA
    if conn_ms.is_some() {
        action(log, key, t.t("precheck.speed_test"));
        if let Ok(bps) = estimate_speed_bps() {
            if bps > 0 {
                let msg = t.t("precheck.speed").replace("{speed}", &human_speed(bps));
                action(log, key, &msg);
                crate::logger::write("runner", "INFO", &msg);

                if total_bytes > 0 {
                    let eta_msg = t.t("precheck.eta").replace("{eta}", &format_eta(total_bytes / bps.max(1)));
                    action(log, key, &eta_msg);
                    crate::logger::write("runner", "INFO", &eta_msg);
                }
            }
        }
    }

    set_status(log, key, crate::state::InstallStatus::Done(t.t("precheck.done").to_string()));
    ctx.request_repaint();
    crate::logger::write("runner", "INFO", "Pré-vérification terminée");
}

// ── Binary download ───────────────────────────────────────────────────────────

fn download_binary(
    name: &str,
    release: Option<&GithubRelease>,
    install_dir: &std::path::Path,
    log: &Log,
    t: &rusty_core::Lang,
) -> Result<std::path::PathBuf, String> {
    let release = release.ok_or_else(|| format!("{name}: {}", t.t("log.no_release")))?;

    // Resumability: skip download if the same version is already installed and exe exists.
    if let Some(record) = paths::read_install_record(name) {
        if record.version == release.tag_name {
            let exe = std::path::PathBuf::from(&record.exe_path);
            if exe.exists() {
                let msg = t.t("log.already_installed").replace("{version}", &record.version);
                action(log, name, &msg);
                crate::logger::write("runner", "INFO", &format!("{name}: {msg}"));
                // Mark as fully downloaded for the progress bar.
                if let Some(asset) = github::pick_platform_asset(&release.assets) {
                    set_bytes(log, name, asset.size, asset.size);
                }
                return Ok(exe);
            }
        }
    }

    let asset = github::pick_platform_asset(&release.assets)
        .ok_or_else(|| format!("{name}: {}", t.t("log.no_windows_asset")))?;

    // Somme de contrôle : ligne du binaire dans `SHA256SUMS`, sinon fichier `<binaire>.sha256`.
    let sums_asset = release.assets.iter().find(|a| a.name == github::SUMS_NAME);
    let sha256_asset = release.assets.iter().find(|a| {
        a.name == format!("{}.sha256", asset.name)
            || a.name == format!("{}.sha256sum", asset.name)
    });
    let has_checksum = sums_asset.is_some() || sha256_asset.is_some();

    let asset_msg = t.t("log.asset_info")
        .replace("{asset}", &asset.name)
        .replace("{size}", &human_size(asset.size));
    action(log, name, &asset_msg);
    crate::logger::write("runner", "INFO", &format!(
        "{name}: asset='{}' size={} sha256={}",
        asset.name, human_size(asset.size),
        if has_checksum { "present" } else { "absent" }
    ));

    let tmp_dir = paths::temp_dir(name);
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("{name}: tmp dir: {e}"))?;
    let tmp_path = tmp_dir.join(&asset.name);

    {
        let mut l = log.lock().unwrap();
        if let Some(entry) = l.iter_mut().find(|e| e.app == name) {
            entry.status = InstallStatus::Downloading(format!("{} ({})", name, human_size(asset.size)));
        }
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("suite_install/0.1")
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    let bytes = fetch_bytes(&client, &asset.browser_download_url, name, Some((log, 0)), t)?;

    // Size check
    let expected_size = asset.size;
    let actual_size   = bytes.len() as u64;
    crate::logger::write("runner", "INFO", &format!(
        "{name}: taille attendue={expected_size} reçue={actual_size}"
    ));
    if expected_size > 0 && actual_size != expected_size {
        return Err(t.t("err.size")
            .replace("{name}", name)
            .replace("{expected}", &expected_size.to_string())
            .replace("{actual}", &actual_size.to_string()));
    }
    action(log, name, t.t("log.size_verified").replace("{size}", &human_size(actual_size)));

    // SHA-256 check
    let expected_hex = match (sums_asset, sha256_asset) {
        (Some(sums), _) => {
            action(log, name, t.t("log.sha256_checking"));
            // Réponse déjà en mémoire (lue pour lister la release) : aucune requête de plus.
            let reply = crate::web::text(&sums.browser_download_url)?;
            let sums_text = reply.body.unwrap_or_default();
            Some(crate::web::parse_sha256sums(&sums_text).into_iter()
                .find(|(n, _)| *n == asset.name).map(|(_, h)| h).unwrap_or_default())
        }
        (None, Some(sha_asset)) => {
            action(log, name, t.t("log.sha256_checking"));
            let sha_bytes = fetch_bytes(&client, &sha_asset.browser_download_url, name, None, t)?;
            Some(String::from_utf8_lossy(&sha_bytes).split_whitespace().next().unwrap_or("").to_lowercase())
        }
        (None, None) => None,
    };
    match expected_hex {
        Some(expected_hex) => {
            let mut hasher = Sha256::new();
            hasher.update(&bytes);
            let actual_hex = hex::encode(hasher.finalize());

            crate::logger::write("runner", "INFO", &format!(
                "{name}: SHA-256 attendu={expected_hex} calculé={actual_hex}"
            ));
            if !expected_hex.is_empty() && actual_hex != expected_hex {
                return Err(t.t("err.sha256")
                    .replace("{name}", name)
                    .replace("{expected}", &expected_hex)
                    .replace("{actual}", &actual_hex));
            }
            action(log, name, t.t("log.sha256_ok"));
        }
        None => action(log, name, t.t("log.no_sha256")),
    }

    std::fs::write(&tmp_path, &bytes).map_err(|e| format!("{name}: écriture tmp: {e}"))?;

    // Linux : le paquet .deb s'installe par le système (lanceur du menu et icône compris),
    // avec les droits d'administration demandés par une fenêtre du système. Sans ces droits
    // (mot de passe refusé, compte non autorisé, pkexec absent), il est installé dans le
    // dossier de l'utilisateur (`user_deb`).
    #[cfg(not(windows))]
    if asset.name.ends_with(".deb") {
        action(log, name, t.t("log.copying_to").replace("{path}", "/usr/bin"));
        let system = std::process::Command::new("pkexec").args(["apt-get", "install", "-y", "--allow-downgrades"]).arg(&tmp_path).status();
        let reason = match system {
            Ok(s) if s.success() => return Ok(std::path::PathBuf::from("/usr/bin").join(name)),
            Ok(s) => format!("apt-get : code {}", s.code().unwrap_or(-1)),
            Err(e) => format!("pkexec : {e}"),
        };
        crate::logger::write("runner", "WARN", &format!("{name}: installation système impossible ({reason}), installation pour l'utilisateur"));
        action(log, name, t.t("log.user_install").replace("{path}", &install_dir.display().to_string()));
        return super::user_deb::install(&tmp_path, name, install_dir).map_err(|e| format!("{name}: {e}"));
    }

    let exe_path = if asset.name.ends_with(".zip") {
        action(log, name, t.t("log.extracting_zip"));
        extract_zip(&tmp_path, install_dir, name).map_err(|e| format!("{name}: zip: {e}"))?
    } else {
        let dest = install_dir.join(&asset.name);
        action(log, name, t.t("log.copying_to").replace("{path}", &dest.display().to_string()));
        std::fs::copy(&tmp_path, &dest).map_err(|e| format!("{name}: copie: {e}"))?;
        dest
    };

    Ok(exe_path)
}

/// Nom du paquet Debian d'un programme (`rusty_share` → `rusty-share`), comme le paquet publié.
/// Utilisé sous Linux seulement (testé partout).
#[cfg_attr(windows, allow(dead_code))]
pub fn deb_package(app: &str) -> String {
    app.replace('_', "-")
}

#[cfg(test)]
mod deb_tests {
    #[test]
    fn package_name_matches_the_published_deb() {
        assert_eq!(super::deb_package("rusty_share"), "rusty-share");
        assert_eq!(super::deb_package("suite_install"), "suite-install");
    }
}

// ── Speed test helpers ────────────────────────────────────────────────────────

fn estimate_speed_bps() -> Result<u64, String> {
    crate::web::measure_speed()
}

fn human_speed(bps: u64) -> String {
    if bps < 1024 { format!("{bps} B/s") }
    else if bps < 1024 * 1024 { format!("{:.1} KB/s", bps as f64 / 1024.0) }
    else { format!("{:.1} MB/s", bps as f64 / 1024.0 / 1024.0) }
}

fn format_eta(secs: u64) -> String {
    if secs < 60 { format!("{secs}s") }
    else if secs < 3600 { format!("{}m {:02}s", secs / 60, secs % 60) }
    else { format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60) }
}

// ── Network helpers ───────────────────────────────────────────────────────────

fn fetch_bytes(
    client: &reqwest::blocking::Client,
    url: &str,
    name: &str,
    progress: Option<(&Log, u64)>,
    t: &rusty_core::Lang,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let mut resp = client.get(url).send()
        .map_err(|e| t.t("err.connection").replace("{name}", name).replace("{url}", url).replace("{error}", &e.to_string()))?;
    let status = resp.status();
    crate::logger::write("runner", "HTTP", &format!("{name}: GET {url} -> {status}"));
    if !status.is_success() {
        return Err(t.t("err.http").replace("{name}", name).replace("{status}", &status.to_string()).replace("{url}", url));
    }

    let content_length = resp.content_length().unwrap_or(0);
    let mut buf = Vec::new();
    let mut chunk = [0u8; 65536];

    loop {
        match resp.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some((log, base)) = &progress {
                    let downloaded = base + buf.len() as u64;
                    let total = if content_length > 0 { base + content_length } else { downloaded };
                    set_bytes(log, name, downloaded, total);
                }
            }
            Err(e) => return Err(t.t("err.read").replace("{name}", name).replace("{url}", url).replace("{error}", &e.to_string())),
        }
    }

    Ok(buf)
}

fn copy_lang_file(
    name: &str,
    branch: &str,
    language: &str,
    lang_folder: &str,
    appdata_dir: &std::path::Path,
) -> anyhow::Result<()> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("suite_install/0.1")
        .build()?;

    let candidates: Vec<String> = {
        let mut v = vec![format!("{lang_folder}/{language}")];
        if !language.contains(".default.") {
            v.push(format!("{lang_folder}/EN_en.default.toml"));
        }
        v
    };

    for path in &candidates {
        let url = github::raw_url(name, branch, path);
        crate::logger::write("runner", "INFO", &format!("{name}: langue {url}"));
        let resp = client.get(&url).send()?;
        if resp.status().is_success() {
            let lang_dir = appdata_dir.join("lang");
            std::fs::create_dir_all(&lang_dir)?;
            let bytes = resp.bytes()?;
            let file_name = std::path::Path::new(path).file_name().unwrap_or_default();
            std::fs::write(lang_dir.join(file_name), &bytes)?;
            crate::logger::write("runner", "INFO", &format!(
                "{name}: langue '{}' copiée dans '{}'",
                file_name.to_string_lossy(), lang_dir.display()
            ));
            return Ok(());
        }
        crate::logger::write("runner", "WARN",
            &format!("{name}: {path} absent (HTTP {})", resp.status()));
    }

    anyhow::bail!("aucun fichier de langue pour {name} (cherche: {})", candidates.join(", "))
}

// ── ZIP extraction ────────────────────────────────────────────────────────────

fn extract_zip(
    zip_path: &std::path::Path,
    dest_dir: &std::path::Path,
    app_name: &str,
) -> anyhow::Result<std::path::PathBuf> {
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut exe_path = dest_dir.join(format!("{}.exe", app_name));

    for i in 0..archive.len() {
        let mut zf = archive.by_index(i)?;
        let out = dest_dir.join(zf.name());
        if zf.name().ends_with('/') {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(p) = out.parent() { std::fs::create_dir_all(p)?; }
            let mut outfile = std::fs::File::create(&out)?;
            std::io::copy(&mut zf, &mut outfile)?;
            if zf.name().ends_with(".exe") { exe_path = out.clone(); }
        }
    }
    Ok(exe_path)
}

// ── Raccourcis : décision (logique pure, testée) ─────────────────────────────

/// Ce que l'installation fait des raccourcis.
#[derive(Debug, PartialEq, Eq)]
pub struct ShortcutPlan {
    pub desktop: bool,
    pub start_menu: bool,
    /// Mettre à jour (icône) les raccourcis existants, où qu'ils soient.
    pub refresh: bool,
}

/// `wanted` = cases bureau / menu Démarrer ; `existing` = un raccourci du programme est
/// déjà présent sur le bureau (sous-dossiers compris) / dans le menu Démarrer.
/// Nouvelle installation : cases cochées, sans doublon. Mise à jour : selon le mode.
pub fn shortcut_plan(was_installed: bool, mode: crate::state::ShortcutMode, wanted: (bool, bool), existing: (bool, bool)) -> ShortcutPlan {
    use crate::state::ShortcutMode::*;
    let missing = (wanted.0 && !existing.0, wanted.1 && !existing.1);
    match (was_installed, mode) {
        (false, _) | (true, AddMissing) => ShortcutPlan { desktop: missing.0, start_menu: missing.1, refresh: true },
        (true, UpdateExisting) => ShortcutPlan { desktop: false, start_menu: false, refresh: true },
        (true, Recreate) => ShortcutPlan { desktop: wanted.0, start_menu: wanted.1, refresh: true },
        (true, Leave) => ShortcutPlan { desktop: false, start_menu: false, refresh: false },
    }
}

// ── Shortcut removal ──────────────────────────────────────────────────────────

fn remove_shortcut_desktop(app_name: &str) {
    if let Some(desktop) = dirs::desktop_dir() {
        let lnk = desktop.join(format!("{}.lnk", app_name));
        if lnk.exists() {
            let _ = std::fs::remove_file(&lnk);
            crate::logger::write("runner", "INFO",
                &format!("{app_name}: raccourci bureau supprimé"));
        }
    }
}

fn remove_shortcut_start_menu(app_name: &str) {
    // Start-menu shortcuts only exist on Windows.
    #[cfg(not(windows))]
    let _ = app_name;
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders",
        ) {
            if let Ok(programs_path) = hkcu.get_value::<String, _>("Programs") {
                let lnk = std::path::PathBuf::from(&programs_path)
                    .join("Rusty Suite")
                    .join(format!("{}.lnk", app_name));
                if lnk.exists() {
                    let _ = std::fs::remove_file(&lnk);
                    crate::logger::write("runner", "INFO",
                        &format!("{app_name}: raccourci menu supprimé"));
                }
            }
        }
    }
}

// ── Cleanup ───────────────────────────────────────────────────────────────────

fn cleanup_empty_roots() {
    // AppData\Roaming\rusty-suite (and its .tmp subfolder)
    let base = dirs::data_dir().unwrap_or_default().join("rusty-suite");
    let tmp = base.join(".tmp");
    if tmp.exists() {
        let is_empty = std::fs::read_dir(&tmp)
            .map(|mut d| d.next().is_none()).unwrap_or(false);
        if is_empty { let _ = std::fs::remove_dir(&tmp); }
    }
    if base.exists() {
        let is_empty = std::fs::read_dir(&base)
            .map(|mut d| d.next().is_none()).unwrap_or(false);
        if is_empty {
            let _ = std::fs::remove_dir(&base);
            crate::logger::write("runner", "INFO", "Dossier AppData/rusty-suite vide supprimé");
        }
    }

    // AppData\Local\Programs\rusty-suite  (sentinel parent = that dir)
    // paths::program_files_dir("x") = …\Programs\rusty-suite\x
    let sentinel = paths::program_files_dir("__sentinel__");
    if let Some(rs_dir) = sentinel.parent() {
        if rs_dir.exists() {
            let is_empty = std::fs::read_dir(rs_dir)
                .map(|mut d| d.next().is_none()).unwrap_or(false);
            if is_empty {
                let _ = std::fs::remove_dir(rs_dir);
                crate::logger::write("runner", "INFO",
                    &format!("Dossier Programs/rusty-suite vide supprimé: {}", rs_dir.display()));
                // Try to also remove Programs if now empty
                if let Some(programs_dir) = rs_dir.parent() {
                    let is_empty = std::fs::read_dir(programs_dir)
                        .map(|mut d| d.next().is_none()).unwrap_or(false);
                    if is_empty { let _ = std::fs::remove_dir(programs_dir); }
                }
            }
        }
    }
}

// ── Utilities ─────────────────────────────────────────────────────────────────

fn human_size(bytes: u64) -> String {
    if bytes < 1024 { format!("{bytes} B") }
    else if bytes < 1024 * 1024 { format!("{:.1} KB", bytes as f64 / 1024.0) }
    else { format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0) }
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

/// Écrit la langue choisie dans les réglages d'un programme portable s'ils n'existent pas
/// encore (premier lancement dans la langue de l'installation).
fn write_language_setting(data_dir: &std::path::Path, language: &str) -> std::io::Result<()> {
    let settings = data_dir.join("settings.toml");
    if settings.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(data_dir)?;
    let stem = crate::i18n::stem_of(language);
    std::fs::write(settings, format!("[common]\nlanguage = \"{stem}\"\n"))
}

#[cfg(test)]
mod language_setting_tests {
    use super::write_language_setting;

    #[test]
    fn language_is_written_once() {
        let dir = std::env::temp_dir().join(format!("si_lang_setting_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_language_setting(&dir, "CH_fr.toml").unwrap();
        let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
        assert!(text.contains("language = \"CH_fr\""));
        // Des réglages existants ne sont jamais écrasés.
        write_language_setting(&dir, "DE_de.toml").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("settings.toml")).unwrap(), text);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod shortcut_plan_tests {
    use super::*;
    use crate::state::ShortcutMode::*;

    fn p(desktop: bool, start_menu: bool, refresh: bool) -> ShortcutPlan {
        ShortcutPlan { desktop, start_menu, refresh }
    }

    #[test]
    fn update_keeps_moved_shortcuts_without_duplicates() {
        // Mise à jour, mode par défaut : aucun nouveau raccourci, les existants sont mis à jour.
        assert_eq!(shortcut_plan(true, UpdateExisting, (true, true), (true, false)), p(false, false, true));
        // Raccourci rangé dans un dossier du bureau : pas de second raccourci sur le bureau.
        assert_eq!(shortcut_plan(true, AddMissing, (true, true), (true, false)), p(false, true, true));
        assert_eq!(shortcut_plan(true, Recreate, (true, false), (true, false)), p(true, false, true));
        assert_eq!(shortcut_plan(true, Leave, (true, true), (false, false)), p(false, false, false));
    }

    #[test]
    fn new_installation_follows_the_boxes_without_duplicates() {
        assert_eq!(shortcut_plan(false, Leave, (true, false), (false, false)), p(true, false, true));
        assert_eq!(shortcut_plan(false, UpdateExisting, (true, true), (true, false)), p(false, true, true));
    }
}
