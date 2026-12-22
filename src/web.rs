// =============================================================================
// web.rs — requêtes vers GitHub
//
// Pourquoi ce module : l'API `api.github.com` limite les requêtes anonymes à 60 par
// heure et par adresse IP, ce qui faisait échouer des installations. Les pages web
// (`github.com/.../releases/...`) et `raw.githubusercontent.com` n'entrent pas dans ce
// quota ; l'installeur les utilise donc partout où c'est possible.
//
// Règles :
//   - chaque requête de lecture (HEAD, redirection, texte) n'est faite qu'une fois par
//     exécution : la réponse réussie est mémorisée (`Memo`) ;
//   - sur 403/429, on arrête d'interroger GitHub (`is_limited`) et l'appelant affiche un
//     message ; les programmes déjà résolus restent installables ;
//   - le drapeau est remis à zéro par `reset` quand l'utilisateur relance le chargement.
// =============================================================================

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const ORG: &str = "rusty-suite";
/// Erreur renvoyée quand GitHub limite les requêtes : l'interface affiche un message
/// traduit au lieu de la réponse brute.
pub const RATE_LIMITED: &str = "github_rate_limited";

const WEB_BASE: &str = "https://github.com";
const RAW_BASE: &str = "https://raw.githubusercontent.com";
const USER_AGENT: &str = concat!("suite_install/", env!("CARGO_PKG_VERSION"));

// ── URL (fonctions pures) ─────────────────────────────────────────────────────

/// Page d'accueil de l'organisation : sert de test de connexion et de mesure de débit.
pub fn org_page_url() -> String {
    format!("{WEB_BASE}/{ORG}")
}

/// Adresse de téléchargement d'un fichier d'une release (fonction du kit).
pub fn download_url(repo: &str, tag: &str, asset: &str) -> String {
    rusty_core::update::asset_url(ORG, repo, tag, asset)
}

/// Adresse brute d'un fichier d'une branche.
pub fn raw_url(repo: &str, branch: &str, path: &str) -> String {
    format!("{RAW_BASE}/{ORG}/{repo}/{branch}/{path}")
}

/// Lit un fichier `SHA256SUMS` (« <hash>  <nom> », nom éventuellement précédé de `*`) :
/// renvoie les paires (nom, hash en minuscules).
pub fn parse_sha256sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            let valid = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
            valid.then(|| (name.to_string(), hash.to_lowercase()))
        })
        .collect()
}

// ── Mémorisation des réponses ─────────────────────────────────────────────────

/// Table de mémorisation : un calcul (une requête) par clé. Seuls les succès sont
/// gardés, pour qu'un échec réseau passager puisse être retenté après « Réessayer ».
pub struct Memo<T: Clone> {
    map: Mutex<HashMap<String, T>>,
}

impl<T: Clone> Memo<T> {
    pub fn new() -> Self {
        Self { map: Mutex::new(HashMap::new()) }
    }

    /// Renvoie la valeur mémorisée, sinon exécute `compute` et garde le succès.
    /// Le verrou n'est pas tenu pendant `compute` : les requêtes restent parallèles.
    pub fn get_or_try<E>(&self, key: &str, compute: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        if let Some(v) = self.map.lock().unwrap().get(key) {
            return Ok(v.clone());
        }
        let v = compute()?;
        self.map.lock().unwrap().insert(key.to_string(), v.clone());
        Ok(v)
    }
}

// ── Requêtes ──────────────────────────────────────────────────────────────────

/// Ce que l'installeur retient d'une réponse.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub location: Option<String>,
    pub content_length: Option<u64>,
    pub body: Option<String>,
}

impl Reply {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// HEAD en suivant les redirections (existence et taille d'un fichier).
    Head,
    /// GET en suivant les redirections, corps texte conservé.
    Text,
}

static LIMITED: AtomicBool = AtomicBool::new(false);

/// Vrai quand GitHub a répondu 403/429 : on n'envoie plus de requête.
pub fn is_limited() -> bool {
    LIMITED.load(Ordering::Relaxed)
}

static LOADED_ONCE: AtomicBool = AtomicBool::new(false);
static RETRY: AtomicBool = AtomicBool::new(false);

/// Vrai pendant un chargement relancé par l'utilisateur (pas le premier).
pub fn is_retry() -> bool {
    RETRY.load(Ordering::Relaxed)
}

/// Remet le drapeau à zéro (nouvelle tentative demandée par l'utilisateur).
pub fn reset() {
    LIMITED.store(false, Ordering::Relaxed);
    RETRY.store(LOADED_ONCE.swap(true, Ordering::Relaxed), Ordering::Relaxed);
}

fn memo() -> &'static Memo<Reply> {
    static MEMO: OnceLock<Memo<Reply>> = OnceLock::new();
    MEMO.get_or_init(Memo::new)
}

fn client() -> Result<&'static reqwest::blocking::Client, String> {
    static CLIENT: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| reqwest::blocking::Client::builder().user_agent(USER_AGENT).timeout(Duration::from_secs(20)).build().ok())
        .as_ref()
        .ok_or_else(|| "client HTTP indisponible".to_string())
}

/// Signale une limite de requêtes détectée ailleurs (ex. par le kit) : plus aucune requête.
pub fn mark_limited() {
    LIMITED.store(true, Ordering::Relaxed);
}

fn execute(kind: Kind, url: &str) -> Result<Reply, String> {
    if is_limited() {
        return Err(RATE_LIMITED.to_string());
    }
    let client = client()?;
    crate::logger::write("web", "INFO", &format!("{kind:?} {url}"));
    let request = match kind {
        Kind::Head => client.head(url),
        Kind::Text => client.get(url),
    };
    let resp = request.send().map_err(|e| format!("{url}: {e}"))?;
    let status = resp.status().as_u16();
    if status == 403 || status == 429 {
        LIMITED.store(true, Ordering::Relaxed);
        crate::logger::write("web", "WARN", &format!("Limite de requêtes GitHub atteinte ({status}) pour {url}"));
        return Err(RATE_LIMITED.to_string());
    }
    let header = |name| resp.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let location = header(reqwest::header::LOCATION);
    // En-tête lu à la main : `Response::content_length` vaut 0 pour une réponse à un HEAD.
    let content_length = header(reqwest::header::CONTENT_LENGTH).and_then(|v| v.parse().ok());
    let body = if matches!(kind, Kind::Text) && resp.status().is_success() { resp.text().ok() } else { None };
    Ok(Reply { status, location, content_length, body })
}

fn cached(kind: Kind, url: &str) -> Result<Reply, String> {
    memo().get_or_try(&format!("{kind:?} {url}"), || execute(kind, url))
}

/// HEAD (redirections suivies) : existence et taille d'un fichier.
pub fn head(url: &str) -> Result<Reply, String> {
    cached(Kind::Head, url)
}

/// Télécharge un petit fichier texte (`SHA256SUMS`, liste de dépôts).
pub fn text(url: &str) -> Result<Reply, String> {
    cached(Kind::Text, url)
}

/// Mesure du temps de réponse de la page de l'organisation (test de connexion), en ms.
/// Jamais mémorisée : elle mesure l'état du réseau à l'instant présent.
pub fn ping() -> Result<u64, String> {
    let start = std::time::Instant::now();
    let reply = execute(Kind::Head, &org_page_url())?;
    let ms = start.elapsed().as_millis() as u64;
    if reply.is_success() { Ok(ms) } else { Err(format!("HTTP {}", reply.status)) }
}

/// Télécharge la page de l'organisation et renvoie le débit mesuré (octets/s).
pub fn measure_speed() -> Result<u64, String> {
    if is_limited() {
        return Err(RATE_LIMITED.to_string());
    }
    let start = std::time::Instant::now();
    let bytes = client()?.get(org_page_url()).send().and_then(|r| r.bytes()).map_err(|e| e.to_string())?;
    let secs = start.elapsed().as_secs_f64().max(0.001);
    Ok((bytes.len() as f64 / secs) as u64)
}

/// Liste des dépôts publics (texte JSON) gardée sur le disque avec son étiquette de
/// version (`ETag`) : les nouveaux programmes apparaissent sans recompiler l'installeur.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RepoListCache {
    pub etag: Option<String>,
    pub body: String,
}

/// Fichier de la liste gardée.
pub fn repo_cache_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("repos_cache.json")
}

pub fn load_repo_cache(dir: &std::path::Path) -> Option<RepoListCache> {
    std::fs::read_to_string(repo_cache_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

pub fn save_repo_cache(dir: &std::path::Path, c: &RepoListCache) {
    if let Ok(text) = serde_json::to_string(c) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(repo_cache_path(dir), text);
    }
}

/// Résultat d'une demande conditionnelle de la liste.
#[derive(Debug, Clone, PartialEq)]
pub enum RepoListReply {
    /// Liste changée (nouveau texte et nouvelle étiquette).
    Changed(RepoListCache),
    /// Inchangée depuis l'étiquette envoyée (réponse 304, hors quota de GitHub).
    Unchanged,
}

/// Une seule requête d'API de la session : liste des dépôts publics, **conditionnelle**
/// (`If-None-Match`) quand une liste est déjà gardée. GitHub ne décompte pas les réponses
/// 304 de la limite de 60 requêtes/heure : on peut demander à chaque lancement.
/// Les échecs (dont la limite) ne bloquent rien : l'appelant reprend la liste gardée.
pub fn api_org_repos(etag: Option<&str>) -> Result<RepoListReply, String> {
    static ONCE: OnceLock<Result<RepoListReply, String>> = OnceLock::new();
    ONCE.get_or_init(|| {
        let url = format!("https://api.github.com/users/{ORG}/repos?per_page=100&type=public");
        crate::logger::write("web", "INFO", &format!("GET {url}"));
        let mut req = client()?.get(&url);
        if let Some(tag) = etag {
            req = req.header(reqwest::header::IF_NONE_MATCH, tag);
        }
        let resp = req.send().map_err(|e| e.to_string())?;
        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(RepoListReply::Unchanged);
        }
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let etag = resp.headers().get(reqwest::header::ETAG).and_then(|v| v.to_str().ok()).map(str::to_string);
        let body = resp.text().map_err(|e| e.to_string())?;
        Ok(RepoListReply::Changed(RepoListCache { etag, body }))
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn urls_are_web_endpoints_not_api() {
        for u in [download_url("r", "v1", "r.exe"), raw_url("r", "main", "a/b"), org_page_url()] {
            assert!(!u.contains("api.github.com"), "{u}");
        }
        assert_eq!(download_url("r", "v1", "SHA256SUMS"), "https://github.com/rusty-suite/r/releases/download/v1/SHA256SUMS");
    }

    #[test]
    fn sha256sums_are_parsed() {
        let h = "a".repeat(64);
        let text = format!("{h}  app.exe\n{}  *app-linux\nnot a line\n", "B".repeat(64));
        let parsed = parse_sha256sums(&text);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], ("app.exe".to_string(), h));
        assert_eq!(parsed[1], ("app-linux".to_string(), "b".repeat(64)));
    }

    #[test]
    fn memo_queries_each_key_once() {
        let memo: Memo<u32> = Memo::new();
        let calls = Cell::new(0);
        let run = |key: &str| memo.get_or_try::<()>(key, || { calls.set(calls.get() + 1); Ok(7) });
        assert_eq!(run("a"), Ok(7));
        assert_eq!(run("a"), Ok(7));
        assert_eq!(calls.get(), 1);
        assert_eq!(run("b"), Ok(7));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn memo_does_not_keep_failures() {
        let memo: Memo<u32> = Memo::new();
        let calls = Cell::new(0);
        let fail = memo.get_or_try(&"k".to_string(), || { calls.set(calls.get() + 1); Err::<u32, _>("x") });
        assert!(fail.is_err());
        assert_eq!(memo.get_or_try::<&str>("k", || { calls.set(calls.get() + 1); Ok(1) }), Ok(1));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn limit_flag_blocks_requests_until_reset() {
        LIMITED.store(true, Ordering::Relaxed);
        assert_eq!(head("https://example.invalid/x").unwrap_err(), RATE_LIMITED);
        reset();
        assert!(!is_limited());
    }
}
