//! Zone d'erreur : un cadre rouge, le titre, puis le message complet en police à chasse fixe
//! (retours à la ligne gardés, jamais coupé), sélectionnable, avec un bouton « Copier ».
//! Utilisé partout où une erreur détaillée s'affiche (chargement, installation).

use rusty_ui::{self as ui, tokens as tk, ButtonKind, Text};

/// `id` : identifiant stable (le bouton affiche « Copié » un instant après un clic).
pub fn show(ui_: &mut egui::Ui, id: impl std::hash::Hash, title: &str, message: &str, copy: &str, copied: &str) {
    let key = egui::Id::new(("error_box", id));
    let now = ui_.input(|i| i.time);
    let copied_at: f64 = ui_.ctx().data(|d| d.get_temp(key)).unwrap_or(f64::MIN);
    egui::Frame::new()
        .fill(tk::DANGER_BG)
        .stroke(egui::Stroke::new(1.0, tk::DANGER_BORDER))
        .corner_radius(ui::theme::radius(tk::RADIUS_LG))
        .inner_margin(ui::theme::margin(tk::SPACE_3))
        .show(ui_, |ui_| {
            ui_.set_width(ui_.available_width());
            ui_.horizontal(|ui_| {
                ui_.label(ui::icons::rich(ui::icons::ERROR, 16.0).color(tk::DANGER));
                ui_.label(Text::BodyStrong.rich(title).color(tk::DANGER_TEXT));
                ui_.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui_| {
                    let label = if now - copied_at < 2.0 { copied } else { copy };
                    if ui::button(ui_, label, ButtonKind::Quiet).clicked() {
                        ui_.ctx().copy_text(format!("{title}\n{message}"));
                        ui_.ctx().data_mut(|d| d.insert_temp(key, now));
                    }
                });
            });
            ui_.add_space(tk::SPACE_1);
            // Message entier, sélectionnable, à la ligne : jamais tronqué.
            ui_.add(egui::Label::new(Text::MonoSmall.rich(message).color(tk::TEXT_PRIMARY)).wrap().selectable(true));
        });
    if now - copied_at < 2.0 {
        ui_.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    }
}
