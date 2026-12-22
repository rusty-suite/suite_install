//! Écran 3 — liste des programmes : installer / mettre à jour, ou désinstaller.
//!
//! Un slider choisit l'action (charte : choix à 2 positions). Chaque programme a son
//! slider de sélection ; seules les releases vérifiées installables sont proposées.

use rusty_core::Lang;
use crate::screens::language::{language_label, BASE_LANGUAGES};
use crate::state::{AppState, ListMode, ProgramEntry};
use rusty_ui::{self as ui, ButtonKind, Text, Tone};

/// Renvoie (installer, désinstaller) quand l'utilisateur lance l'action.
pub fn show(ui: &mut egui::Ui, state: &mut AppState, t: &Lang) -> (bool, bool) {
    let mut uninstall_mode = state.list_mode == ListMode::Uninstall;
    ui::card(ui, |ui| {
        ui::setting_row(ui, &t.t("ui.mode_label"), None, |ui| {
            let value = if uninstall_mode { t.t("ui.tab_uninstall") } else { t.t("ui.tab_install") };
            ui::slider2(ui, &mut uninstall_mode, &value);
        });
    });
    state.list_mode = if uninstall_mode { ListMode::Uninstall } else { ListMode::Install };
    match state.list_mode {
        ListMode::Install => (show_install(ui, state, t), false),
        ListMode::Uninstall => (false, show_uninstall(ui, state, t)),
    }
}

/// Nombre de programmes sélectionnés parmi ceux qui passent le filtre.
fn selected_count(programs: &[ProgramEntry], filter: impl Fn(&ProgramEntry) -> bool) -> (usize, usize) {
    let eligible: Vec<&ProgramEntry> = programs.iter().filter(|p| filter(p)).collect();
    (eligible.iter().filter(|p| p.selected).count(), eligible.len())
}

fn set_all(programs: &mut [ProgramEntry], filter: impl Fn(&ProgramEntry) -> bool, value: bool) {
    programs.iter_mut().filter(|p| filter(p)).for_each(|p| p.selected = value);
}

fn installable(p: &ProgramEntry) -> bool {
    p.installable
}

fn installed(p: &ProgramEntry) -> bool {
    p.installed_version.is_some()
}

/// En-tête de liste : titre, compteur, boutons tout sélectionner / désélectionner.
fn list_header(ui: &mut egui::Ui, state: &mut AppState, t: &Lang, filter: fn(&ProgramEntry) -> bool) {
    let (n, total) = selected_count(&state.programs, filter);
    ui.horizontal(|ui| {
        ui.label(Text::Overline.rich(t.t("ui.programs_title")).color(ui::tokens::TEXT_MUTED));
        ui.label(Text::Caption.rich(t.t("ui.n_selected").replace("{n}", &n.to_string()).replace("{total}", &total.to_string())).color(ui::tokens::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui::button(ui, &t.t("ui.deselect_all"), ButtonKind::Quiet).clicked() {
                set_all(&mut state.programs, filter, false);
            }
            if ui::button(ui, &t.t("ui.select_all"), ButtonKind::Quiet).clicked() {
                set_all(&mut state.programs, filter, true);
            }
        });
    });
}

/// Une carte de programmes (installés ou non) avec leur statut et leur interrupteur.
fn program_card(ui: &mut egui::Ui, programs: &mut [ProgramEntry], t: &Lang, filter: impl Fn(&ProgramEntry) -> bool) {
    ui::card(ui, |ui| {
        let n = programs.iter().filter(|p| filter(p)).count();
        for (i, p) in programs.iter_mut().filter(|p| filter(p)).enumerate() {
            let available = p.release.as_ref().map(|r| r.tag_name.clone()).unwrap_or_default();
            // Statut en texte (pas seulement en couleur) : version installée, mise à jour.
            let status = match (&p.installed_version, p.needs_update) {
                (Some(v), true) => format!("{} · {v} → {available}", t.t("ui.badge_update")),
                (Some(v), false) => format!("{} · {v}", t.t("ui.badge_up_to_date")),
                (None, _) => available.clone(),
            };
            let desc = p.repo.description.clone().unwrap_or_default();
            // Langues proposées par le programme (packs présents dans son dépôt).
            let langs = p.languages.iter().map(|l| language_label(l)).collect::<Vec<_>>().join(" · ");
            let help = [status, desc, langs].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("
");
            let value = if p.selected { t.t("value.yes") } else { t.t("value.no") };
            ui::setting_row(ui, &p.repo.name, Some(&help), |ui| {
                ui::slider2(ui, &mut p.selected, &value);
            });
            if i + 1 < n {
                ui::row_separator(ui);
            }
        }
    });
}

fn needs_update(p: &ProgramEntry) -> bool {
    p.installable && p.needs_update
}

fn show_install(ui: &mut egui::Ui, state: &mut AppState, t: &Lang) -> bool {
    if !state.programs.iter().any(installable) {
        ui::banner(ui, Tone::Info, &t.t("no.programs_available"), None);
        return false;
    }
    let mut start = false;

    // État des programmes déjà installés : mises à jour disponibles, ou tout est à jour.
    let updates: Vec<String> = state.programs.iter().filter(|p| needs_update(p)).map(|p| p.repo.name.clone()).collect();
    if !updates.is_empty() {
        ui::banner(ui, Tone::Warning, &t.t("ui.updates_available").replace("{n}", &updates.len().to_string()), Some(&updates.join(" · ")));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Raccourci : seulement les mises à jour, sans toucher aux autres programmes.
            if ui::button(ui, &t.t("ui.update_all_btn"), ButtonKind::Primary).clicked() {
                state.programs.iter_mut().for_each(|p| p.selected = needs_update(p));
                start = true;
            }
        });
    } else if state.programs.iter().any(|p| installable(p) && p.is_installed()) {
        ui::banner(ui, Tone::Success, &t.t("ui.all_up_to_date"), None);
    }
    if start {
        return true;
    }

    list_header(ui, state, t, installable);
    if state.programs.iter().any(|p| installable(p) && p.is_installed()) {
        ui.label(Text::Overline.rich(t.t("ui.installed_title")).color(ui::tokens::TEXT_MUTED));
        program_card(ui, &mut state.programs, t, |p| installable(p) && p.is_installed());
    }
    if state.programs.iter().any(|p| installable(p) && !p.is_installed()) {
        ui.label(Text::Overline.rich(t.t("ui.others_title")).color(ui::tokens::TEXT_MUTED));
        ui.label(Text::Caption.rich(t.t("ui.others_hint")).color(ui::tokens::TEXT_SECONDARY));
        program_card(ui, &mut state.programs, t, |p| installable(p) && !p.is_installed());
    }

    // Options : langue copiée dans les programmes installés, raccourcis.
    let mut all_langs: Vec<String> = BASE_LANGUAGES.iter().map(|(f, _)| f.to_string()).collect();
    for l in &state.common_languages {
        if !all_langs.contains(l) {
            all_langs.push(l.clone());
        }
    }
    let mut lang_idx = all_langs.iter().position(|l| *l == state.install_options.selected_language).unwrap_or(0);
    let labels: Vec<String> = all_langs.iter().map(|l| language_label(l)).collect();
    ui.label(Text::Overline.rich(t.t("ui.options_title")).color(ui::tokens::TEXT_MUTED));
    ui::card(ui, |ui| {
        ui::setting_row(ui, &t.t("ui.language_label"), None, |ui| {
            ui::select(ui, "install_language", &mut lang_idx, &labels);
        });
        ui::row_separator(ui);
        let opts = &mut state.install_options;
        ui::setting_row(ui, &t.t("ui.desktop_label"), None, |ui| {
            let v = if opts.desktop_shortcut { t.t("value.yes") } else { t.t("value.no") };
            ui::slider2(ui, &mut opts.desktop_shortcut, &v);
        });
        ui::row_separator(ui);
        ui::setting_row(ui, &t.t("ui.start_menu_label"), None, |ui| {
            let v = if opts.quicklaunch_shortcut { t.t("value.yes") } else { t.t("value.no") };
            ui::slider2(ui, &mut opts.quicklaunch_shortcut, &v);
        });
        // Programmes déjà installés : que faire de leurs raccourcis (même déplacés) ?
        ui::row_separator(ui);
        let modes = crate::state::ShortcutMode::ALL;
        let labels: Vec<String> = modes.iter().map(|m| shortcut_mode_label(t, *m)).collect();
        let mut idx = modes.iter().position(|m| *m == opts.shortcut_mode).unwrap_or(0);
        ui::setting_row(ui, &t.t("shortcut.mode_label"), Some(&t.t("shortcut.mode_help")), |ui| {
            bounded_select(ui, "shortcut_mode", &mut idx, &labels);
        });
        opts.shortcut_mode = modes[idx];
    });
    state.install_options.selected_language = all_langs[lang_idx].clone();

    let (n, _) = selected_count(&state.programs, installable);
    // Uniquement des mises à jour sélectionnées : le bouton le dit.
    let only_updates = state.programs.iter().filter(|p| p.selected && installable(p)).all(needs_update);
    let label = match (n, only_updates) {
        (0, _) => t.t("no.program_selected"),
        (_, true) => t.t("ui.update_n_programs").replace("{n}", &n.to_string()),
        _ => t.t("ui.install_n_programs").replace("{n}", &n.to_string()),
    };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui::button_enabled(ui, n > 0, &label, ButtonKind::Primary).clicked() {
            start = true;
        }
    });
    start
}

/// Liste déroulante tenue dans la place que `setting_row` réserve au contrôle.
///
/// `ui::select` prend la largeur de son texte : un choix long (« Update the existing ones
/// where they are ») débordait sur le libellé de gauche. Ici le texte affiché est tronqué
/// (« … ») et le choix complet reste lisible au survol et dans la liste ouverte.
fn bounded_select(ui: &mut egui::Ui, id_salt: &str, selected: &mut usize, labels: &[String]) {
    let current = labels.get(*selected).cloned().unwrap_or_default();
    // Le texte tronqué se mesure sur la largeur disponible : on la borne à la place réservée.
    ui.set_max_width(ui::SETTING_CONTROL_WIDTH);
    // Largeur minimale (marge pour la flèche et le cadre) : tous les choix ont la même taille.
    let width = ui::SETTING_CONTROL_WIDTH - 24.0;
    egui::ComboBox::from_id_salt(id_salt)
        .width(width)
        .truncate()
        .selected_text(Text::Body.rich(current.clone()))
        .show_ui(ui, |ui| {
            for (i, l) in labels.iter().enumerate() {
                ui.selectable_value(selected, i, Text::Body.rich(l.clone()));
            }
        })
        .response
        .on_hover_text(current);
}

fn shortcut_mode_label(t: &Lang, m: crate::state::ShortcutMode) -> String {
    use crate::state::ShortcutMode::*;
    match m {
        UpdateExisting => t.t("shortcut.mode_update"),
        AddMissing => t.t("shortcut.mode_missing"),
        Recreate => t.t("shortcut.mode_recreate"),
        Leave => t.t("shortcut.mode_leave"),
    }
}

fn show_uninstall(ui: &mut egui::Ui, state: &mut AppState, t: &Lang) -> bool {
    if !state.programs.iter().any(installed) {
        ui::banner(ui, Tone::Info, &t.t("no.programs_installed"), None);
        return false;
    }
    list_header(ui, state, t, installed);
    ui::card(ui, |ui| {
        let n = state.programs.iter().filter(|p| installed(p)).count();
        for (i, p) in state.programs.iter_mut().filter(|p| installed(p)).enumerate() {
            let version = p.installed_version.clone().unwrap_or_default();
            let dirs = format!(
                "{version}\n{} : {}\n{} : {}",
                t.t("ui.installed_folder"),
                crate::install::paths::program_files_dir(&p.repo.name).display(),
                t.t("data.folder"),
                crate::install::paths::appdata_dir(&p.repo.name).display()
            );
            let value = if p.selected { t.t("value.yes") } else { t.t("value.no") };
            ui::setting_row(ui, &p.repo.name, Some(&dirs), |ui| {
                ui::slider2(ui, &mut p.selected, &value);
            });
            if i + 1 < n {
                ui::row_separator(ui);
            }
        }
    });
    ui::banner(ui, Tone::Warning, &t.t("uninstall.warning"), None);
    let (n, _) = selected_count(&state.programs, installed);
    let label = if n == 0 { t.t("no.program_selected") } else { t.t("uninstall.n_programs").replace("{n}", &n.to_string()) };
    let mut start = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Action destructive : couleurs danger (charte, Button « Destructif »).
        let kind = if n > 0 { ButtonKind::Destructive } else { ButtonKind::Secondary };
        if ui::button_enabled(ui, n > 0, &label, kind).clicked() {
            start = true;
        }
    });
    start
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::GithubRepo;

    fn entry(name: &str, installable: bool, installed: Option<&str>, selected: bool) -> ProgramEntry {
        ProgramEntry {
            repo: GithubRepo { name: name.into(), description: None, default_branch: "main".into() },
            release: None,
            languages: Vec::new(),
            lang_folder: "lang".into(),
            selected,
            installable,
            installed_version: installed.map(str::to_owned),
            needs_update: false,
        }
    }

    #[test]
    fn counts_and_select_all_follow_the_filter() {
        let mut programs = vec![entry("a", true, None, true), entry("b", false, None, true), entry("c", true, Some("v1"), false)];
        assert_eq!(selected_count(&programs, installable), (1, 2));
        set_all(&mut programs, installable, true);
        assert_eq!(selected_count(&programs, installable), (2, 2));
        set_all(&mut programs, installed, false);
        assert_eq!(selected_count(&programs, installed), (0, 1));
        assert!(programs[1].selected, "un programme non installable n'est pas touché");
    }
}
