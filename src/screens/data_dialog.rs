//! Dialogue de désinstallation : données importantes trouvées pour les programmes à
//! désinstaller. Un seul programme : dialogue simple (conserver / tout supprimer / annuler).
//! Plusieurs : une ligne par programme avec son propre choix, plus « Appliquer à toutes ».
//! Le choix par défaut (bouton principal) est toujours de CONSERVER les données importantes.

use rusty_core::Lang;
use crate::install::decisions::Decisions;
use crate::install::userdata::{DataChoice, DataEntry, DataKind, Importance, UserData};
use crate::screens::installing::human_size;
use rusty_ui::{self as ui, ButtonKind, Text};

/// Résultat de l'interaction avec le dialogue.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Dialogue toujours ouvert.
    Pending,
    /// L'utilisateur a choisi (les décisions sont à jour) ; la désinstallation peut démarrer.
    Chosen,
    /// Annulé (bouton, croix ou Échap) : rien n'est désinstallé.
    Cancelled,
}

/// Description lisible d'une nature de donnée (une clé de langue par variante).
fn kind_label(kind: DataKind, t: &Lang) -> String {
    let key = match kind {
        DataKind::SshVault => "data.kind_ssh_vault",
        DataKind::SshProfiles => "data.kind_ssh_profiles",
        DataKind::SavedPasswords => "data.kind_saved_passwords",
        DataKind::SshHostKeys => "data.kind_ssh_host_keys",
        DataKind::SigningVaults => "data.kind_signing_vaults",
        DataKind::AuditLog => "data.kind_audit_log",
        DataKind::ShareConfig => "data.kind_share_config",
        DataKind::ShareTrash => "data.kind_share_trash",
        DataKind::NetProfiles => "data.kind_net_profiles",
        DataKind::QrLibrary => "data.kind_qr_library",
        DataKind::QrStyles => "data.kind_qr_styles",
        DataKind::HashProfiles => "data.kind_hash_profiles",
        DataKind::SignatureProjects => "data.kind_signature_projects",
        DataKind::Settings => "data.kind_settings",
        DataKind::History => "data.kind_history",
        // Jetables : jamais listés, repli par sécurité.
        DataKind::Other | DataKind::Logs | DataKind::UpdateBackups | DataKind::Cache | DataKind::Tools => "data.kind_other",
    };
    t.t(key)
}

/// Une donnée de la liste : mise en avant (icône d'avertissement) si importante.
fn entry_row(ui: &mut egui::Ui, e: &DataEntry, t: &Lang) {
    let text = format!("{}  ({})", kind_label(e.kind, t), human_size(e.size));
    ui.horizontal(|ui| {
        if e.kind.importance() == Importance::Important {
            ui.label(Text::Body.rich(ui::icons::WARNING).color(ui::tokens::WARNING));
            ui.label(Text::Body.rich(&text));
        } else {
            ui.label(Text::Caption.rich(&text).color(ui::tokens::TEXT_SECONDARY));
        }
    });
}

/// Affiche le dialogue tant que `open` est vrai ; `decisions` est modifié par l'utilisateur.
pub fn show(ctx: &egui::Context, open: &mut bool, data: &[UserData], decisions: &mut Decisions, t: &Lang) -> Outcome {
    let mut outcome = Outcome::Pending;
    // Choix global du dialogue simple : appliqué après coup (le corps garde `decisions` emprunté).
    let mut single_choice: Option<DataChoice> = None;
    let asked: Vec<&UserData> = data.iter().filter(|d| decisions.apps().any(|a| a == d.app)).collect();
    let single = asked.len() == 1;
    let intro = if single { &t.t("data.dialog_intro") } else { &t.t("data.dialog_intro_many") };
    ui::dialog(
        ctx,
        "uninstall_data",
        ui::icons::WARNING,
        &t.t("data.dialog_title"),
        open,
        |ui| {
            ui.label(Text::Body.rich(intro));
            ui.add_space(ui::tokens::SPACE_3);
            if !single {
                ui.horizontal(|ui| {
                    ui.label(Text::Caption.rich(t.t("data.apply_all")).color(ui::tokens::TEXT_SECONDARY));
                    if ui::button(ui, &t.t("data.keep_all_btn"), ButtonKind::Secondary).clicked() {
                        decisions.set_all(DataChoice::Keep);
                    }
                    if ui::button(ui, &t.t("data.delete_all_btn"), ButtonKind::Secondary).clicked() {
                        decisions.set_all(DataChoice::Delete);
                    }
                });
                ui.add_space(ui::tokens::SPACE_3);
            }
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                for d in &asked {
                    ui.horizontal(|ui| {
                        ui.label(Text::BodyStrong.rich(&d.app));
                        if !single {
                            let mut choice = decisions.get(&d.app);
                            ui.selectable_value(&mut choice, DataChoice::Keep, t.t("data.choice_keep"));
                            ui.selectable_value(&mut choice, DataChoice::Delete, t.t("data.choice_delete"));
                            decisions.set(&d.app, choice);
                        }
                    });
                    for e in d.kept_candidates() {
                        entry_row(ui, e, t);
                    }
                    ui.label(Text::Caption.rich(t.t("data.important_size").replace("{size}", &human_size(d.question_size()))).color(ui::tokens::TEXT_SECONDARY));
                    ui.add_space(ui::tokens::SPACE_3);
                }
            });
            ui.label(Text::Caption.rich(t.t("data.disposable_note")).color(ui::tokens::TEXT_SECONDARY));
            ui.label(Text::Caption.rich(t.t("data.trash_hint")).color(ui::tokens::TEXT_SECONDARY));
        },
        |ui| {
            // Ordre de droite à gauche : le bouton principal est le dernier à l'écran.
            if single {
                if ui::button(ui, &t.t("data.keep_btn"), ButtonKind::Primary).clicked() {
                    single_choice = Some(DataChoice::Keep);
                    outcome = Outcome::Chosen;
                }
                if ui::button(ui, &t.t("data.delete_btn"), ButtonKind::Destructive).clicked() {
                    single_choice = Some(DataChoice::Delete);
                    outcome = Outcome::Chosen;
                }
            } else if ui::button(ui, &t.t("data.continue_btn"), ButtonKind::Primary).clicked() {
                outcome = Outcome::Chosen;
            }
            if ui::button(ui, &t.t("data.cancel_btn"), ButtonKind::Quiet).clicked() {
                outcome = Outcome::Cancelled;
            }
        },
    );
    if let Some(choice) = single_choice {
        decisions.set_all(choice);
    }
    if !*open && outcome == Outcome::Pending {
        outcome = Outcome::Cancelled;
    }
    outcome
}
