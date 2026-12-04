// =============================================================================
// Rusty Suite Installer — point d'entrée
//
// Assistant en quatre écrans (langue, licence, programmes, installation) dans la
// page « une tâche » de la charte Rusty Suite. Thème, composants, logo animé,
// langues, journal, réglages et mise à jour de l'installeur viennent de rusty_kit.
// Le chargement de la liste des programmes et l'installation tournent dans des fils
// séparés ; l'interface lit leur état à chaque image.
// =============================================================================
#![windows_subsystem = "windows"]

mod github;
mod i18n;
mod install;
mod logger;
mod screens;
mod state;
mod storage;
mod web;

use eframe::egui::{self, ViewportBuilder};
use install::{paths, runner};
use rusty_core::settings::CommonSettings;
use rusty_core::update::{self, Release};
use rusty_ui::rusty_logo::{Logo, LogoAnim};
use rusty_ui::{self as ui, ButtonKind, ChromeAction, Text, Tone};
use serde::{Deserialize, Serialize};
use state::{AppState, InstallStatus, ProgramEntry, Screen};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock};

/// Identité de l'installeur (version et licence lues depuis Cargo.toml).
pub const APP_ID: &str = "suite_install";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LICENSE: &str = env!("CARGO_PKG_LICENSE");
const REPOSITORY: &str = "https://github.com/rusty-suite/suite_install";

/// Dossier de données durables de l'installeur, dans le profil de l'utilisateur
/// (réglages, langues, journal, mise à jour) : rien n'est créé à côté de l'exécutable.
/// Voir `storage.rs` pour l'inventaire et les raisons de ce choix.
pub fn data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| storage::data_dir(APP_ID)).clone()
}

fn user_agent() -> String {
    format!("{APP_ID}/{VERSION}")
}

/// Réglages persistants de l'installeur.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    common: CommonSettings,
    /// Raccourcis lors d'une mise à jour (voir `state::ShortcutMode`).
    #[serde(default)]
    shortcut_mode: state::ShortcutMode,
}

fn main() -> eframe::Result<()> {
    // Dossier temporaire de l'exécution (téléchargements) : supprimé quand `main` rend
    // la main ; les restes d'une exécution interrompue sont nettoyés ici.
    let temp_guard = storage::TempGuard::new();
    // Ancien dossier `suite_install-data` à côté de l'exécutable : migré puis supprimé,
    // avant l'ouverture du journal pour ne pas le recréer.
    if let Some(legacy) = storage::legacy_dir(APP_ID) {
        storage::migrate_legacy(&legacy, &data_dir());
    }
    storage::remove_legacy_downloads();
    logger::init();
    rusty_core::lang::install_local(i18n::PACKS, &data_dir(), VERSION);
    let rolled_back = match update::startup(&data_dir(), VERSION) {
        update::Startup::Relaunched => return Ok(()),
        update::Startup::RolledBack(v) => Some(v),
        update::Startup::Normal => None,
    };
    update::mark_healthy_later(data_dir());
    // Icônes de raccourcis restées en cache après une mise à jour : correction en arrière-plan.
    std::thread::spawn(install::shortcuts::refresh_installed_at_startup);

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Rusty Suite Installer")
            // Linux (Wayland) : identifiant = nom du lanceur du paquet (.desktop), pour que le
            // dock et la barre des tâches affichent le logo du programme.
            .with_app_id("suite_install")
            .with_inner_size([780.0, 560.0])
            .with_min_inner_size([600.0, 460.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/img/logo-app-256.png")).unwrap_or_default()),
        // Centrée, 560 pt de haut : la fenêtre reste au-dessus de la barre des tâches
        // sur un écran 1080p à 150 % (le centrage ignore la barre des tâches).
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native("Rusty Suite Installer", options, Box::new(move |cc| Ok(Box::new(InstallerApp::new(cc, rolled_back)))));
    drop(temp_guard);
    result
}

struct LoadedPrograms {
    programs: Vec<ProgramEntry>,
    /// GitHub a limité les requêtes en cours de chargement : la liste est partielle.
    rate_limited: bool,
    common_languages: Vec<String>,
}

/// Programmes à désinstaller et données trouvées, le temps que l'utilisateur choisisse.
struct PendingUninstall {
    names: Vec<String>,
    data: Vec<install::userdata::UserData>,
    decisions: install::decisions::Decisions,
    open: bool,
}

/// Programmes ouverts trouvés avant une mise à jour, le temps que l'utilisateur choisisse.
struct PendingRunning {
    running: Vec<install::running::Running>,
    open: bool,
}

struct InstallerApp {
    state: AppState,
    log: runner::Log,
    load_handle: Option<std::thread::JoinHandle<Result<LoadedPrograms, String>>>,
    // Charte : logo animé, notifications, clavier, fenêtres communes, mise à jour.
    logo: Logo,
    toasts: ui::Toasts,
    zones: ui::Zones,
    settings: Settings,
    shown_language: String,
    show_settings: bool,
    show_language: bool,
    show_about: bool,
    /// Désinstallation en attente du choix de l'utilisateur sur ses données (dialogue ouvert).
    pending_uninstall: Option<PendingUninstall>,
    pending_running: Option<PendingRunning>,
    show_update: bool,
    online: Option<bool>,
    net_rx: Option<Receiver<bool>>,
    update: Option<Release>,
    update_rx: Option<Receiver<Result<Option<Release>, String>>>,
    install_rx: Option<Receiver<Result<(), String>>>,
    finished_logged: bool,
    /// Chargement réussi, en attente de la fin de l'affichage du résultat par le logo.
    load_done: bool,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>, rolled_back: Option<String>) -> Self {
        ui::install(&cc.egui_ctx);
        let settings: Settings = rusty_core::settings::load(&data_dir());
        let mut state = AppState::default();
        // Langue de l'installeur : choix mémorisé, sinon langue du système.
        let stem = if settings.common.language.is_empty() { rusty_core::lang::system_stem().to_string() } else { settings.common.language.clone() };
        if let Some((file, _)) = screens::language::BASE_LANGUAGES.iter().find(|(_, s)| *s == stem) {
            state.install_options.selected_language = file.to_string();
        }
        state.install_options.shortcut_mode = settings.shortcut_mode;
        let mut logo = Logo::new(LogoAnim::Loading);
        logo.play_launch(0.0);
        let mut app = Self {
            state,
            log: Arc::new(Mutex::new(Vec::new())),
            load_handle: None,
            logo,
            toasts: ui::Toasts::default(),
            zones: ui::Zones::default(),
            settings,
            shown_language: String::new(),
            show_settings: false,
            show_language: false,
            show_about: false,
            pending_uninstall: None,
            pending_running: None,
            show_update: false,
            online: None,
            net_rx: Some(rusty_core::net::check_in_background(user_agent())),
            update: None,
            update_rx: None,
            install_rx: None,
            finished_logged: false,
            load_done: false,
        };
        app.apply_language(&cc.egui_ctx);
        if let Some(v) = rolled_back {
            let t = app.t();
            let text = t.lang.tf("kit.update_restored_text", &[("version", &v)]);
            app.toasts.push(Tone::Warning, t.lang.t("kit.update_restored"), text);
        }
        app.start_loading(0.0);
        app
    }

    fn t(&self) -> &'static i18n::Translations {
        i18n::get(&self.state.install_options.selected_language)
    }

    /// Met à jour les textes des composants communs quand la langue choisie change.
    fn apply_language(&mut self, ctx: &egui::Context) {
        if self.shown_language == self.state.install_options.selected_language {
            return;
        }
        self.shown_language = self.state.install_options.selected_language.clone();
        let t = self.t();
        ui::set_texts(ctx, ui::KitTexts::from_lookup(|k| t.lang.t(k)));
        let stem = i18n::stem_of(&self.shown_language).to_string();
        if self.settings.common.language != stem {
            self.settings.common.language = stem;
            self.save_settings();
        }
    }

    fn save_settings(&self) {
        if let Err(e) = rusty_core::settings::save(&data_dir(), &self.settings) {
            logger::write("main", "WARN", &format!("Réglages non enregistrés : {e}"));
        }
    }

    fn start_loading(&mut self, now: f64) {
        self.state.screen = Screen::Loading;
        self.state.loading_error = None;
        self.logo.start(now);
        self.load_handle = Some(std::thread::spawn(load_programs));
    }

    fn poll_loading(&mut self, now: f64) {
        if !self.load_handle.as_ref().map(|h| h.is_finished()).unwrap_or(false) {
            return;
        }
        let Some(handle) = self.load_handle.take() else { return };
        let t = self.t();
        match handle.join().unwrap_or_else(|_| Err(t.err_loading_thread.clone())) {
            Ok(loaded) => {
                logger::write("main", "INFO", &format!("Chargement OK: {} programme(s), {} langue(s) GitHub", loaded.programs.len(), loaded.common_languages.len()));
                if loaded.rate_limited {
                    // Message clair : réessayer plus tard ; les programmes déjà résolus restent installables.
                    self.toasts.push(Tone::Warning, t.warn_rate_limit_title.clone(), t.warn_rate_limit_partial.clone());
                }
                self.state.programs = loaded.programs;
                self.state.common_languages = loaded.common_languages;
                // L'écran suivant s'ouvre après la pause du logo (`Logo::showing`), pour qu'on voie le succès.
                self.load_done = true;
                self.logo.finish(true, now);
            }
            Err(e) => {
                logger::write("main", "ERROR", &format!("Chargement échoué: {e}"));
                // Limite GitHub : message traduit (la réponse brute contient l'adresse IP).
                let e = if github::is_rate_limited_error(&e) { t.err_rate_limit.clone() } else { e };
                self.state.loading_error = Some(e);
                self.logo.finish(false, now);
            }
        }
    }

    /// Bouton « Installer » : si des programmes à mettre à jour sont ouverts, on demande d'abord
    /// s'il faut les fermer ; sinon l'installation démarre tout de suite.
    fn start_installation(&mut self, ctx: egui::Context, now: f64) {
        let updated: Vec<String> = self.state.programs.iter().filter(|p| p.selected && p.installable && p.installed_version.is_some()).map(|p| p.repo.name.clone()).collect();
        let running = if updated.is_empty() { Vec::new() } else { install::running::detect(&updated) };
        if running.is_empty() {
            self.run_installation(ctx, now, Vec::new());
        } else {
            logger::write("main", "INFO", &format!("Programmes ouverts avant la mise à jour : {}", running.iter().map(|r| r.app.as_str()).collect::<Vec<_>>().join(", ")));
            self.pending_running = Some(PendingRunning { running, open: true });
        }
    }

    /// Fenêtre « programmes ouverts » : fermer, ignorer (la mise à jour s'appliquera au
    /// prochain démarrage du programme) ou annuler.
    fn running_dialog(&mut self, ctx: &egui::Context, now: f64) {
        let Some(mut pending) = self.pending_running.take() else { return };
        let t = self.t();
        let mut names: Vec<&str> = pending.running.iter().map(|r| r.app.as_str()).collect();
        names.dedup();
        let (mut close, mut ignore, mut cancel) = (false, false, false);
        ui::dialog(
            ctx,
            "running_programs",
            ui::icons::phosphor::WARNING,
            &t.running_title,
            &mut pending.open,
            |ui_| {
                ui_.label(Text::Body.rich(&t.running_text).color(ui::tokens::TEXT_SECONDARY));
                for n in &names {
                    ui_.label(Text::BodyStrong.rich(format!("• {n}")).color(ui::tokens::TEXT_PRIMARY));
                }
                ui_.add_space(ui::tokens::SPACE_2);
                ui_.label(Text::Caption.rich(&t.running_help).color(ui::tokens::TEXT_MUTED));
            },
            |ui_| {
                if ui::button(ui_, &t.running_close, ButtonKind::Primary).clicked() {
                    close = true;
                }
                if ui::button(ui_, &t.running_ignore, ButtonKind::Secondary).clicked() {
                    ignore = true;
                }
                if ui::button(ui_, &t.cancel_btn, ButtonKind::Quiet).clicked() {
                    cancel = true;
                }
            },
        );
        if close {
            self.run_installation(ctx.clone(), now, pending.running);
        } else if ignore {
            self.run_installation(ctx.clone(), now, Vec::new());
        } else if !cancel && pending.open {
            self.pending_running = Some(pending);
        }
    }

    /// Lance l'installation ; `close` : programmes ouverts à fermer d'abord (dans le fil
    /// d'installation, pour que la fenêtre reste fluide).
    fn run_installation(&mut self, ctx: egui::Context, now: f64, close: Vec<install::running::Running>) {
        logger::write("main", "INFO", "=== Démarrage de l'installation ===");
        self.state.screen = Screen::Installing;
        self.state.is_uninstall = false;
        self.finished_logged = false;
        let to_install: Vec<_> = self
            .state
            .programs
            .iter()
            .filter(|p| p.selected && p.installable)
            .map(|p| (p.repo.name.clone(), p.release.clone(), p.repo.default_branch.clone(), self.state.install_options.selected_language.clone(), p.lang_folder.clone()))
            .collect();
        self.reset_log(to_install.iter().map(|(n, ..)| n.clone()).collect());
        self.logo.set_anim(LogoAnim::Loading, now);
        self.logo.start(now);
        let lang = self.state.install_options.selected_language.clone();
        let (options, log) = (self.state.install_options.clone(), Arc::clone(&self.log));
        std::thread::spawn(move || {
            for r in &close {
                if let Err(e) = install::running::close(r) {
                    logger::write("main", "WARN", &e);
                }
            }
            runner::install_programs(to_install, options, log, lang, ctx);
        });
    }

    /// Point d'entrée du bouton « Désinstaller » : si des données de l'utilisateur existent,
    /// on demande quoi en faire avant de commencer ; sinon on désinstalle directement.
    fn start_uninstallation(&mut self, ctx: egui::Context, now: f64) {
        let names: Vec<String> = self.state.programs.iter().filter(|p| p.selected && p.installed_version.is_some()).map(|p| p.repo.name.clone()).collect();
        if names.is_empty() {
            return;
        }
        let data: Vec<_> = names
            .iter()
            .map(|n| install::userdata::detect_for_app(n, &paths::program_files_dir(n)))
            .filter(|d| !d.items.is_empty())
            .collect();
        let decisions = install::decisions::Decisions::new(&data);
        if decisions.is_empty() {
            // Rien d'important : le jetable est retiré avec le programme, sans question.
            self.run_uninstallation(decisions.plan(&names), ctx, now);
        } else {
            self.pending_uninstall = Some(PendingUninstall { names, data, decisions, open: true });
        }
    }

    fn run_uninstallation(&mut self, plan: Vec<(String, install::userdata::DataChoice)>, ctx: egui::Context, now: f64) {
        let names: Vec<String> = plan.iter().map(|(n, _)| n.clone()).collect();
        logger::write("main", "INFO", &format!("=== Désinstallation : {plan:?} ==="));
        self.state.screen = Screen::Installing;
        self.state.is_uninstall = true;
        self.finished_logged = false;
        self.reset_log(names);
        self.logo.start(now);
        let lang = self.state.install_options.selected_language.clone();
        runner::uninstall_programs(plan, Arc::clone(&self.log), lang, ctx);
    }

    /// Dialogue des données ; lance la désinstallation une fois le choix fait.
    fn data_dialog(&mut self, ctx: &egui::Context, now: f64) {
        use screens::data_dialog::{show, Outcome};
        let Some(mut pending) = self.pending_uninstall.take() else { return };
        match show(ctx, &mut pending.open, &pending.data, &mut pending.decisions, self.t()) {
            Outcome::Pending => self.pending_uninstall = Some(pending),
            Outcome::Cancelled => {}
            Outcome::Chosen => self.run_uninstallation(pending.decisions.plan(&pending.names), ctx.clone(), now),
        }
    }

    fn reset_log(&self, names: Vec<String>) {
        let mut l = self.log.lock().unwrap();
        l.clear();
        for app in names {
            l.push(state::InstallLogEntry { app, status: InstallStatus::Pending, actions: Vec::new(), bytes_done: 0, bytes_total: 0 });
        }
    }

    /// Réseau, puis vérification de mise à jour de l'installeur lui-même.
    fn poll_background(&mut self, ctx: &egui::Context) {
        if let Some(online) = self.net_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.net_rx = None;
            self.online = Some(online);
            if online && self.settings.common.check_updates {
                let (tx, rx) = mpsc::channel();
                let dir = data_dir();
                std::thread::spawn(move || {
                    let _ = tx.send(match update::check_throttled(&dir, APP_ID, APP_ID, VERSION, &user_agent()) {
                        update::UpdateStatus::Available(r) => Ok(Some(r)),
                        update::UpdateStatus::UpToDate => Ok(None),
                        update::UpdateStatus::RateLimited => Err("limite de requêtes GitHub (mise à jour)".to_string()),
                        update::UpdateStatus::Failed(e) => Err(e),
                    });
                });
                self.update_rx = Some(rx);
            }
        }
        if let Some(result) = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_rx = None;
            match result {
                Ok(release) => self.update = release,
                Err(e) => logger::write("update", "WARN", &format!("Vérification impossible : {e}")),
            }
        }
        if let Some(result) = self.install_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.install_rx = None;
            match result {
                Ok(()) => {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    self.show_update = false;
                    let title = self.t().lang.t("kit.update_failed");
                    self.toasts.push(Tone::Error, title, e);
                }
            }
        }
    }

    fn start_self_update(&mut self) {
        let Some(release) = self.update.clone() else { return };
        let checksum_text = self.t().lang.t("kit.update_checksum");
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let r = update::install(&release, VERSION, &data_dir(), &user_agent()).map_err(|e| match e {
                update::UpdateError::Checksum => checksum_text,
                other => other.to_string(),
            });
            let _ = tx.send(r);
        });
        self.install_rx = Some(rx);
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        self.zones.begin_frame(ctx);
        self.poll_loading(now);
        if self.load_done && !self.logo.showing(now) {
            self.load_done = false;
            self.state.screen = Screen::LanguageSelect;
        }
        self.poll_background(ctx);
        self.apply_language(ctx);
        let t = self.t();

        let info = ui::AppInfo { name: t.app_title.clone(), description: t.app_description.clone(), version: VERSION.into() };
        let code = t.lang.code();
        let mut action = ui::app_header(ctx, &mut self.logo, &info, &code);
        let languages = t.lang.tf("kit.languages_count", &[("count", &screens::language::BASE_LANGUAGES.len().to_string())]);
        let update_version = self.update.as_ref().map(|r| r.version.clone());
        let a = ui::status_bar(ctx, &ui::StatusInfo { online: self.online, languages: &languages, update: update_version.as_deref(), version: VERSION });
        if a != ChromeAction::None {
            action = a;
        }
        match action {
            ChromeAction::Settings => self.show_settings = true,
            ChromeAction::Language => self.show_language = true,
            ChromeAction::About => self.show_about = true,
            ChromeAction::Update => self.show_update = true,
            ChromeAction::None => {}
        }

        let mut start_install = false;
        let mut start_uninstall = false;
        let mut close = false;
        let mut retry = false;
        ui::content(ctx, true, |ui| match self.state.screen.clone() {
            Screen::Loading => {
                ui.add_space(ui::tokens::SPACE_8);
                ui.vertical_centered(|ui| {
                    let mut big = Logo::new(LogoAnim::Loading);
                    if self.state.loading_error.is_none() {
                        big.start(0.0);
                    }
                    rusty_ui::rusty_logo::ui::logo(ui, &mut big, 96.0);
                    ui.label(Text::Body.rich(&t.loading).color(ui::tokens::TEXT_SECONDARY));
                });
                if let Some(err) = &self.state.loading_error {
                    screens::error_box::show(ui, "loading", &t.loading_error.replace("{error}", "").trim_end_matches([' ', ':']).to_string(), err, &t.copy_btn, &t.copied);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui::button(ui, &t.lang.t("kit.retry"), ButtonKind::Primary).clicked() {
                            retry = true;
                        }
                    });
                }
            }
            Screen::LanguageSelect => {
                let extra = self.state.common_languages.clone();
                if screens::language::show(ui, &mut self.state.install_options.selected_language, &extra, t) {
                    self.state.screen = Screen::Eula;
                }
            }
            Screen::Eula => {
                if screens::eula::show(ui, &mut self.state.eula_accepted, t) {
                    self.state.screen = Screen::ProgramList;
                }
            }
            Screen::ProgramList => {
                (start_install, start_uninstall) = screens::program_list::show(ui, &mut self.state, t);
                // Mode des raccourcis mémorisé pour les prochaines mises à jour.
                if self.state.install_options.shortcut_mode != self.settings.shortcut_mode {
                    self.settings.shortcut_mode = self.state.install_options.shortcut_mode;
                    self.save_settings();
                }
            }
            Screen::Installing => {
                let log = self.log.lock().unwrap().clone();
                let all_done = !log.is_empty() && log.iter().all(|e| matches!(e.status, InstallStatus::Done(_) | InstallStatus::Error(_)));
                if all_done && !self.finished_logged {
                    self.finished_logged = true;
                    let ok = log.iter().all(|e| matches!(e.status, InstallStatus::Done(_)));
                    self.logo.finish(ok, now);
                }
                close = screens::installing::show(ui, &log, all_done, self.state.is_uninstall, t);
            }
            Screen::Done => {}
        });
        if retry {
            self.start_loading(now);
        }
        if start_install {
            self.start_installation(ctx.clone(), now);
        }
        if start_uninstall {
            self.start_uninstallation(ctx.clone(), now);
        }
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.windows(ctx);
        self.data_dialog(ctx, now);
        self.running_dialog(ctx, now);
        self.toasts.show(ctx);
        self.zones.end_frame(ctx);
        if matches!(self.state.screen, Screen::Loading | Screen::Installing) || self.net_rx.is_some() || self.update_rx.is_some() || self.load_done {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        update::mark_healthy(&data_dir());
    }
}

impl InstallerApp {
    /// Fenêtres communes : paramètres, langue, à propos, mise à jour.
    fn windows(&mut self, ctx: &egui::Context) {
        let t = self.t();
        let tr = |k: &str| t.lang.t(k);

        // Paramètres : mises à jour automatiques, journal, à propos.
        let mut open = self.show_settings;
        let mut check = self.settings.common.check_updates;
        let (mut about, mut log) = (false, false);
        ui::dialog(ctx, "settings", ui::icons::GEAR, &tr("kit.settings"), &mut open, |ui| {
            ui::setting_row(ui, &t.lang.t("ui.check_updates"), None, |ui| {
                let v = if check { t.value_yes.clone() } else { t.value_no.clone() };
                ui::slider2(ui, &mut check, &v);
            });
        }, |ui| {
            if ui::button(ui, &tr("kit.about"), ButtonKind::Secondary).clicked() {
                about = true;
            }
            if ui::button(ui, &tr("kit.open_log"), ButtonKind::Quiet).clicked() {
                log = true;
            }
        });
        self.show_settings = open;
        if check != self.settings.common.check_updates {
            self.settings.common.check_updates = check;
            self.save_settings();
        }
        if about {
            self.show_about = true;
        }
        if log {
            if let Some(p) = logger::path() {
                ui::open_path(&p.display().to_string());
            }
        }

        // Langue de l'installeur (les mêmes langues de base que les programmes).
        let languages: Vec<(String, String)> = screens::language::BASE_LANGUAGES.iter().map(|(_, s)| (s.to_string(), rusty_core::lang::language_name(i18n::PACKS, s))).collect();
        let folder = data_dir().join("lang").display().to_string();
        let current = i18n::stem_of(&self.state.install_options.selected_language).to_string();
        if let Some(stem) = ui::language_window(ctx, &mut self.show_language, &tr, &current, &languages, &folder) {
            if let Some((file, _)) = screens::language::BASE_LANGUAGES.iter().find(|(_, s)| *s == stem) {
                self.state.install_options.selected_language = file.to_string();
            }
        }

        let info = ui::AppInfo { name: t.app_title.clone(), description: t.app_description.clone(), version: VERSION.into() };
        ui::about_window(ctx, &mut self.show_about, &tr, &info, LICENSE, REPOSITORY, "rusty-suite");

        if let Some(v) = self.update.as_ref().map(|r| r.version.clone()) {
            let installing = self.install_rx.is_some();
            if ui::update_window(ctx, &mut self.show_update, &tr, &v, installing) == ui::UpdateChoice::Install && !installing {
                self.start_self_update();
            }
        }
    }
}

/// Liste les programmes de la suite, vérifie leur release et leurs langues (fil séparé).
/// Si GitHub limite les requêtes en route, on s'arrête et on garde les programmes déjà
/// résolus (`rate_limited`) ; l'erreur n'est renvoyée que si rien n'a pu être résolu.
fn load_programs() -> Result<LoadedPrograms, String> {
    web::reset();
    let repos = github::fetch_org_repos();
    let base_languages: Vec<&str> = screens::language::BASE_LANGUAGES.iter().map(|(f, _)| *f).collect();
    let mut programs = Vec::new();
    let mut all_languages: BTreeSet<String> = BTreeSet::new();
    let mut rate_limited = false;

    for repo in repos {
        let installed = paths::read_install_record(&repo.name);
        if rate_limited {
            // Limite atteinte : on ne questionne plus GitHub, mais un programme déjà installé
            // reste listé pour pouvoir le désinstaller.
            if installed.is_some() {
                let installed_version = installed.map(|r| r.version);
                programs.push(ProgramEntry { repo, release: None, languages: Vec::new(), lang_folder: "lang".into(), selected: false, installable: false, installed_version, needs_update: false });
            }
            continue;
        }
        let mut release = match github::fetch_latest_release(&repo.name) {
            Ok(r) => r,
            Err(e) => {
                logger::write("main", "WARN", &format!("{}: lecture release impossible: {e}", repo.name));
                None
            }
        };
        let installable = match release.as_mut() {
            Some(rel) => match github::verify_release_installable(&repo.name, rel) {
                Ok(()) => true,
                Err(reason) => {
                    logger::write("main", "WARN", &format!("{}: non installable - {reason}", repo.name));
                    false
                }
            },
            None => false,
        };
        // Limite atteinte pendant ce dépôt : son état est incertain, on ne le liste pas
        // comme « non installable » (sauf s'il est déjà installé).
        if web::is_limited() {
            rate_limited = true;
            if installed.is_some() {
                let installed_version = installed.map(|r| r.version);
                programs.push(ProgramEntry { repo, release: None, languages: Vec::new(), lang_folder: "lang".into(), selected: false, installable: false, installed_version, needs_update: false });
            }
            continue;
        }
        // Les dépôts sans programme installable (bibliothèque, site) ne sont pas listés.
        if !installable && installed.is_none() {
            continue;
        }
        let (languages, lang_folder) = github::fetch_language_files(&repo.name, &repo.default_branch, &base_languages).unwrap_or_else(|e| {
            logger::write("main", "WARN", &format!("{}: langues introuvables: {e}", repo.name));
            (Vec::new(), "lang".to_string())
        });
        rate_limited = web::is_limited();
        all_languages.extend(languages.iter().cloned());
        let installed_version = installed.as_ref().map(|r| r.version.clone());
        let needs_update = match (&installed_version, &release) {
            (Some(iv), Some(rel)) => installable && state::is_newer(&rel.tag_name, iv),
            _ => false,
        };
        programs.push(ProgramEntry { repo, release, languages, lang_folder, selected: installable, installable, installed_version, needs_update });
    }

    state::default_selection(&mut programs);
    if rate_limited && !programs.iter().any(|p| p.installable) {
        return Err(web::RATE_LIMITED.to_string());
    }
    let mut common_languages: Vec<String> = all_languages.into_iter().collect();
    common_languages.sort_by(|a, b| b.contains(".default.").cmp(&a.contains(".default.")).then(a.cmp(b)));
    Ok(LoadedPrograms { programs, rate_limited, common_languages })
}
