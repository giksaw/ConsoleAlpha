//! Riot Games (VALORANT, League of Legends, Legends of Runeterra, 2XKO).
//!
//! The Riot Client registers each game in Windows' Uninstall list as
//! `"…\Riot Client\RiotClientServices.exe" --uninstall-product=valorant
//! --uninstall-patchline=live`. Games are started through that same client with
//! `--launch-product` / `--launch-patchline`, as Riot's own shortcuts do, so it
//! handles login, patching and Vanguard. When the registry has nothing, the
//! client's per-game settings under `%ProgramData%\Riot Games\Metadata` are read
//! instead.

use super::common::{
    flag_value, folder_name, icon_exe, id_part, make_entry, read_text, split_command,
    uninstall_entries, UninstallEntry,
};
use crate::models::{GameEntry, GameSource};
use crate::scanners::PlatformScanner;
use std::fs;
use std::path::{Path, PathBuf};

pub struct RiotScanner;

#[derive(Debug, PartialEq)]
struct RiotGame {
    product: String,
    patchline: String,
    name: String,
    dir: PathBuf,
    /// RiotClientServices.exe as named by the game's own uninstall entry.
    client: Option<PathBuf>,
}

impl PlatformScanner for RiotScanner {
    fn scan(&self) -> Vec<GameEntry> {
        let data = riot_data_dir();
        let default_client = read_text(&data.join("RiotClientInstalls.json"))
            .and_then(|json| client_from_installs(&json))
            .filter(|p| p.is_file());

        let mut found: Vec<RiotGame> = uninstall_entries().iter().filter_map(from_uninstall_entry).collect();
        for game in metadata_games(&data.join("Metadata")) {
            if !found.iter().any(|g| g.product == game.product && g.patchline == game.patchline) {
                found.push(game);
            }
        }

        found
            .into_iter()
            .filter_map(|g| {
                if !g.dir.is_dir() {
                    return None; // stale entry: nothing to launch
                }
                let client = g.client.filter(|c| c.is_file()).or_else(|| default_client.clone())?;
                let launch = format!(
                    "{} --launch-product={} --launch-patchline={}",
                    client.to_string_lossy(),
                    g.product,
                    g.patchline
                );
                Some(make_entry(
                    GameSource::Riot,
                    riot_id(&g.product, &g.patchline),
                    g.name,
                    &g.dir,
                    Some(client),
                    Some(launch),
                    None,
                ))
            })
            .collect()
    }
}

fn riot_data_dir() -> PathBuf {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    PathBuf::from(program_data).join("Riot Games")
}

/// `riot_valorant`, or `riot_valorant.pbe` for a test patchline.
fn riot_id(product: &str, patchline: &str) -> String {
    if patchline.eq_ignore_ascii_case("live") {
        format!("riot_{}", id_part(product))
    } else {
        format!("riot_{}.{}", id_part(product), id_part(patchline))
    }
}

/// A game from its Riot Client uninstall entry; None for anything else,
/// including the Riot Client itself.
fn from_uninstall_entry(e: &UninstallEntry) -> Option<RiotGame> {
    let (program, _) = split_command(&e.uninstall_string)?;
    let program = PathBuf::from(program);
    let is_client = program
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("RiotClientServices.exe"));
    if !is_client {
        return None;
    }
    let product = flag_value(&e.uninstall_string, "--uninstall-product")?;
    if product.eq_ignore_ascii_case("riot_client") {
        return None;
    }
    let patchline = flag_value(&e.uninstall_string, "--uninstall-patchline").unwrap_or_else(|| "live".into());
    let dir = if e.install_location.is_empty() {
        icon_exe(&e.display_icon)?.parent()?.to_path_buf()
    } else {
        PathBuf::from(e.install_location.replace('/', "\\"))
    };
    let name = if e.display_name.is_empty() { product_name(&product, &dir) } else { e.display_name.clone() };
    Some(RiotGame { product, patchline, name, dir, client: Some(program) })
}

/// Games from `Metadata\<product>.<patchline>\<product>.<patchline>.product_settings.yaml`.
fn metadata_games(metadata: &Path) -> Vec<RiotGame> {
    let Ok(entries) = fs::read_dir(metadata) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|entry| {
            let folder = entry.file_name().to_string_lossy().to_string();
            let (product, patchline) = folder.split_once('.')?;
            if product.eq_ignore_ascii_case("riot_client") {
                return None;
            }
            let settings = entry.path().join(format!("{}.product_settings.yaml", folder));
            let dir = yaml_value(&read_text(&settings)?, "product_install_full_path")?;
            let dir = PathBuf::from(dir.replace('/', "\\"));
            Some(RiotGame {
                name: product_name(product, &dir),
                product: product.to_string(),
                patchline: patchline.to_string(),
                dir,
                client: None,
            })
        })
        .collect()
}

/// A top-level `key: value` from a simple YAML file, quotes removed.
fn yaml_value(yaml: &str, key: &str) -> Option<String> {
    yaml.lines().find_map(|line| {
        let rest = line.strip_prefix(key)?.trim_start().strip_prefix(':')?;
        let value = rest.trim().trim_matches(|c| c == '"' || c == '\'').trim();
        (!value.is_empty()).then(|| value.to_string())
    })
}

/// The Riot Client from `RiotClientInstalls.json` (`rc_default`, else `rc_live`).
fn client_from_installs(json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    ["rc_default", "rc_live"]
        .iter()
        .find_map(|k| v.get(*k).and_then(|p| p.as_str()).filter(|s| !s.is_empty()))
        .map(|s| PathBuf::from(s.replace('/', "\\")))
}

/// Display names for Riot's product ids, for when Windows records none.
fn product_name(product: &str, dir: &Path) -> String {
    match product.to_ascii_lowercase().as_str() {
        "valorant" => "VALORANT".into(),
        "league_of_legends" => "League of Legends".into(),
        "bacon" => "Legends of Runeterra".into(),
        "lion" => "2XKO".into(),
        _ => {
            // `…\VALORANT\live` → "VALORANT": skip a patchline-named last folder.
            let last = folder_name(dir);
            if matches!(last.to_ascii_lowercase().as_str(), "live" | "pbe") {
                dir.parent().map(folder_name).unwrap_or(last)
            } else {
                last
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, location: &str, uninstall: &str, icon: &str) -> UninstallEntry {
        UninstallEntry {
            key: format!("Riot Game {}", name),
            display_name: name.to_string(),
            install_location: location.to_string(),
            uninstall_string: uninstall.to_string(),
            display_icon: icon.to_string(),
        }
    }

    #[test]
    fn reads_riot_uninstall_entries() {
        let valorant = entry(
            "VALORANT",
            r"C:\Riot Games\VALORANT\live",
            r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=valorant --uninstall-patchline=live"#,
            r"C:\Riot Games\VALORANT\live\VALORANT.exe",
        );
        assert_eq!(
            from_uninstall_entry(&valorant),
            Some(RiotGame {
                product: "valorant".into(),
                patchline: "live".into(),
                name: "VALORANT".into(),
                dir: PathBuf::from(r"C:\Riot Games\VALORANT\live"),
                client: Some(PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe")),
            })
        );

        let league = entry(
            "",
            "C:/Riot Games/League of Legends",
            r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=league_of_legends --uninstall-patchline=live"#,
            "",
        );
        let lol = from_uninstall_entry(&league).unwrap();
        assert_eq!(lol.name, "League of Legends");
        assert_eq!(lol.dir, PathBuf::from(r"C:\Riot Games\League of Legends"));

        let client = entry("Riot Client", r"C:\Riot Games\Riot Client", r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=riot_client"#, "");
        assert_eq!(from_uninstall_entry(&client), None);
        let other = entry("Hades", r"D:\Hades", r#""D:\Hades\unins000.exe" --uninstall-product=x"#, "");
        assert_eq!(from_uninstall_entry(&other), None);
    }

    #[test]
    fn reads_client_settings_files() {
        let yaml = "product_install_full_path: \"C:/Riot Games/VALORANT/live\"\nproduct_install_root: \"C:/Riot Games\"\n";
        assert_eq!(yaml_value(yaml, "product_install_full_path").as_deref(), Some("C:/Riot Games/VALORANT/live"));
        assert_eq!(yaml_value(yaml, "missing"), None);

        let installs = r#"{"associated_client":{},"rc_default":"C:/Riot Games/Riot Client/RiotClientServices.exe","rc_live":""}"#;
        assert_eq!(
            client_from_installs(installs),
            Some(PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe"))
        );
    }

    /// Scans this PC: `cargo test --lib riot::tests::live_riot -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_riot() {
        let games = RiotScanner.scan();
        for g in &games {
            println!("{} | {} | {} | {}", g.id, g.name, g.install_path, g.launch_command);
        }
        assert!(!games.is_empty(), "no Riot games found");
    }

    #[test]
    fn ids_and_names() {
        assert_eq!(riot_id("valorant", "live"), "riot_valorant");
        assert_eq!(riot_id("valorant", "pbe"), "riot_valorant.pbe");
        assert_eq!(product_name("bacon", Path::new(r"C:\Riot Games\LoR\live")), "Legends of Runeterra");
        assert_eq!(product_name("newgame", Path::new(r"C:\Riot Games\New Game\live")), "New Game");
    }
}
