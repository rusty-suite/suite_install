//! Écran 4 — installation ou désinstallation en cours, puis résumé.
//!
//! La progression vient du journal partagé avec le fil d'installation (`InstallLogEntry`) :
//! barre de progression cliquable qui déroule les actions (charte, ProgressBar), une ligne
//! de statut par programme, et une bannière de résultat à la fin. Le logo animé de
//! l'en-tête suit le même statut (piloté par main.rs).

use rusty_core::Lang;
use crate::state::{InstallLogEntry, InstallStatus};
use rusty_ui::{self as ui, ButtonKind, Text, Tone};

/// Taille lisible (unités internationales, utilisées aussi dans les messages d'installation).
pub fn human_size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// Avancement global : octets si connus, sinon programmes terminés.
pub fn progress(log: &[InstallLogEntry]) -> (f32, usize, usize) {
    let done = log.iter().filter(|e| matches!(e.status, InstallStatus::Done(_) | InstallStatus::Error(_))).count();
    let total = log.len();
    let total_bytes: u64 = log.iter().map(|e| e.bytes_total).sum();
    let done_bytes: u64 = log.iter().map(|e| e.bytes_done).sum();
    let fraction = if done == total && total > 0 {
        1.0
    } else if total_bytes > 0 {
        (done_bytes as f32 / total_bytes as f32).clamp(0.0, 0.99)
    } else if total > 0 {
        done as f32 / total as f32
    } else {
        0.0
    };
    (fraction, done, total)
}

/// Renvoie `true` quand l'utilisateur ferme l'installeur à la fin.
pub fn show(ui: &mut egui::Ui, log: &[InstallLogEntry], all_done: bool, is_uninstall: bool, t: &Lang) -> bool {
    let errors = log.iter().filter(|e| matches!(e.status, InstallStatus::Error(_))).count();
    // Le titre ne dit « terminé » que si tout a réussi.
    let title = match (all_done, errors > 0, is_uninstall) {
        (true, true, _) => &t.t("ui.finished_with_errors"),
        (true, false, true) => &t.t("uninstall.done"),
        (true, false, false) => &t.t("ui.install_done"),
        (false, _, true) => &t.t("ui.uninstalling"),
        (false, _, false) => &t.t("ui.installing"),
    };
    ui.label(Text::Heading.rich(title).color(ui::tokens::TEXT_PRIMARY));

    let (fraction, done, total) = progress(log);
    let label = t.t("ui.n_steps_done").replace("{n}", &done.to_string()).replace("{total}", &total.to_string());
    let bytes: u64 = log.iter().map(|e| e.bytes_done).sum();
    let right = if bytes > 0 { human_size(bytes) } else { format!("{:.0} %", fraction * 100.0) };
    // Détail de la barre : actions du programme en cours (les plus récentes en dernier).
    let steps: Vec<ui::Step> = log
        .iter()
        .filter(|e| matches!(e.status, InstallStatus::Downloading(_) | InstallStatus::Installing(_)))
        .flat_map(|e| {
            let n = e.actions.len();
            e.actions.iter().enumerate().skip(n.saturating_sub(8)).map(move |(i, a)| ui::Step {
                label: format!("{} - {a}", e.app),
                time: None,
                state: if i + 1 == n { ui::StepState::Current } else { ui::StepState::Done },
            })
        })
        .collect();
    ui::progress_bar(ui, "install_progress", fraction, &label, &right, &steps);

    ui::card(ui, |ui| {
        for (i, entry) in log.iter().enumerate() {
            status_row(ui, entry, t);
            if i + 1 < log.len() {
                ui::row_separator(ui);
            }
        }
    });

    let mut close = false;
    if all_done {
        if errors == 0 {
            ui::banner(ui, Tone::Success, title, None);
        } else {
            let ok = log.len() - errors;
            let text = t.t("ui.result_counts").replace("{ok}", &ok.to_string()).replace("{errors}", &errors.to_string());
            ui::banner(ui, Tone::Error, title, Some(&text));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui::button(ui, &t.t("ui.close_btn"), ButtonKind::Primary).clicked() {
                close = true;
            }
        });
    }
    close
}

/// Ligne d'un programme : icône et texte de statut (jamais la couleur seule), dernière
/// action en cours.
fn status_row(ui: &mut egui::Ui, entry: &InstallLogEntry, t: &Lang) {
    let (icon, color, text) = match &entry.status {
        InstallStatus::Pending => (ui::icons::INFO, ui::tokens::TEXT_MUTED, String::new()),
        InstallStatus::Downloading(msg) => (ui::icons::DOWNLOAD, ui::tokens::PROGRESS, msg.clone()),
        InstallStatus::Installing(msg) => (ui::icons::REFRESH, ui::tokens::WARNING, msg.clone()),
        InstallStatus::Done(_) => (ui::icons::CHECK, ui::tokens::SUCCESS, if entry.bytes_done > 0 { human_size(entry.bytes_done) } else { String::new() }),
        // L'erreur complète s'affiche dans sa zone sous la ligne (jamais tronquée ici).
        InstallStatus::Error(_) => (ui::icons::ERROR, ui::tokens::DANGER, t.t("status.error").replace("{msg}", "").trim_end_matches([' ', ':']).to_string()),
    };
    ui.horizontal(|ui| {
        ui.label(ui::icons::rich(icon, 16.0).color(color));
        ui.label(Text::BodyStrong.rich(&entry.app).color(ui::tokens::TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(Text::Caption.rich(text).color(color));
        });
    });
    if let InstallStatus::Error(msg) = &entry.status {
        crate::screens::error_box::show(ui, ("install", &entry.app), &entry.app, msg, &t.t("ui.copy_btn"), &t.t("ui.copied"));
    }
    if matches!(entry.status, InstallStatus::Downloading(_) | InstallStatus::Installing(_)) {
        if let Some(last) = entry.actions.last() {
            ui.label(Text::MonoSmall.rich(last).color(ui::tokens::TEXT_SECONDARY));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(status: InstallStatus, done: u64, total: u64) -> InstallLogEntry {
        InstallLogEntry { app: "x".into(), status, actions: Vec::new(), bytes_done: done, bytes_total: total }
    }

    #[test]
    fn progress_uses_bytes_then_reaches_one_at_the_end() {
        let log = vec![e(InstallStatus::Downloading("x".into()), 50, 100), e(InstallStatus::Pending, 0, 100)];
        let (f, done, total) = progress(&log);
        assert!((f - 0.25).abs() < 1e-6);
        assert_eq!((done, total), (0, 2));
        let log = vec![e(InstallStatus::Done("x".into()), 100, 100), e(InstallStatus::Error("y".into()), 0, 100)];
        assert_eq!(progress(&log).0, 1.0);
    }

    #[test]
    fn sizes_are_readable() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(3 * 1_048_576), "3.0 MB");
    }
}
