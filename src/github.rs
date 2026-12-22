// =============================================================================
// github.rs — programmes de la suite et leurs releases
//
// Tout passe par les points d'accès web de GitHub (voir `web.rs`), pas par l'API REST
// limitée à 60 requêtes/heure :
//   - liste des programmes : dépôts publics de l'organisation, par UN SEUL appel d'API
//     conditionnel (réponse « inchangé » hors quota), gardé sur le disque : un programme
//     publié apparaît tout seul, sans recompiler l'installeur. La liste intégrée
//     `KNOWN_REPOS` ne sert qu'au tout premier lancement sans réseau ni liste gardée ;
//   - dernière release : redirection de `…/releases/latest` ;
//   - fichiers d'une release : lus dans `SHA256SUMS` (publié avec chaque release),
//     taille obtenue par un HEAD sur le téléchargement.
// =============================================================================

use crate::web::{self, RATE_LIMITED};
use rusty_core::update::{self, UpdateError};
use serde::Deserialize;

pub use web::raw_url;
use web::ORG;

/// Programmes connus de la suite : secours du tout premier lancement (pas de réseau, pas
/// de liste gardée). Inutile d'y ajouter les nouveaux programmes : ils sont découverts
/// par la liste de l'organisation (voir `fetch_org_repos`).
pub const KNOWN_REPOS: &[&str] = &[
    "rusty_bssh",
    "rusty_checklist",
    "rusty_hcheck",
    "rusty_mockup",
    "rusty_netmac",
    "rusty_netprofile",
    "rusty_pdf",
    "rusty_photo",
    "rusty_pst",
    "rusty_qr",
    "rusty_seal",
    "rusty_share",
    "rusty_signature",
    "rusty_smart",
];

/// Dépôts de l'organisation qui ne sont pas des programmes installables.
const EXCLUDED_REPOS: &[&str] = &["suite_install", "rusty-suite", "rusty_kit"];

/// Branche par défaut supposée pour les dépôts de la liste intégrée.
const DEFAULT_BRANCH: &str = "main";

/// Nom du fichier de sommes de contrôle publié avec chaque release.
pub const SUMS_NAME: &str = "SHA256SUMS";

#[derive(Debug, Clone, Deserialize)]
pub struct GithubRepo {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_branch")]
    pub default_branch: String,
}

fn default_branch() -> String {
    DEFAULT_BRANCH.to_string()
}

#[derive(Debug, Clone)]
pub struct GithubRelease {
    pub tag_name: String,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    /// 0 = taille pas encore connue (renseignée par `verify_release_installable`).
    pub size: u64,
}

impl GithubRepo {
    fn builtin(name: &str) -> Self {
        Self {
            name: name.to_string(),
            description: None,
            default_branch: default_branch(),
        }
    }
}

/// Fusionne la liste intégrée et celle de l'API : les données de l'API (description,
/// branche) priment, les dépôts nouveaux sont ajoutés, les exclus sont retirés.
pub fn merge_repos(api: Vec<GithubRepo>) -> Vec<GithubRepo> {
    let mut repos: Vec<GithubRepo> = KNOWN_REPOS.iter().map(|n| GithubRepo::builtin(n)).collect();
    for r in api {
        if EXCLUDED_REPOS.contains(&r.name.as_str()) || r.name.starts_with('.') || is_server(&r.name) {
            continue;
        }
        match repos.iter_mut().find(|k| k.name == r.name) {
            Some(known) => *known = r,
            None => repos.push(r),
        }
    }
    repos
}

/// Liste des programmes : liste de l'organisation (demande conditionnelle, gardée sur le
/// disque dans `dir`), fusionnée avec la liste intégrée. Sans réponse de GitHub, la
/// dernière liste gardée sert ; les échecs ne bloquent jamais.
pub fn fetch_org_repos_in(dir: &std::path::Path) -> Vec<GithubRepo> {
    let cache = web::load_repo_cache(dir);
    let body = match web::api_org_repos(cache.as_ref().and_then(|c| c.etag.as_deref())) {
        Ok(web::RepoListReply::Changed(fresh)) => {
            web::save_repo_cache(dir, &fresh);
            Some(fresh.body)
        }
        Ok(web::RepoListReply::Unchanged) => cache.map(|c| c.body),
        Err(e) => {
            crate::logger::write("github", "INFO", &format!("Liste d'API indisponible ({e}), liste gardée ou intégrée utilisée"));
            cache.map(|c| c.body)
        }
    };
    merge_repos(parse_repos(body.as_deref()))
}

/// Dépôts lus dans le texte JSON de la liste (vide si absent ou illisible).
pub fn parse_repos(body: Option<&str>) -> Vec<GithubRepo> {
    body.and_then(|b| serde_json::from_str::<Vec<GithubRepo>>(b).ok()).unwrap_or_default()
}

pub fn fetch_org_repos() -> Vec<GithubRepo> {
    fetch_org_repos_in(&crate::data_dir())
}

/// Fichiers d'une release d'après le contenu de `SHA256SUMS` (tailles inconnues).
pub fn assets_from_sums(repo: &str, tag: &str, sums: &str) -> Vec<ReleaseAsset> {
    let asset = |name: &str| ReleaseAsset {
        name: name.to_string(),
        browser_download_url: web::download_url(repo, tag, name),
        size: 0,
    };
    let mut assets: Vec<ReleaseAsset> = web::parse_sha256sums(sums).iter().map(|(name, _)| asset(name)).collect();
    if !assets.is_empty() {
        assets.push(asset(SUMS_NAME));
    }
    assets
}

/// Dernier tag d'un programme : redirection web lue par le kit (une requête par dépôt et par
/// processus, mise en cache par le kit).
fn latest_tag(repo: &str) -> Result<String, UpdateError> {
    const UA: &str = concat!("suite_install/", env!("CARGO_PKG_VERSION"));
    // Le cache du kit garde aussi les échecs : après « Réessayer », on l'ignore pour
    // ne pas rejouer une limite de requêtes déjà passée.
    if web::is_retry() { update::latest_tag_fresh(ORG, repo, UA) } else { update::latest_tag(ORG, repo, UA) }
}

/// Dernière release du programme, sans API : tag lu dans la redirection de
/// `…/releases/latest`, fichiers lus dans `SHA256SUMS`. `Ok(None)` : aucune release.
/// `Err` : limite de requêtes GitHub (`RATE_LIMITED`) ou erreur réseau.
pub fn fetch_latest_release(repo: &str) -> anyhow::Result<Option<GithubRelease>> {
    let tag = match latest_tag(repo) {
        Ok(tag) => tag,
        Err(UpdateError::NoRelease) => {
            crate::logger::write("github", "INFO", &format!("{repo}: aucune release publiée"));
            return Ok(None);
        }
        Err(UpdateError::RateLimited) => {
            web::mark_limited();
            anyhow::bail!(RATE_LIMITED);
        }
        Err(e) => anyhow::bail!("{repo}: {e}"),
    };

    let sums = web::text(&web::download_url(repo, &tag, SUMS_NAME)).map_err(anyhow::Error::msg)?;
    let mut assets = sums.body.as_deref().map(|b| assets_from_sums(repo, &tag, b)).unwrap_or_default();
    // Convention de la suite : le binaire Windows s'appelle `<projet>.exe`. On le propose
    // quand `SHA256SUMS` est absent ou ne le liste pas ; `verify_release_installable`
    // confirme son existence.
    if pick_windows_asset(&assets).is_none() {
        let exe = format!("{repo}.exe");
        assets.push(ReleaseAsset { browser_download_url: web::download_url(repo, &tag, &exe), name: exe, size: 0 });
    }
    crate::logger::write("github", "INFO", &format!("{repo}: release {tag}, {} fichier(s) connu(s)", assets.len()));
    Ok(Some(GithubRelease { tag_name: tag, assets }))
}

/// Programme serveur (`*_server`) : installé et administré à part, jamais proposé ici.
pub fn is_server(repo: &str) -> bool {
    repo.ends_with("_server")
}

/// Fichier à installer pour cette plateforme : binaire Windows, ou paquet `.deb` sous Linux
/// (seul fichier Linux publié depuis le 2026-12-04).
pub fn pick_platform_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    if cfg!(windows) {
        pick_windows_asset(assets)
    } else {
        pick_deb_asset(assets)
    }
}

/// Paquet Debian amd64 de la release.
pub fn pick_deb_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|a| a.name.ends_with("_amd64.deb"))
}

/// Picks the most suitable Windows binary among the release assets.
pub fn pick_windows_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    let is_checksum = |n: &str| {
        let n = n.to_lowercase();
        n.contains("sha256") || n.ends_with(".md5")
    };

    assets.iter()
        .filter(|a| !is_checksum(&a.name))
        .filter_map(|a| {
            let n = a.name.to_lowercase();
            let mut score: i32 = 0;

            if n.ends_with(".exe")      { score += 4; }
            else if n.ends_with(".msi") { score += 3; }
            else if n.ends_with(".zip") { score += 2; }

            if n.contains("windows") || n.contains("win") { score += 6; }
            if n.contains("x86_64") || n.contains("x64") || n.contains("amd64") { score += 8; }

            if n.contains("linux") || n.contains("darwin") || n.contains("macos") || n.contains("mac-") {
                score -= 20;
            }
            // Paquets d'autres systèmes : jamais un binaire Windows, même nommés « amd64 ».
            if n.ends_with(".deb") || n.ends_with(".rpm") || n.ends_with(".appimage") || n.ends_with(".tar.gz") {
                return None;
            }

            if score > -10 { Some((a, score)) } else { None }
        })
        .max_by_key(|(_, s)| *s)
        .map(|(a, _)| a)
}

/// Vérifie qu'une release offre un binaire Windows installable : le fichier existe et
/// n'est pas vide (HEAD). Renseigne sa taille, et ajoute `<fichier>.sha256` quand il
/// existe et que `SHA256SUMS` manque. `Err(raison)` décrit pourquoi ce n'est pas installable.
pub fn verify_release_installable(repo: &str, release: &mut GithubRelease) -> Result<(), String> {
    let asset = pick_platform_asset(&release.assets)
        .ok_or_else(|| format!("aucun fichier pour cette plateforme dans la release {}", release.tag_name))?
        .clone();

    let reply = web::head(&asset.browser_download_url).map_err(|e| format!("asset '{}' injoignable: {e}", asset.name))?;
    if !reply.is_success() {
        return Err(format!("asset '{}' indisponible (HTTP {})", asset.name, reply.status));
    }
    if reply.content_length == Some(0) {
        return Err(format!("asset '{}' vide", asset.name));
    }
    let size = reply.content_length.unwrap_or(0);

    let has_sums = release.assets.iter().any(|a| a.name == SUMS_NAME);
    if !has_sums {
        let sha_name = format!("{}.sha256", asset.name);
        let sha_url = web::download_url(repo, &release.tag_name, &sha_name);
        if web::head(&sha_url).map(|r| r.is_success()).unwrap_or(false) {
            release.assets.push(ReleaseAsset { name: sha_name, browser_download_url: sha_url, size: 0 });
        }
    }
    if let Some(a) = release.assets.iter_mut().find(|a| a.name == asset.name) {
        a.size = size;
    }

    crate::logger::write("github", "INFO", &format!("{repo}: release {} vérifiée, asset '{}' disponible", release.tag_name, asset.name));
    Ok(())
}

/// Test de connexion (page web de l'organisation, pas l'API). Renvoie la latence en ms.
pub fn check_connectivity() -> Result<u64, String> {
    web::ping().map_err(|e| format!("connexion échouée: {e}"))
}

/// Langues proposées par un programme : cherche le dossier (`langue` puis `lang`) grâce
/// au premier pack de `candidates`, puis teste chacun (HEAD sur raw.githubusercontent,
/// hors quota d'API, en parallèle). Renvoie (fichiers, dossier).
pub fn fetch_language_files(repo: &str, branch: &str, candidates: &[&str]) -> anyhow::Result<(Vec<String>, String)> {
    let Some(anchor) = candidates.first().copied() else {
        return Ok((Vec::new(), "langue".to_string()));
    };
    let exists = |folder: &str, file: &str| -> anyhow::Result<bool> {
        let reply = web::head(&raw_url(repo, branch, &format!("{folder}/{file}"))).map_err(anyhow::Error::msg)?;
        Ok(reply.is_success())
    };

    for folder in ["langue", "lang"] {
        if !exists(folder, anchor)? {
            continue;
        }
        let found: Vec<anyhow::Result<bool>> = std::thread::scope(|s| {
            let handles: Vec<_> = candidates.iter().map(|file| s.spawn(move || exists(folder, file))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or(Ok(false))).collect()
        });
        let mut languages = Vec::new();
        for (file, ok) in candidates.iter().zip(found) {
            if ok? {
                languages.push(file.to_string());
            }
        }
        languages.sort();
        crate::logger::write("github", "INFO", &format!("{repo}: {} langue(s) dans '{folder}'", languages.len()));
        return Ok((languages, folder.to_string()));
    }

    crate::logger::write("github", "INFO", &format!("{repo}: aucun dossier de langue trouvé"));
    Ok((Vec::new(), "langue".to_string()))
}

/// Check if a public certificate exists for this repo in the `certificat_public` folder.
pub fn certificate_url(repo: &str, branch: &str) -> String {
    raw_url(repo, branch, &format!("certificat_public/{}.crt", repo))
}

/// Vrai si l'erreur vient de la limite de requêtes GitHub.
pub fn is_rate_limited_error(err: &str) -> bool {
    err.contains(RATE_LIMITED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, size: u64) -> ReleaseAsset {
        ReleaseAsset { name: name.into(), browser_download_url: String::new(), size }
    }

    #[test]
    fn picks_windows_binary_over_other_platforms() {
        let assets = vec![
            asset("app-linux-x86_64", 10),
            asset("app-macos.zip", 10),
            asset("app-windows-x86_64.exe", 10),
            asset("app-windows-x86_64.exe.sha256", 1),
            asset("SHA256SUMS", 1),
        ];
        assert_eq!(pick_windows_asset(&assets).unwrap().name, "app-windows-x86_64.exe");
    }

    #[test]
    fn windows_never_takes_a_linux_package() {
        let assets = vec![asset("rusty-share_0.7.0_amd64.deb", 9), asset("rusty_share.exe", 10), asset("SHA256SUMS", 1)];
        assert_eq!(pick_windows_asset(&assets).unwrap().name, "rusty_share.exe");
        assert!(pick_windows_asset(&[asset("rusty-share_0.7.0_amd64.deb", 9)]).is_none());
    }

    #[test]
    fn no_windows_binary_means_none() {
        let assets = vec![asset("app-linux-x86_64", 10), asset("app.sha256", 1), asset("SHA256SUMS", 1)];
        assert!(pick_windows_asset(&assets).is_none());
        assert!(pick_windows_asset(&[]).is_none());
    }

    #[test]
    fn sums_give_the_release_files() {
        let sums = format!("{}  r.exe\n{}  r-linux-x86_64\n", "a".repeat(64), "b".repeat(64));
        let assets = assets_from_sums("r", "v1.0.0", &sums);
        let names: Vec<_> = assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["r.exe", "r-linux-x86_64", "SHA256SUMS"]);
        assert_eq!(assets[0].browser_download_url, "https://github.com/rusty-suite/r/releases/download/v1.0.0/r.exe");
        assert!(assets_from_sums("r", "v1", "vide").is_empty());
    }

    #[test]
    fn servers_are_never_offered_and_linux_takes_the_deb() {
        let api = vec![
            GithubRepo { name: "rusty_checklist_server".into(), description: None, default_branch: "main".into() },
            GithubRepo { name: "rusty_checklist".into(), description: None, default_branch: "main".into() },
        ];
        let repos = merge_repos(api);
        assert!(!repos.iter().any(|r| r.name == "rusty_checklist_server"));
        assert!(repos.iter().any(|r| r.name == "rusty_checklist"));
        assert!(!KNOWN_REPOS.iter().any(|r| is_server(r)));
        let assets = vec![asset("app.exe", 10), asset("app_1.0.0_amd64.deb", 9), asset("SHA256SUMS", 1)];
        assert_eq!(pick_deb_asset(&assets).unwrap().name, "app_1.0.0_amd64.deb");
        let expected = if cfg!(windows) { "app.exe" } else { "app_1.0.0_amd64.deb" };
        assert_eq!(pick_platform_asset(&assets).unwrap().name, expected);
    }

    #[test]
    fn builtin_list_is_used_without_api() {
        let repos = merge_repos(Vec::new());
        assert_eq!(repos.len(), KNOWN_REPOS.len());
        assert!(repos.iter().all(|r| r.default_branch == "main"));
    }

    #[test]
    fn api_list_completes_and_overrides_builtin() {
        let repo = |name: &str, branch: &str| GithubRepo { name: name.into(), description: None, default_branch: branch.into() };
        let api = vec![repo("rusty_qr", "dev"), repo("rusty_new", "main"), repo("suite_install", "main"), repo(".github", "main")];
        let repos = merge_repos(api);
        assert_eq!(repos.len(), KNOWN_REPOS.len() + 1);
        assert_eq!(repos.iter().find(|r| r.name == "rusty_qr").unwrap().default_branch, "dev");
        assert!(repos.iter().any(|r| r.name == "rusty_new"));
        assert!(!repos.iter().any(|r| r.name == "suite_install" || r.name == ".github"));
    }

    #[test]
    fn tag_is_read_from_redirect_location() {
        assert_eq!(update::tag_from_location("https://github.com/rusty-suite/r/releases/tag/v1.2.3").as_deref(), Some("v1.2.3"));
        // Sans release, GitHub redirige vers la liste des releases : pas de tag.
        assert_eq!(update::tag_from_location("https://github.com/rusty-suite/r/releases"), None);
    }

    /// Un programme absent de la liste intégrée est proposé dès que la liste de
    /// l'organisation le contient, et reste connu (liste gardée) quand GitHub ne répond pas.
    #[test]
    fn new_programs_come_from_the_org_list_without_rebuilding() {
        let api = r#"[{"name":"rusty_future_app","description":"New","default_branch":"main"},{"name":"rusty_kit"},{"name":"rusty_x_server"}]"#;
        let repos = merge_repos(parse_repos(Some(api)));
        assert!(repos.iter().any(|r| r.name == "rusty_future_app"), "nouveau programme découvert");
        assert!(!repos.iter().any(|r| r.name == "rusty_kit" || r.name == "rusty_x_server"), "exclus et serveurs retirés");
        assert!(repos.iter().any(|r| r.name == "rusty_photo"), "liste intégrée gardée");
        // Liste gardée relue telle quelle.
        let dir = std::env::temp_dir().join(format!("suite_install_cache_{}", std::process::id()));
        let c = web::RepoListCache { etag: Some("\"abc\"".into()), body: api.into() };
        web::save_repo_cache(&dir, &c);
        assert_eq!(web::load_repo_cache(&dir), Some(c));
        assert!(merge_repos(parse_repos(web::load_repo_cache(&dir).map(|c| c.body).as_deref())).iter().any(|r| r.name == "rusty_future_app"));
        let _ = std::fs::remove_dir_all(&dir);
        // Texte illisible : rien ne casse, la liste intégrée reste.
        assert_eq!(merge_repos(parse_repos(Some("not json"))).len(), KNOWN_REPOS.len());
    }

    #[test]
    fn rate_limit_error_is_recognised() {
        assert!(is_rate_limited_error(RATE_LIMITED));
        assert!(!is_rate_limited_error("timeout"));
    }

    /// Réseau : la liste de l'organisation contient rusty_mockup (absent de la liste
    /// intégrée) et porte une étiquette de version pour les demandes suivantes.
    #[test]
    #[ignore]
    fn live_org_list_finds_new_programs() {
        let dir = std::env::temp_dir().join(format!("suite_install_live_{}", std::process::id()));
        let repos = fetch_org_repos_in(&dir);
        assert!(repos.iter().any(|r| r.name == "rusty_mockup"), "{:?}", repos.iter().map(|r| &r.name).collect::<Vec<_>>());
        assert!(web::load_repo_cache(&dir).and_then(|c| c.etag).is_some(), "étiquette gardée");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Network test against the real organisation: run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_check_all_repos() {
        for repo in fetch_org_repos() {
            let verdict = match fetch_latest_release(&repo.name) {
                Ok(Some(mut r)) => verify_release_installable(&repo.name, &mut r).map(|_| format!("OK ({})", r.tag_name)),
                Ok(None) => Err("aucune release".to_string()),
                Err(e) => Err(e.to_string()),
            };
            println!("[live] {:<24} -> {:?}", repo.name, verdict);
        }
    }

    /// Network test: a missing release must be rejected.
    #[test]
    #[ignore]
    fn live_missing_asset_is_rejected() {
        let mut rel = GithubRelease {
            tag_name: "does-not-exist".into(),
            assets: vec![ReleaseAsset {
                name: "none.exe".into(),
                browser_download_url: web::download_url("suite_install", "does-not-exist", "none.exe"),
                size: 0,
            }],
        };
        assert!(verify_release_installable("suite_install", &mut rel).is_err());
    }
}
