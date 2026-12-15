pub mod game_folders;

use crate::models::{CoverSuggestion, DetectedStore, GameEntry, StoreConfig};
use crate::services::aggregator::LibraryAggregator;
use crate::services::cache::CacheService;
use crate::services::http::{encode_query, http_client};
use crate::services::trending::{self, FilterOptions, StoreFilters, StorePage};
use crate::services::torrent::{self, TorrentCheck};
use crate::services::launcher::{shell_open, GameLauncher};
use crate::services::store_library::{self, InstallStatus, LibraryGame};
use crate::services::uninstall::{self, UninstallPlan};
use crate::services::free_games::{self, FreeGames};
use tauri::State;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    /// Where the game cache, favorites and store config live (the app data dir).
    pub cache_dir: PathBuf,
}

/// Copy the data directory out of the shared state, releasing the lock at once.
fn data_dir(state: &State<'_, Mutex<AppState>>) -> Result<PathBuf, String> {
    state
        .lock()
        .map(|s| s.cache_dir.clone())
        .map_err(|_| "App state is unavailable".to_string())
}

/// Scan every enabled store. Runs on the blocking pool: a sync command would run
/// on the main thread and freeze the window for the whole scan.
#[tauri::command]
pub async fn scan_all_games(state: State<'_, Mutex<AppState>>) -> Result<Vec<GameEntry>, String> {
    let dir = data_dir(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let store_config = StoreConfig::load(&dir.join("store_config.json"));
        let games = LibraryAggregator::new().scan_enabled(&store_config.enabled_stores());
        if let Err(e) = CacheService::new(dir).save(&games) {
            eprintln!("[cache] {}", e);
        }
        games
    })
    .await
    .map_err(|e| format!("Scan failed: {}", e))
}

#[tauri::command]
pub fn get_cached_games(state: State<'_, Mutex<AppState>>) -> Result<Vec<GameEntry>, String> {
    let state = state.lock().unwrap();
    let cache = CacheService::new(state.cache_dir.clone());
    match cache.load() {
        Some(games) => Ok(games),
        None => Ok(Vec::new()),
    }
}

#[tauri::command]
pub fn launch_game(game: GameEntry) -> Result<(), String> {
    let launcher = GameLauncher::new();
    launcher.launch(&game)
}

/// Rescan one store and merge it into the cached library. Returns the full
/// library, so other stores' games are kept rather than overwritten.
#[tauri::command]
pub async fn rescan_platform(
    platform: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<GameEntry>, String> {
    let dir = data_dir(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let fresh = LibraryAggregator::new().scan_platform(&platform);
        // Scanner ids are "<store>_<id>" (steam_, epic_, gog_).
        let prefix = format!("{}_", platform.to_lowercase());
        let cache = CacheService::new(dir);
        let mut games: Vec<GameEntry> = cache
            .load()
            .unwrap_or_default()
            .into_iter()
            .filter(|g| !g.id.starts_with(&prefix))
            .collect();
        games.extend(fresh);
        cache.save(&games)?;
        Ok(games)
    })
    .await
    .map_err(|e| format!("Rescan failed: {}", e))?
}

#[tauri::command]
pub fn toggle_favorite(
    game_id: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<HashSet<String>, String> {
    let state = state.lock().unwrap();
    let cache = CacheService::new(state.cache_dir.clone());
    let mut favorites = cache.load_favorites();
    if favorites.contains(&game_id) {
        favorites.remove(&game_id);
    } else {
        favorites.insert(game_id);
    }
    cache.save_favorites(&favorites)?;
    Ok(favorites)
}

#[tauri::command]
pub fn get_favorites(state: State<'_, Mutex<AppState>>) -> Result<HashSet<String>, String> {
    let state = state.lock().unwrap();
    let cache = CacheService::new(state.cache_dir.clone());
    Ok(cache.load_favorites())
}

#[tauri::command]
pub fn get_game_details(game_id: String, state: State<'_, Mutex<AppState>>) -> Result<Option<GameEntry>, String> {
    let state = state.lock().unwrap();
    let cache = CacheService::new(state.cache_dir.clone());
    let games = cache.load().unwrap_or_default();
    Ok(games.into_iter().find(|g| g.id == game_id))
}

#[tauri::command]
pub fn get_store_config(state: State<'_, Mutex<AppState>>) -> Result<StoreConfig, String> {
    let state = state.lock().unwrap();
    let config_path = state.cache_dir.join("store_config.json");
    Ok(StoreConfig::load(&config_path))
}

#[tauri::command]
pub fn set_store_config(
    config: StoreConfig,
    state: State<'_, Mutex<AppState>>,
) -> Result<StoreConfig, String> {
    let state = state.lock().unwrap();
    let config_path = state.cache_dir.join("store_config.json");
    config.save(&config_path)?;
    Ok(config)
}

/// Open a URL in the user's default browser. Only http(s) is allowed.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Only http(s) URLs are allowed".to_string());
    }
    shell_open(&url).map_err(|e| format!("Failed to open URL: {}", e))
}

/// Open a game's store page in the store's own app: the Steam client
/// (`store` "steam", `id` an app id) or the Epic Games Launcher ("epic", a
/// product slug). The link is built here from a checked id; the page never
/// passes a link to run.
#[tauri::command]
pub fn open_in_store_app(store: String, id: String) -> Result<(), String> {
    let link = match store.as_str() {
        "steam" if !id.is_empty() && id.len() <= 10 && id.chars().all(|c| c.is_ascii_digit()) => {
            format!("steam://store/{}", id)
        }
        "epic" if free_games::is_slug(&id) => format!("com.epicgames.launcher://store/p/{}", id),
        _ => return Err("Can't open that in a store app".to_string()),
    };
    shell_open(&link).map_err(|e| format!("Failed to open the store app: {}", e))
}

/// Games the user owns in a store ("steam", "epic") but hasn't installed.
#[tauri::command]
pub async fn get_store_library(store: String) -> Result<Vec<LibraryGame>, String> {
    tauri::async_runtime::spawn_blocking(move || store_library::owned_uninstalled_games(&store))
        .await
        .map_err(|e| format!("Library read failed: {}", e))
}

/// Ask the store client to install a game. The store opens its own install
/// dialog (pick a drive, confirm); the download then runs in that store.
#[tauri::command]
pub fn install_store_game(store: String, app_id: String) -> Result<(), String> {
    store_library::install(&store, &app_id)
}

/// Install progress for the given store ids.
#[tauri::command]
pub async fn store_install_status(store: String, app_ids: Vec<String>) -> Result<Vec<InstallStatus>, String> {
    tauri::async_runtime::spawn_blocking(move || store_library::install_status(&store, &app_ids))
        .await
        .map_err(|e| format!("Status read failed: {}", e))
}

/// Reveal an install folder in the OS file manager.
#[tauri::command]
pub fn open_game_folder(path: String) -> Result<(), String> {
    if !std::path::Path::new(&path).exists() {
        return Err(format!("Folder does not exist: {}", path));
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {}", e))?;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(opener)
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {}", e))?;
    }

    Ok(())
}

/// Which of these install folders / executables are gone from disk (missing,
/// or an empty folder left behind). A quick check for the Library's refresh,
/// far cheaper than a full store scan.
#[tauri::command]
pub async fn missing_paths(paths: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .filter(|p| !p.trim().is_empty() && !crate::scanners::common::install_present(p))
            .collect()
    })
    .await
    .map_err(|e| format!("Install check failed: {}", e))
}

/// How uninstalling this game would work, for the confirmation shown first.
/// Reads the registry, so it runs on the blocking pool.
#[tauri::command]
pub async fn uninstall_plan(game: GameEntry) -> Result<UninstallPlan, String> {
    tauri::async_runtime::spawn_blocking(move || uninstall::plan(&game))
        .await
        .map_err(|e| format!("Uninstall lookup failed: {}", e))
}

/// Start uninstalling a game through its store or its registered uninstaller.
/// The uninstaller is looked up here from the game's folder; the page never
/// passes a command to run.
#[tauri::command]
pub async fn uninstall_game(game: GameEntry) -> Result<UninstallPlan, String> {
    tauri::async_runtime::spawn_blocking(move || uninstall::run(&game))
        .await
        .map_err(|e| format!("Uninstall failed: {}", e))?
}

/// The Free games page: Epic's giveaways (now and next) and paid games that
/// are 100% off in other stores. Cached for 30 minutes unless `refresh`.
#[tauri::command]
pub async fn get_free_games(refresh: Option<bool>) -> Result<FreeGames, String> {
    Ok(free_games::free_games(&http_client()?, refresh.unwrap_or(false)).await)
}

/// Play time the stores record on this PC: game id → seconds. Steam, and
/// Epic with its new launcher. Read fresh each call, so it's current after a session ends.
#[tauri::command]
pub async fn get_playtimes() -> Result<std::collections::HashMap<String, u64>, String> {
    tauri::async_runtime::spawn_blocking(crate::services::playtime::playtimes)
        .await
        .map_err(|e| format!("Play time read failed: {}", e))
}

/// Whether a newer release is on GitHub. The Store build doesn't check (the
/// Store updates it) and answers with `store_build: true`.
#[tauri::command]
pub async fn check_for_update() -> Result<crate::services::updates::UpdateCheck, String> {
    crate::services::updates::check(&http_client()?).await
}

/// A page of one of the Trending page's tabs ("top_sellers", "new_trending",
/// "multiplayer", "most_played", "upcoming" or "search" with `query`), with
/// the filter panel's filters, starting at `start` (0, then the previous
/// page's `next_start`). Prices are in the user's region (Windows region setting).
#[tauri::command]
pub async fn browse_store(
    tab: String,
    query: Option<String>,
    filters: Option<StoreFilters>,
    start: Option<usize>,
) -> Result<StorePage, String> {
    trending::browse(
        &http_client()?,
        &tab,
        query.as_deref().unwrap_or(""),
        &filters.unwrap_or_default(),
        start.unwrap_or(0),
    )
    .await
}

/// Steam's user tags and the store languages, for the Trending filter panel.
#[tauri::command]
pub async fn store_filter_options() -> Result<FilterOptions, String> {
    trending::filter_options(&http_client()?).await
}

/// Whether the community download catalogs list a torrent for this game, for
/// the Discover page's details panel. Success with `available: false` is a
/// real answer; an error means no catalog could be read at all.
#[tauri::command]
pub async fn check_torrent_availability(name: String) -> Result<TorrentCheck, String> {
    torrent::check(&http_client()?, &name).await
}

/// Look up cover art for a game by name using the public Steam store search.
///
/// Many Epic/GOG/custom titles are also sold on Steam, so a name match gives
/// us high-quality 600x900 portrait art. The art's URL comes from each app's
/// asset list (newer games use hashed file names the old fixed URL misses);
/// apps without portrait art (DLC, soundtracks) are left out.
#[tauri::command]
pub async fn search_steam_covers(name: String) -> Result<Vec<CoverSuggestion>, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client()?;
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&cc=us&l=en",
        encode_query(trimmed)
    );
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam search failed: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("Steam search failed with status {}", response.status()));
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Invalid Steam response: {}", e))?;

    let mut titles: Vec<(u64, String)> = Vec::new();
    if let Some(items) = json.get("items").and_then(|v| v.as_array()) {
        for item in items.iter().take(10) {
            let Some(id) = item.get("id").and_then(|v| v.as_u64()) else { continue };
            let title = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            titles.push((id, title));
        }
    }
    if titles.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<u64> = titles.iter().map(|(id, _)| *id).collect();
    match trending::portrait_covers(&client, &ids).await {
        Ok(covers) => Ok(covers
            .into_iter()
            .map(|(id, item_name, cover)| {
                // The search's title is the one the user saw on the store.
                let name = titles
                    .iter()
                    .find(|(t, _)| *t == id)
                    .map(|(_, n)| n.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or(item_name);
                CoverSuggestion { id, name, cover }
            })
            .collect()),
        // The item API is down: fall back to the classic art URL, checked first.
        Err(_) => legacy_steam_covers(&client, titles).await,
    }
}

/// The pre-2024 fixed art URL for each app, keeping only those that exist.
async fn legacy_steam_covers(
    client: &reqwest::Client,
    candidates: Vec<(u64, String)>,
) -> Result<Vec<CoverSuggestion>, String> {
    let mut handles = Vec::new();
    for (index, (id, title)) in candidates.into_iter().take(5).enumerate() {
        let client = client.clone();
        handles.push(tauri::async_runtime::spawn(async move {
            let cover = format!(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/library_600x900.jpg",
                id
            );
            let has_art = match client.head(&cover).send().await {
                Ok(resp) => resp.status().is_success(),
                Err(_) => false,
            };
            (index, id, title, cover, has_art)
        }));
    }
    let mut found: Vec<(usize, CoverSuggestion)> = Vec::new();
    for handle in handles {
        if let Ok((index, id, title, cover, true)) = handle.await {
            found.push((index, CoverSuggestion { id, name: title, cover }));
        }
    }
    found.sort_by_key(|(index, _)| *index);
    Ok(found.into_iter().map(|(_, suggestion)| suggestion).collect())
}

/// GET a SteamGridDB API route with the user's key and return its `data` array.
async fn sgdb_get(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
) -> Result<Vec<serde_json::Value>, String> {
    let response = client
        .get(url)
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(|e| format!("SteamGridDB request failed: {}", e))?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => return Err("SteamGridDB rejected the API key".to_string()),
        404 => return Ok(Vec::new()),
        code => return Err(format!("SteamGridDB returned status {}", code)),
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Invalid SteamGridDB response: {}", e))?;
    Ok(json
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default())
}

/// Look up 600x900 portrait art on SteamGridDB, which covers games that aren't
/// sold on Steam. Needs the user's free API key (steamgriddb.com → Preferences
/// → API); the key is only ever sent to SteamGridDB.
#[tauri::command]
pub async fn search_steamgriddb_covers(
    name: String,
    api_key: String,
) -> Result<Vec<CoverSuggestion>, String> {
    let name = name.trim();
    let api_key = api_key.trim();
    if name.is_empty() || api_key.is_empty() {
        return Ok(Vec::new());
    }
    let client = http_client()?;

    let search_url = format!(
        "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
        encode_query(name)
    );
    let matches = sgdb_get(&client, &search_url, api_key).await?;

    // Fetch grids for the top few matches in parallel, keeping match order.
    let mut handles = Vec::new();
    for game in matches.iter().take(3) {
        let Some(id) = game.get("id").and_then(|v| v.as_u64()) else { continue };
        let title = game
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let client = client.clone();
        let key = api_key.to_string();
        handles.push(tauri::async_runtime::spawn(async move {
            let url = format!(
                "https://www.steamgriddb.com/api/v2/grids/game/{}?dimensions=600x900&types=static&nsfw=false&humor=false",
                id
            );
            let grids = sgdb_get(&client, &url, &key).await;
            (title, grids)
        }));
    }

    let mut out = Vec::new();
    for handle in handles {
        let Ok((title, grids)) = handle.await else { continue };
        // A bad key fails every request the same way; report it once.
        for grid in grids?.iter().take(6) {
            let (Some(id), Some(url)) = (
                grid.get("id").and_then(|v| v.as_u64()),
                grid.get("url").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            out.push(CoverSuggestion {
                id,
                name: title.clone(),
                cover: url.to_string(),
            });
        }
    }
    Ok(out)
}

/// Total size of every file under `path`, in bytes.
///
/// The walk can take a while on large games, so it runs on the blocking pool
/// rather than the UI thread.
#[tauri::command]
pub async fn get_game_size(path: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || compute_dir_size(&path))
        .await
        .map_err(|e| format!("Size lookup failed: {}", e))?
}

fn compute_dir_size(path: &str) -> Result<u64, String> {
    let root = std::path::Path::new(path);
    if !root.exists() {
        return Err("Install folder not found".to_string());
    }
    if root.is_file() {
        return std::fs::metadata(root)
            .map(|m| m.len())
            .map_err(|e| e.to_string());
    }

    let mut total: u64 = 0;
    for entry in walkdir::WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

fn dir_exists(path: &str) -> bool {
    !path.is_empty() && std::path::Path::new(path).exists()
}

fn reg_string(root: winreg::HKEY, subkey: &str, value: &str) -> Option<String> {
    use winreg::RegKey;
    let key = RegKey::predef(root).open_subkey(subkey).ok()?;
    key.get_value::<String, _>(value).ok()
}

fn reg_key_exists(root: winreg::HKEY, subkey: &str) -> bool {
    use winreg::RegKey;
    RegKey::predef(root).open_subkey(subkey).is_ok()
}

/// Detect which common game launchers are installed on this machine.
#[tauri::command]
pub fn detect_stores() -> Vec<DetectedStore> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let program_data =
        std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let local_appdata = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let pf = "C:\\Program Files";
    let pf86 = "C:\\Program Files (x86)";

    let mut stores = Vec::new();

    // Steam
    let steam = reg_string(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath")
        .map(|p| p.replace('/', "\\"))
        .filter(|p| dir_exists(p))
        .or_else(|| {
            let p = format!("{}\\Steam", pf86);
            if dir_exists(&p) {
                Some(p)
            } else {
                None
            }
        });
    stores.push(DetectedStore {
        id: "steam".into(),
        name: "Steam".into(),
        installed: steam.is_some(),
        path: steam,
    });

    // Epic Games: the new launcher (v2, its data folder) or the old one (manifests).
    let epic = crate::scanners::epic_v2::data_dir()
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|| {
            let old = format!("{}\\Epic\\EpicGamesLauncher\\Data\\Manifests", program_data);
            dir_exists(&old).then_some(old)
        });
    stores.push(DetectedStore {
        id: "epic".into(),
        name: "Epic Games".into(),
        installed: epic.is_some(),
        path: epic,
    });

    // GOG Galaxy
    let gog = reg_string(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\WOW6432Node\\GOG.com\\GalaxyClient",
        "path",
    )
    .filter(|p| dir_exists(p))
    .or_else(|| {
        let p = format!("{}\\GOG Galaxy", pf86);
        if dir_exists(&p) {
            Some(p)
        } else {
            None
        }
    });
    stores.push(DetectedStore {
        id: "gog".into(),
        name: "GOG Galaxy".into(),
        installed: gog.is_some(),
        path: gog,
    });

    // Battle.net
    let battlenet = {
        let p = format!("{}\\Battle.net", pf86);
        if dir_exists(&p) {
            Some(p)
        } else if reg_key_exists(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Blizzard Entertainment") {
            Some(format!("{}\\Battle.net", pf86))
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "battlenet".into(),
        name: "Battle.net".into(),
        installed: battlenet.is_some(),
        path: battlenet,
    });

    // Ubisoft Connect
    let ubisoft = {
        let p = format!("{}\\Ubisoft\\Ubisoft Game Launcher", pf86);
        if dir_exists(&p) {
            Some(p)
        } else if reg_key_exists(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Ubisoft") {
            Some(p)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "ubisoft".into(),
        name: "Ubisoft Connect".into(),
        installed: ubisoft.is_some(),
        path: ubisoft,
    });

    // EA App / Origin
    let ea = {
        let modern = format!("{}\\Electronic Arts\\EA Desktop", pf);
        let legacy = format!("{}\\Origin", pf86);
        if dir_exists(&modern) {
            Some(modern)
        } else if dir_exists(&legacy) {
            Some(legacy)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "ea".into(),
        name: "EA App".into(),
        installed: ea.is_some(),
        path: ea,
    });

    // Xbox / Microsoft Store
    let xbox = {
        let pkg = format!(
            "{}\\Packages\\Microsoft.GamingApp_8wekyb3d8bbwe",
            local_appdata
        );
        let store_pkg = format!(
            "{}\\Packages\\Microsoft.WindowsStore_8wekyb3d8bbwe",
            local_appdata
        );
        if dir_exists(&pkg) {
            Some(pkg)
        } else if dir_exists(&store_pkg) {
            Some(store_pkg)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "xbox".into(),
        name: "Xbox".into(),
        installed: xbox.is_some(),
        path: xbox,
    });

    // Amazon Games
    let amazon = {
        let p = format!("{}\\Amazon Games", pf);
        if dir_exists(&p) {
            Some(p)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "amazon".into(),
        name: "Amazon Games".into(),
        installed: amazon.is_some(),
        path: amazon,
    });

    // itch.io
    let itch = {
        let p = format!("{}\\itch", appdata);
        if dir_exists(&p) {
            Some(p)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "itch".into(),
        name: "itch.io".into(),
        installed: itch.is_some(),
        path: itch,
    });

    // Rockstar Games Launcher
    let rockstar = {
        let p = format!("{}\\Rockstar Games", pf);
        if dir_exists(&p) {
            Some(p)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "rockstar".into(),
        name: "Rockstar Games".into(),
        installed: rockstar.is_some(),
        path: rockstar,
    });

    // Riot Client (VALORANT, League of Legends): it records itself in ProgramData.
    let riot = {
        let data = format!("{}\\Riot Games", program_data);
        let default_dir = "C:\\Riot Games\\Riot Client".to_string();
        if dir_exists(&default_dir) {
            Some(default_dir)
        } else if std::path::Path::new(&format!("{}\\RiotClientInstalls.json", data)).is_file() {
            Some(data)
        } else {
            None
        }
    };
    stores.push(DetectedStore {
        id: "riot".into(),
        name: "Riot Games".into(),
        installed: riot.is_some(),
        path: riot,
    });

    stores
}
