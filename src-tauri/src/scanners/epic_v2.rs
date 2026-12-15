//! The Epic Games Launcher "v2" (December 2026, `com.epicgames.eglv2`).
//!
//! It replaced the old launcher's files (`%ProgramData%\Epic\EpicGamesLauncher`
//! and `%LOCALAPPDATA%\EpicGamesLauncher`) with its own data folder,
//! `%LOCALAPPDATA%\com.epicgames.eglv2`:
//!
//! - `installations.jsonl`: a header line, then one install per line (`dir`,
//!   `namespace`, `itemId`, `artifactId` = the old AppName, `launchExecutable`,
//!   `complete`). No titles.
//! - `cache/prod/catalog-cache.json`: catalog items by item id (title, art,
//!   categories), like the old catcache.bin.
//! - `cache/prod/account/<account>/library-cache.json`: the account's library.
//! - `cache/prod/account/<account>/playtime-cache.json`: total play time per
//!   artifact, in seconds.
//! - `last-played.json`: per account, `ns:item:app` → last played time.
//!
//! Both launchers are read: PCs that haven't upgraded keep the old files.

use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn data_dir() -> Option<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let dir = PathBuf::from(local).join("com.epicgames.eglv2");
    dir.is_dir().then_some(dir)
}

/// One line of installations.jsonl.
#[derive(Debug, Clone, PartialEq)]
pub struct Installation {
    pub dir: PathBuf,
    pub namespace: String,
    pub item_id: String,
    /// The app name the old launcher used (`AppName`), and its launch links use.
    pub app_name: String,
    /// Relative to `dir`, with `\` separators.
    pub launch_executable: String,
    pub complete: bool,
}

pub fn installations() -> Vec<Installation> {
    data_dir()
        .and_then(|d| fs::read_to_string(d.join("installations.jsonl")).ok())
        .map(|text| parse_installations(&text))
        .unwrap_or_default()
}

pub fn parse_installations(text: &str) -> Vec<Installation> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        // The header line has no installationId.
        .filter(|v| v.get("installationId").is_some())
        .filter_map(|v| {
            let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::trim).unwrap_or("").to_string();
            let dir = s("dir");
            let app_name = s("artifactId");
            if dir.is_empty() || app_name.is_empty() {
                return None;
            }
            Some(Installation {
                dir: PathBuf::from(dir),
                namespace: s("namespace"),
                item_id: s("itemId"),
                app_name,
                launch_executable: s("launchExecutable").replace('/', "\\"),
                complete: v.get("complete").and_then(|x| x.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

/// catalog-cache.json items by catalog item id (each the `item` object).
pub fn catalog() -> HashMap<String, Value> {
    data_dir()
        .and_then(|d| fs::read_to_string(d.join("cache").join("prod").join("catalog-cache.json")).ok())
        .map(|text| parse_catalog(&text))
        .unwrap_or_default()
}

pub fn parse_catalog(text: &str) -> HashMap<String, Value> {
    let Ok(json) = serde_json::from_str::<Value>(text) else { return HashMap::new() };
    json.get("items")
        .and_then(|v| v.as_object())
        .map(|items| {
            items
                .iter()
                .filter_map(|(id, entry)| Some((id.clone(), entry.get("item")?.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// The signed-in account's cache folder: the most recently written one.
fn account_dir() -> Option<PathBuf> {
    let root = data_dir()?.join("cache").join("prod").join("account");
    fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .max_by_key(|e| newest_write(&e.path()))
        .map(|e| e.path())
}

fn newest_write(dir: &Path) -> Option<std::time::SystemTime> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| e.metadata().and_then(|m| m.modified()).ok())
        .max()
}

/// A game in the account's library.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryItem {
    pub namespace: String,
    pub item_id: String,
    pub app_name: String,
    pub title: String,
}

/// The account's library, or None when there's no v2 library cache.
pub fn library() -> Option<Vec<LibraryItem>> {
    let text = fs::read_to_string(account_dir()?.join("library-cache.json")).ok()?;
    Some(parse_library(&text))
}

pub fn parse_library(text: &str) -> Vec<LibraryItem> {
    let Ok(json) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    json.get("items")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter(|i| i.get("owned").and_then(|v| v.as_bool()).unwrap_or(false))
                .filter(|i| i.get("recordType").and_then(|v| v.as_str()) == Some("APPLICATION"))
                .filter_map(|i| {
                    let id = i.get("appId")?;
                    let s = |k: &str| id.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let app_name = s("appName");
                    if app_name.is_empty() {
                        return None;
                    }
                    Some(LibraryItem {
                        namespace: s("namespaceId"),
                        item_id: s("itemId"),
                        app_name,
                        title: i.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// App name → seconds played, for the signed-in account.
pub fn playtimes() -> HashMap<String, u64> {
    account_dir()
        .and_then(|d| fs::read_to_string(d.join("playtime-cache.json")).ok())
        .map(|text| parse_playtimes(&text))
        .unwrap_or_default()
}

pub fn parse_playtimes(text: &str) -> HashMap<String, u64> {
    let Ok(json) = serde_json::from_str::<Value>(text) else { return HashMap::new() };
    json.get("items")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|i| {
                    let app = i.get("artifactId")?.as_str()?.to_string();
                    let secs = i.get("totalTime")?.as_u64()?;
                    (secs > 0).then_some((app, secs))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// App name → last played (RFC 3339), across the accounts on this PC.
pub fn last_played() -> HashMap<String, String> {
    data_dir()
        .and_then(|d| fs::read_to_string(d.join("last-played.json")).ok())
        .map(|text| parse_last_played(&text))
        .unwrap_or_default()
}

pub fn parse_last_played(text: &str) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let Ok(Value::Object(accounts)) = serde_json::from_str::<Value>(text) else { return out };
    for games in accounts.values() {
        let Some(games) = games.as_object() else { continue };
        for (key, when) in games {
            let (Some(app), Some(when)) = (key.rsplit(':').next(), when.as_str()) else { continue };
            // RFC 3339 times in UTC compare correctly as text.
            if out.get(app).map_or(true, |t| when > t.as_str()) {
                out.insert(app.to_string(), when.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_installations() {
        let text = r#"{"version":1,"writtenAt":"2026-12-15T09:51:23Z","entries":2}
{"installationId":"1A1D","complete":true,"dir":"C:\\Program Files\\Epic Games\\Brotato","platform":"Windows","namespace":"3b39","itemId":"5184","artifactId":"e8bbb84be35640cda646233152ff3428","launchExecutable":"Brotato.exe"}
{"installationId":"2DCE","complete":false,"dir":"C:\\Program Files\\Epic Games\\UE_4.27","namespace":"ue","itemId":"3ddb","artifactId":"UE_4.27","launchExecutable":"Engine/Binaries/Win64/UE4Editor.exe"}
not json
"#;
        let all = parse_installations(text);
        assert_eq!(all.len(), 2);
        assert_eq!(
            all[0],
            Installation {
                dir: PathBuf::from("C:\\Program Files\\Epic Games\\Brotato"),
                namespace: "3b39".into(),
                item_id: "5184".into(),
                // The same id the old launcher's manifest had as AppName.
                app_name: "e8bbb84be35640cda646233152ff3428".into(),
                launch_executable: "Brotato.exe".into(),
                complete: true,
            }
        );
        assert!(!all[1].complete);
        assert_eq!(all[1].launch_executable, "Engine\\Binaries\\Win64\\UE4Editor.exe");
    }

    #[test]
    fn reads_catalog_library_and_play() {
        let catalog = parse_catalog(r#"{"items":{"5184":{"item":{"id":"5184","title":"Brotato"},"expiresAt":1}},"schemaVersion":1}"#);
        assert_eq!(catalog["5184"]["title"], "Brotato");

        let library = parse_library(r#"{"items":[
            {"appId":{"namespaceId":"3b39","itemId":"5184","appName":"e8bb"},"recordType":"APPLICATION","title":"Brotato","owned":true},
            {"appId":{"namespaceId":"x","itemId":"y","appName":"z"},"recordType":"APPLICATION","title":"Gone","owned":false},
            {"appId":{"namespaceId":"x","itemId":"y","appName":"b"},"recordType":"BUNDLE","title":"Bundle","owned":true}
        ]}"#);
        assert_eq!(library, vec![LibraryItem { namespace: "3b39".into(), item_id: "5184".into(), app_name: "e8bb".into(), title: "Brotato".into() }]);

        let play = parse_playtimes(r#"{"items":[{"accountId":"a","artifactId":"e8bb","totalTime":507271},{"accountId":"a","artifactId":"zero","totalTime":0}]}"#);
        assert_eq!(play.len(), 1);
        assert_eq!(play["e8bb"], 507271);

        let last = parse_last_played(r#"{"acct1":{"3b39:5184:e8bb":"2026-11-27T06:39:39.501+00:00"},"acct2":{"3b39:5184:e8bb":"2025-01-01T00:00:00.000+00:00"}}"#);
        assert_eq!(last["e8bb"], "2026-11-27T06:39:39.501+00:00");
    }
}
