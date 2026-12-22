//! Écran 2 — licence (GPL) et conditions d'utilisation, acceptation par un slider.

use rusty_core::Lang;
use rusty_ui::{self as ui, ButtonKind, Text};

/// Renvoie `true` quand l'utilisateur accepte et continue. Annuler ferme l'installeur.
pub fn show(ui: &mut egui::Ui, accepted: &mut bool, t: &Lang) -> bool {
    let mut proceed = false;
    ui.label(Text::Heading.rich(t.t("eula.title")).color(ui::tokens::TEXT_PRIMARY));
    ui::card(ui, |ui| {
        egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
            ui.label(Text::MonoSmall.rich(t.t("eula.text")).color(ui::tokens::TEXT_SECONDARY));
        });
    });
    ui::card(ui, |ui| {
        ui::setting_row(ui, &t.t("eula.accept_label"), None, |ui| {
            let value = if *accepted { t.t("value.accepted") } else { t.t("value.not_accepted") };
            ui::slider2(ui, accepted, &value);
        });
    });
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui::button_enabled(ui, *accepted, &t.t("ui.accept_btn"), ButtonKind::Primary).clicked() {
            proceed = true;
        }
        if ui::button(ui, &t.t("ui.cancel_btn"), ButtonKind::Quiet).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
    proceed
}
