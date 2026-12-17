// =============================================================================
// i18n.rs — Textes de l'installeur
//
// Les textes sont dans les packs TOML `lang/*.toml` (section `[ui]`), chargés par
// `rusty_core::lang` (charte Rusty Suite, section 05 : 7 langues, repli sur l'anglais).
// `Translations` expose chaque texte comme un champ, pour que les écrans et le code
// d'installation restent lisibles (`t.install_done`). Une instance par langue est
// construite une seule fois puis gardée pour toute la durée du programme.
// =============================================================================

use rusty_core::Lang;
use std::collections::HashMap;
use std::sync::Mutex;

/// Packs de langue intégrés au binaire (nom de fichier historique pour l'anglais).
pub const PACKS: rusty_core::lang::Packs = &[
    ("EN_en", include_str!("../lang/EN_en.default.toml")),
    ("FR_fr", include_str!("../lang/FR_fr.toml")),
    ("CH_fr", include_str!("../lang/CH_fr.toml")),
    ("DE_de", include_str!("../lang/DE_de.toml")),
    ("CH_de", include_str!("../lang/CH_de.toml")),
    ("IT_it", include_str!("../lang/IT_it.toml")),
    ("CH_it", include_str!("../lang/CH_it.toml")),
];

/// Tous les textes de l'installeur dans une langue. Variables : `{n}`, `{total}`,
/// `{error}`, `{name}`… remplacées par `.replace()` à l'endroit où le texte est utilisé.
pub struct Translations {
    /// Langue complète (textes communs `[kit]` compris), pour les composants rusty_ui.
    pub lang: Lang,
    pub app_title: String,
    pub select_lang_subtitle: String,
    pub other_languages: String,
    pub continue_btn: String,
    pub eula_title: String,
    pub eula_text: String,
    pub eula_accept_label: String,
    pub accept_btn: String,
    pub cancel_btn: String,
    pub tab_install: String,
    pub tab_uninstall: String,
    pub select_all: String,
    pub deselect_all: String,
    pub n_selected: String,
    pub language_label: String,
    pub desktop_label: String,
    pub start_menu_label: String,
    pub shortcut_mode_label: String,
    pub shortcut_mode_help: String,
    pub shortcut_mode_update: String,
    pub shortcut_mode_missing: String,
    pub shortcut_mode_recreate: String,
    pub shortcut_mode_leave: String,
    pub log_shortcuts_found: String,
    pub log_shortcuts_left: String,
    pub no_program_selected: String,
    pub install_n_programs: String,
    pub no_programs_installed: String,
    pub no_programs_available: String,
    pub uninstall_warning: String,
    pub uninstall_n_programs: String,
    pub badge_update: String,
    pub badge_up_to_date: String,
    pub updates_available: String,
    pub update_all_btn: String,
    pub all_up_to_date: String,
    pub installed_title: String,
    pub others_title: String,
    pub others_hint: String,
    pub update_n_programs: String,
    pub install_done: String,
    pub uninstall_done: String,
    pub installing: String,
    pub uninstalling: String,
    pub finished_with_errors: String,
    pub result_counts: String,
    pub n_steps_done: String,
    pub close_btn: String,
    pub status_error: String,
    pub running_title: String,
    pub running_text: String,
    pub running_help: String,
    pub running_close: String,
    pub running_ignore: String,
    pub copy_btn: String,
    pub copied: String,
    pub loading: String,
    pub loading_error: String,
    pub log_starting_install: String,
    pub log_creating_install_dir: String,
    pub log_creating_data_dir: String,
    pub log_checking_cert: String,
    pub log_installing_cert: String,
    pub log_searching_asset: String,
    pub log_copying_lang: String,
    pub log_creating_desktop: String,
    pub log_creating_start: String,
    pub log_writing_record: String,
    pub log_install_done: String,
    pub log_no_release: String,
    pub log_no_windows_asset: String,
    pub status_certificate: String,
    pub status_shortcuts: String,
    pub status_uninstalling: String,
    pub err_certificate: String,
    pub err_connection: String,
    pub err_http: String,
    pub err_read: String,
    pub err_size: String,
    pub err_sha256: String,
    pub err_loading_thread: String,
    pub log_asset_info: String,
    pub log_size_verified: String,
    pub log_sha256_checking: String,
    pub log_sha256_ok: String,
    pub log_no_sha256: String,
    pub log_extracting_zip: String,
    pub log_copying_to: String,
    /// Linux seulement : installation pour l'utilisateur, sans droits d'administration.
    #[cfg_attr(windows, allow(dead_code))]
    pub log_user_install: String,
    pub log_starting_uninstall: String,
    pub log_removing: String,
    pub log_dir_already_removed: String,
    pub log_removing_shortcuts: String,
    pub log_uninstall_done: String,
    pub log_cannot_remove: String,
    pub log_retry_attempt: String,
    pub log_retry_wait: String,
    pub log_already_installed: String,
    pub precheck_title: String,
    pub precheck_checking_conn: String,
    pub precheck_conn_ok: String,
    pub precheck_conn_failed: String,
    pub precheck_total_size: String,
    pub precheck_speed_test: String,
    pub precheck_speed: String,
    pub precheck_eta: String,
    pub precheck_done: String,
    pub app_description: String,
    pub programs_title: String,
    pub options_title: String,
    pub mode_label: String,
    pub value_yes: String,
    pub value_no: String,
    pub value_accepted: String,
    pub value_not_accepted: String,
    pub installed_folder: String,
    pub data_folder: String,
    pub err_rate_limit: String,
    pub warn_rate_limit_title: String,
    pub warn_rate_limit_partial: String,
    pub data_dialog_title: String,
    pub data_dialog_intro: String,
    pub data_dialog_intro_many: String,
    pub data_apply_all: String,
    pub data_continue_btn: String,
    pub data_choice_keep: String,
    pub data_choice_delete: String,
    pub data_keep_all_btn: String,
    pub data_delete_all_btn: String,
    pub data_important_size: String,
    pub data_kind_ssh_vault: String,
    pub data_kind_ssh_profiles: String,
    pub data_kind_saved_passwords: String,
    pub data_kind_ssh_host_keys: String,
    pub data_kind_signing_vaults: String,
    pub data_kind_audit_log: String,
    pub data_kind_share_config: String,
    pub data_kind_share_trash: String,
    pub data_kind_net_profiles: String,
    pub data_kind_qr_library: String,
    pub data_kind_signature_projects: String,
    pub data_kind_qr_styles: String,
    pub data_kind_hash_profiles: String,
    pub data_kind_settings: String,
    pub data_kind_history: String,
    pub data_kind_other: String,
    pub data_disposable_note: String,
    pub log_data_disposable: String,
    pub data_trash_hint: String,
    pub data_delete_btn: String,
    pub data_keep_btn: String,
    pub data_cancel_btn: String,
    pub log_data_kept: String,
    pub log_data_trashed: String,
    pub log_data_deleted: String,
}

impl Translations {
    fn from_lang(lang: Lang) -> Self {
        let t = |key: &str| lang.t(&format!("ui.{key}"));
        Self {
            app_title: t("app_title"),
            select_lang_subtitle: t("select_lang_subtitle"),
            other_languages: t("other_languages"),
            continue_btn: t("continue_btn"),
            eula_title: t("eula_title"),
            eula_text: t("eula_text"),
            eula_accept_label: t("eula_accept_label"),
            accept_btn: t("accept_btn"),
            cancel_btn: t("cancel_btn"),
            tab_install: t("tab_install"),
            tab_uninstall: t("tab_uninstall"),
            select_all: t("select_all"),
            deselect_all: t("deselect_all"),
            n_selected: t("n_selected"),
            language_label: t("language_label"),
            desktop_label: t("desktop_label"),
            start_menu_label: t("start_menu_label"),
            shortcut_mode_label: t("shortcut_mode_label"),
            shortcut_mode_help: t("shortcut_mode_help"),
            shortcut_mode_update: t("shortcut_mode_update"),
            shortcut_mode_missing: t("shortcut_mode_missing"),
            shortcut_mode_recreate: t("shortcut_mode_recreate"),
            shortcut_mode_leave: t("shortcut_mode_leave"),
            log_shortcuts_found: t("log_shortcuts_found"),
            log_shortcuts_left: t("log_shortcuts_left"),
            no_program_selected: t("no_program_selected"),
            install_n_programs: t("install_n_programs"),
            no_programs_installed: t("no_programs_installed"),
            no_programs_available: t("no_programs_available"),
            uninstall_warning: t("uninstall_warning"),
            uninstall_n_programs: t("uninstall_n_programs"),
            badge_update: t("badge_update"),
            badge_up_to_date: t("badge_up_to_date"),
            updates_available: t("updates_available"),
            update_all_btn: t("update_all_btn"),
            all_up_to_date: t("all_up_to_date"),
            installed_title: t("installed_title"),
            others_title: t("others_title"),
            others_hint: t("others_hint"),
            update_n_programs: t("update_n_programs"),
            install_done: t("install_done"),
            uninstall_done: t("uninstall_done"),
            installing: t("installing"),
            uninstalling: t("uninstalling"),
            finished_with_errors: t("finished_with_errors"),
            result_counts: t("result_counts"),
            n_steps_done: t("n_steps_done"),
            close_btn: t("close_btn"),
            status_error: t("status_error"),
            running_title: t("running_title"),
            running_text: t("running_text"),
            running_help: t("running_help"),
            running_close: t("running_close"),
            running_ignore: t("running_ignore"),
            copy_btn: t("copy_btn"),
            copied: t("copied"),
            loading: t("loading"),
            loading_error: t("loading_error"),
            log_starting_install: t("log_starting_install"),
            log_creating_install_dir: t("log_creating_install_dir"),
            log_creating_data_dir: t("log_creating_data_dir"),
            log_checking_cert: t("log_checking_cert"),
            log_installing_cert: t("log_installing_cert"),
            log_searching_asset: t("log_searching_asset"),
            log_copying_lang: t("log_copying_lang"),
            log_creating_desktop: t("log_creating_desktop"),
            log_creating_start: t("log_creating_start"),
            log_writing_record: t("log_writing_record"),
            log_install_done: t("log_install_done"),
            log_no_release: t("log_no_release"),
            log_no_windows_asset: t("log_no_windows_asset"),
            status_certificate: t("status_certificate"),
            status_shortcuts: t("status_shortcuts"),
            status_uninstalling: t("status_uninstalling"),
            err_certificate: t("err_certificate"),
            err_connection: t("err_connection"),
            err_http: t("err_http"),
            err_read: t("err_read"),
            err_size: t("err_size"),
            err_sha256: t("err_sha256"),
            err_loading_thread: t("err_loading_thread"),
            log_asset_info: t("log_asset_info"),
            log_size_verified: t("log_size_verified"),
            log_sha256_checking: t("log_sha256_checking"),
            log_sha256_ok: t("log_sha256_ok"),
            log_no_sha256: t("log_no_sha256"),
            log_extracting_zip: t("log_extracting_zip"),
            log_copying_to: t("log_copying_to"),
            log_user_install: t("log_user_install"),
            log_starting_uninstall: t("log_starting_uninstall"),
            log_removing: t("log_removing"),
            log_dir_already_removed: t("log_dir_already_removed"),
            log_removing_shortcuts: t("log_removing_shortcuts"),
            log_uninstall_done: t("log_uninstall_done"),
            log_cannot_remove: t("log_cannot_remove"),
            log_retry_attempt: t("log_retry_attempt"),
            log_retry_wait: t("log_retry_wait"),
            log_already_installed: t("log_already_installed"),
            precheck_title: t("precheck_title"),
            precheck_checking_conn: t("precheck_checking_conn"),
            precheck_conn_ok: t("precheck_conn_ok"),
            precheck_conn_failed: t("precheck_conn_failed"),
            precheck_total_size: t("precheck_total_size"),
            precheck_speed_test: t("precheck_speed_test"),
            precheck_speed: t("precheck_speed"),
            precheck_eta: t("precheck_eta"),
            precheck_done: t("precheck_done"),
            app_description: t("app_description"),
            programs_title: t("programs_title"),
            options_title: t("options_title"),
            mode_label: t("mode_label"),
            value_yes: t("value_yes"),
            value_no: t("value_no"),
            value_accepted: t("value_accepted"),
            value_not_accepted: t("value_not_accepted"),
            installed_folder: t("installed_folder"),
            data_folder: t("data_folder"),
            err_rate_limit: t("err_rate_limit"),
            warn_rate_limit_title: t("warn_rate_limit_title"),
            warn_rate_limit_partial: t("warn_rate_limit_partial"),
            data_dialog_title: t("data_dialog_title"),
            data_dialog_intro: t("data_dialog_intro"),
            data_dialog_intro_many: t("data_dialog_intro_many"),
            data_apply_all: t("data_apply_all"),
            data_continue_btn: t("data_continue_btn"),
            data_choice_keep: t("data_choice_keep"),
            data_choice_delete: t("data_choice_delete"),
            data_keep_all_btn: t("data_keep_all_btn"),
            data_delete_all_btn: t("data_delete_all_btn"),
            data_important_size: t("data_important_size"),
            data_kind_ssh_vault: t("data_kind_ssh_vault"),
            data_kind_ssh_profiles: t("data_kind_ssh_profiles"),
            data_kind_saved_passwords: t("data_kind_saved_passwords"),
            data_kind_ssh_host_keys: t("data_kind_ssh_host_keys"),
            data_kind_signing_vaults: t("data_kind_signing_vaults"),
            data_kind_audit_log: t("data_kind_audit_log"),
            data_kind_share_config: t("data_kind_share_config"),
            data_kind_share_trash: t("data_kind_share_trash"),
            data_kind_net_profiles: t("data_kind_net_profiles"),
            data_kind_qr_library: t("data_kind_qr_library"),
            data_kind_signature_projects: t("data_kind_signature_projects"),
            data_kind_qr_styles: t("data_kind_qr_styles"),
            data_kind_hash_profiles: t("data_kind_hash_profiles"),
            data_kind_settings: t("data_kind_settings"),
            data_kind_history: t("data_kind_history"),
            data_kind_other: t("data_kind_other"),
            data_disposable_note: t("data_disposable_note"),
            log_data_disposable: t("log_data_disposable"),
            data_trash_hint: t("data_trash_hint"),
            data_delete_btn: t("data_delete_btn"),
            data_keep_btn: t("data_keep_btn"),
            data_cancel_btn: t("data_cancel_btn"),
            log_data_kept: t("log_data_kept"),
            log_data_trashed: t("log_data_trashed"),
            log_data_deleted: t("log_data_deleted"),
            lang,
        }
    }
}

/// Stem d'une langue (« FR_fr ») depuis un nom de fichier de pack (« FR_fr.toml »,
/// « EN_en.default.toml ») ou un stem déjà nu.
pub fn stem_of(language: &str) -> &str {
    language
        .strip_suffix(".default.toml")
        .or_else(|| language.strip_suffix(".toml"))
        .unwrap_or(language)
}

static CACHE: Mutex<Option<HashMap<String, &'static Translations>>> = Mutex::new(None);

/// Textes d'une langue (nom de fichier ou stem). Construits une fois par langue puis
/// conservés : au plus 7 langues de base, plus les langues ajoutées sur GitHub.
pub fn get(language: &str) -> &'static Translations {
    let stem = stem_of(language).to_string();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = cache.get_or_insert_with(HashMap::new);
    if let Some(t) = map.get(&stem) {
        return t;
    }
    let lang = Lang::load(PACKS, &crate::data_dir(), &stem);
    let t: &'static Translations = Box::leak(Box::new(Translations::from_lang(lang)));
    map.insert(stem, t);
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_have_the_same_keys() {
        assert_eq!(rusty_core::lang::check_packs(PACKS), Vec::<String>::new());
    }

    #[test]
    fn texts_follow_the_charter() {
        for (stem, text) in PACKS {
            assert!(!text.contains('\u{2014}'), "{stem} contient un tiret cadratin");
        }
        let ch_de = PACKS.iter().find(|(s, _)| *s == "CH_de").unwrap().1;
        assert!(!ch_de.contains('\u{df}'), "CH_de doit utiliser « ss »");
    }

    #[test]
    fn every_field_is_translated() {
        let t = get("CH_fr.toml");
        assert_eq!(t.lang.stem, "CH_fr");
        assert!(!t.install_done.starts_with("ui."), "clé non résolue");
        assert!(t.eula_text.contains("GPL"));
        assert_eq!(stem_of("EN_en.default.toml"), "EN_en");
    }
}
