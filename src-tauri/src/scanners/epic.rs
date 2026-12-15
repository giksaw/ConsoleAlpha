use crate::models::{GameEntry, GameSource};
use crate::scanners::epic_v2::{self, Installation};
use crate::scanners::PlatformScanner;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub struct EpicScanner;

/// Installed Epic games from the new launcher (v2) and the old one's
/// manifests, merged by app name (v2 wins: it takes over the old installs).
impl PlatformScanner for EpicScanner {
    fn scan(&self) -> Vec<GameEntry> {
        let mut games = scan_v2();
        let mut seen: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();

        let manifest_dir = PathBuf::from(
            std::env::var("ProgramData")
                .unwrap_or_else(|_| "C:\\ProgramData".to_string()),
        )
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");

        if manifest_dir.exists() {
            for entry in walkdir::WalkDir::new(&manifest_dir)
                .max_depth(1)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("item") {
                    if let Some(game) = parse_manifest(path) {
                        if seen.insert(game.id.clone()) {
                            games.push(game);
                        }
                    }
                }
            }
        }

        games
    }
}

fn scan_v2() -> Vec<GameEntry> {
    let installs = epic_v2::installations();
    if installs.is_empty() {
        return Vec::new();
    }
    let catalog = epic_v2::catalog();
    let library: HashMap<String, String> = epic_v2::library()
        .unwrap_or_default()
        .into_iter()
        .map(|l| (l.app_name, l.title))
        .collect();
    let last_played = epic_v2::last_played();
    installs
        .iter()
        .filter_map(|i| v2_game(i, catalog.get(&i.item_id), library.get(&i.app_name), last_played.get(&i.app_name)))
        .collect()
}

/// A finished v2 install as a library game. Engines (namespace "ue"), add-ons
/// and installs still downloading are left out.
fn v2_game(
    install: &Installation,
    item: Option<&serde_json::Value>,
    library_title: Option<&String>,
    last_played: Option<&String>,
) -> Option<GameEntry> {
    if !install.complete || install.namespace == "ue" {
        return None;
    }
    if item.is_some_and(|it| !crate::services::epic_library::is_base_game(it)) {
        return None;
    }
    let title = item
        .and_then(|it| it.get("title")?.as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| library_title.filter(|t| !t.is_empty()).cloned())
        .or_else(|| install.dir.file_name().map(|n| n.to_string_lossy().to_string()))?;
    let install_location = install.dir.to_string_lossy().to_string();
    let executable_path = install.dir.join(&install.launch_executable);
    Some(GameEntry {
        id: format!("epic_{}", install.app_name),
        name: title,
        description: None,
        install_path: install_location,
        executable_path: executable_path.to_string_lossy().to_string(),
        launch_command: launch_uri(&install.namespace, &install.item_id, &install.app_name),
        cover_image_path: item.and_then(crate::services::epic_library::cover_url),
        source: GameSource::Epic,
        last_played: last_played.cloned(),
        total_playtime_seconds: 0,
        is_installed: install.dir.exists(),
    })
}

/// Launch through the Epic launcher, not the exe: most Epic titles need the
/// launcher's login token and fail or bounce back when started directly.
fn launch_uri(namespace: &str, item: &str, app_name: &str) -> String {
    if namespace.is_empty() || item.is_empty() {
        format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", app_name)
    } else {
        format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            namespace, item, app_name
        )
    }
}

fn parse_manifest(path: &Path) -> Option<GameEntry> {
    let content = fs::read_to_string(path).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&content).ok()?;

    let display_name = manifest.get("DisplayName")?.as_str()?.to_string();
    let install_location = manifest.get("InstallLocation")?.as_str()?.to_string();
    let app_name = manifest.get("AppName")?.as_str()?.to_string();
    let launch_exe = manifest.get("LaunchExecutable")?.as_str()?.to_string();

    // Skip DLC and add-ons: they have their own manifest but launch via the base game.
    let str_field = |key: &str| {
        manifest
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    if manifest.get("bIsApplication").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    // An install still downloading is shown as an owned game with progress.
    if manifest.get("bIsIncompleteInstall").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    if str_field("MainGameAppName").is_some_and(|main| main != app_name) {
        return None;
    }

    let install_path = PathBuf::from(&install_location);
    let executable_path = install_path.join(&launch_exe);

    let launch_command = launch_uri(
        str_field("CatalogNamespace").as_deref().unwrap_or(""),
        str_field("CatalogItemId").as_deref().unwrap_or(""),
        &app_name,
    );

    // Some Epic titles ship a cover thumbnail in the manifest; use it when present.
    let cover_image_path = manifest
        .get("VaultThumbnailUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());

    Some(GameEntry {
        id: format!("epic_{}", app_name),
        name: display_name,
        description: None,
        install_path: install_location,
        executable_path: executable_path.to_string_lossy().to_string(),
        launch_command,
        cover_image_path,
        source: GameSource::Epic,
        last_played: None,
        total_playtime_seconds: 0,
        is_installed: install_path.exists(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_installs_become_games() {
        let install = |complete: bool, ns: &str| Installation {
            dir: PathBuf::from("C:\\Program Files\\Epic Games\\Brotato"),
            namespace: ns.into(),
            item_id: "5184".into(),
            app_name: "e8bb".into(),
            launch_executable: "Brotato.exe".into(),
            complete,
        };
        let item = serde_json::json!({
            "title": "Brotato",
            "categories": [{"path": "games"}, {"path": "applications"}],
            "mainGameItem": null,
            "keyImages": [{"type": "DieselGameBoxTall", "url": "https://cdn1.epicgames.com/tall.jpg"}]
        });
        let when = "2026-11-27T06:39:39.501+00:00".to_string();
        let g = v2_game(&install(true, "3b39"), Some(&item), None, Some(&when)).unwrap();
        // Same id as the old launcher's manifest gave, so favorites and covers carry over.
        assert_eq!(g.id, "epic_e8bb");
        assert_eq!(g.name, "Brotato");
        assert_eq!(g.executable_path, "C:\\Program Files\\Epic Games\\Brotato\\Brotato.exe");
        assert_eq!(g.launch_command, "com.epicgames.launcher://apps/3b39%3A5184%3Ae8bb?action=launch&silent=true");
        assert_eq!(g.cover_image_path.as_deref(), Some("https://cdn1.epicgames.com/tall.jpg"));
        assert_eq!(g.last_played, Some(when));

        // Still downloading, or an engine: not a game in the library.
        assert!(v2_game(&install(false, "3b39"), Some(&item), None, None).is_none());
        assert!(v2_game(&install(true, "ue"), Some(&item), None, None).is_none());
        // An add-on.
        let dlc = serde_json::json!({"title": "DLC", "categories": [{"path": "addons"}], "mainGameItem": {"id": "x"}});
        assert!(v2_game(&install(true, "3b39"), Some(&dlc), None, None).is_none());
        // Not in the catalog cache: the library's title, then the folder name.
        let lib = "Brotato!".to_string();
        assert_eq!(v2_game(&install(true, "3b39"), None, Some(&lib), None).unwrap().name, "Brotato!");
        assert_eq!(v2_game(&install(true, "3b39"), None, None, None).unwrap().name, "Brotato");
    }

    /// This PC: `cargo test --lib live_epic_scan -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_epic_scan() {
        for g in EpicScanner.scan() {
            println!("{} | {} | {} | {:?} | {:?}", g.id, g.name, g.launch_command, g.last_played, g.cover_image_path);
        }
    }
}
