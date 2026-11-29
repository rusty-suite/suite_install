//! Dialogue de désinstallation : données de l'utilisateur trouvées pour les programmes
//! à désinstaller. Deux choix clairs, plus annuler ; le choix par défaut (bouton principal)
//! est de CONSERVER les données.

use crate::i18n::Translations;
use crate::install::userdata::{DataChoice, DataNote, UserData};
use crate::screens::installing::human_size;
use rusty_ui::{self as ui, ButtonKind, Text};

/// Résultat de l'interaction avec le dialogue.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Dialogue toujours ouvert.
    Pending,
    /// L'utilisateur a choisi ; la désinstallation peut démarrer.
    Chosen(DataChoice),
    /// Annulé (bouton, croix ou Échap) : rien n'est désinstallé.
    Cancelled,
}

/// Affiche le dialogue tant que `open` est vrai.
pub fn show(ctx: &egui::Context, open: &mut bool, data: &[UserData], t: &Translations) -> Outcome {
    let mut outcome = Outcome::Pending;
    ui::dialog(
        ctx,
        "uninstall_data",
        ui::icons::WARNING,
        &t.data_dialog_title,
        open,
        |ui| {
            ui.label(Text::Body.rich(&t.data_dialog_intro));
            ui.add_space(ui::tokens::SPACE_3);
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for d in data {
                    ui.label(Text::BodyStrong.rich(&d.app));
                    if let Some(DataNote::SshVault) = d.note {
                        ui.label(Text::Caption.rich(&t.data_note_ssh_vault).color(ui::tokens::TEXT_SECONDARY));
                    }
                    for item in &d.items {
                        ui.label(Text::Mono.rich(&format!("{}  ({})", item.path.display(), human_size(item.size))));
                    }
                    ui.label(Text::Caption.rich(&t.data_total.replace("{size}", &human_size(d.total_size()))).color(ui::tokens::TEXT_SECONDARY));
                    ui.add_space(ui::tokens::SPACE_3);
                }
            });
            ui.label(Text::Caption.rich(&t.data_trash_hint).color(ui::tokens::TEXT_SECONDARY));
        },
        |ui| {
            // Ordre de droite à gauche : le bouton principal (conserver) est le dernier à
            // l'écran, comme dans la charte ; supprimer reste destructif et séparé.
            if ui::button(ui, &t.data_keep_btn, ButtonKind::Primary).clicked() {
                outcome = Outcome::Chosen(DataChoice::default());
            }
            if ui::button(ui, &t.data_delete_btn, ButtonKind::Destructive).clicked() {
                outcome = Outcome::Chosen(DataChoice::Delete);
            }
            if ui::button(ui, &t.data_cancel_btn, ButtonKind::Quiet).clicked() {
                outcome = Outcome::Cancelled;
            }
        },
    );
    if !*open && outcome == Outcome::Pending {
        outcome = Outcome::Cancelled;
    }
    outcome
}
