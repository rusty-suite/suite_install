//! Modèle de décision de la désinstallation : un choix (conserver / supprimer) par programme
//! qui a des données à demander. Pur et testable ; le dialogue ne fait que le modifier.

use crate::install::userdata::{DataChoice, UserData};

/// Choix par programme, dans l'ordre d'affichage. Tout est initialisé à « conserver ».
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decisions {
    choices: Vec<(String, DataChoice)>,
}

impl Decisions {
    /// Une ligne par programme dont les données méritent une question.
    pub fn new(data: &[UserData]) -> Self {
        Self { choices: data.iter().filter(|d| d.needs_question()).map(|d| (d.app.clone(), DataChoice::default())).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.choices.is_empty()
    }

    pub fn apps(&self) -> impl Iterator<Item = &str> {
        self.choices.iter().map(|(a, _)| a.as_str())
    }

    /// Choix courant d'un programme (conserver s'il n'a pas de ligne : rien n'a été demandé).
    pub fn get(&self, app: &str) -> DataChoice {
        self.choices.iter().find(|(a, _)| a == app).map(|(_, c)| *c).unwrap_or_default()
    }

    pub fn set(&mut self, app: &str, choice: DataChoice) {
        if let Some(entry) = self.choices.iter_mut().find(|(a, _)| a == app) {
            entry.1 = choice;
        }
    }

    /// « Appliquer à toutes ».
    pub fn set_all(&mut self, choice: DataChoice) {
        self.choices.iter_mut().for_each(|(_, c)| *c = choice);
    }

    /// Plan complet pour la désinstallation : un choix pour chaque programme sélectionné
    /// (« conserver » pour ceux sans question : le jetable est tout de même retiré).
    pub fn plan(&self, names: &[String]) -> Vec<(String, DataChoice)> {
        names.iter().map(|n| (n.clone(), self.get(n))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::userdata::{DataEntry, DataItem, DataKind};
    use std::path::PathBuf;

    fn data(app: &str, kinds: &[DataKind]) -> UserData {
        let entries: Vec<DataEntry> = kinds.iter().map(|k| DataEntry { name: format!("{k:?}"), kind: *k, size: 1 }).collect();
        UserData { app: app.into(), items: vec![DataItem { path: PathBuf::from(app), size: entries.len() as u64, entries }] }
    }

    #[test]
    fn only_apps_with_something_to_ask_get_a_line() {
        let d = Decisions::new(&[data("a", &[DataKind::SshVault]), data("b", &[DataKind::Logs]), data("c", &[DataKind::Settings])]);
        assert_eq!(d.apps().collect::<Vec<_>>(), ["a", "c"]);
        assert!(Decisions::new(&[data("b", &[DataKind::Logs, DataKind::Cache])]).is_empty());
    }

    #[test]
    fn per_app_choice_and_apply_to_all() {
        let mut d = Decisions::new(&[data("a", &[DataKind::SshVault]), data("c", &[DataKind::QrLibrary])]);
        assert_eq!(d.get("a"), DataChoice::Keep);
        d.set("a", DataChoice::Delete);
        assert_eq!((d.get("a"), d.get("c")), (DataChoice::Delete, DataChoice::Keep));
        d.set_all(DataChoice::Delete);
        assert_eq!((d.get("a"), d.get("c")), (DataChoice::Delete, DataChoice::Delete));
        d.set_all(DataChoice::Keep);
        assert_eq!(d.get("a"), DataChoice::Keep);
    }

    #[test]
    fn plan_covers_every_selected_app_defaulting_to_keep() {
        let mut d = Decisions::new(&[data("a", &[DataKind::SshVault])]);
        d.set("a", DataChoice::Delete);
        let names = vec!["a".to_string(), "z".to_string()];
        assert_eq!(d.plan(&names), vec![("a".into(), DataChoice::Delete), ("z".into(), DataChoice::Keep)]);
    }
}
