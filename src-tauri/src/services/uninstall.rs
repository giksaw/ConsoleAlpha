//! Uninstalling a game the way its store would.
//!
//! The app never deletes game files itself. It hands the job to whoever
//! installed the game: Steam's own uninstall prompt, the uninstaller Windows
//! has registered for the game's folder (GOG, EA, Ubisoft, Battle.net, Amazon,
//! Rockstar and most installers), or, for stores with no uninstall link (Epic,
//! Xbox), the store's library / Windows' Installed apps page.

use crate::models::{GameEntry, GameSource};
use crate::scanners::common::{uninstall_entries, UninstallEntry};
use crate::services::aggregator::path_key;
use crate::services::launcher::shell_open;
use serde::Serialize;
use std::path::Path;

/// How a game would be uninstalled, for the confirmation the user sees first.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct UninstallPlan {
    /// "steam" | "registry" | "epic" | "xbox" | "none"
    pub kind: String,
    /// The program's name in Windows' list (for "registry"), so the user can
    /// see what will be uninstalled.
    pub name: Option<String>,
}

enum Method {
    Steam(String),
    Registry(UninstallEntry),
    Epic,
    Xbox,
    None,
}

fn method_for(game: &GameEntry) -> Method {
    if let Some(app_id) = game.id.strip_prefix("steam_") {
        if !app_id.is_empty() && app_id.chars().all(|c| c.is_ascii_digit()) {
            return Method::Steam(app_id.to_string());
        }
    }
    match game.source {
        GameSource::Epic => return Method::Epic,
        GameSource::Xbox => return Method::Xbox,
        _ => {}
    }
    match registry_entry_for(&game.install_path, &uninstall_entries()) {
        Some(entry) => Method::Registry(entry),
        None => Method::None,
    }
}

/// What uninstalling this game would do.
pub fn plan(game: &GameEntry) -> UninstallPlan {
    let (kind, name) = match method_for(game) {
        Method::Steam(_) => ("steam", None),
        Method::Registry(e) => ("registry", Some(e.display_name).filter(|n| !n.is_empty())),
        Method::Epic => ("epic", None),
        Method::Xbox => ("xbox", None),
        Method::None => ("none", None),
    };
    UninstallPlan { kind: kind.to_string(), name }
}

/// Start the uninstall. Every route shows its own confirmation or page, so
/// nothing is removed without the user agreeing there too.
pub fn run(game: &GameEntry) -> Result<UninstallPlan, String> {
    let planned = plan(game);
    match method_for(game) {
        Method::Steam(app_id) => shell_open(&format!("steam://uninstall/{}", app_id))
            .map_err(|e| format!("Couldn't reach Steam: {}", e))?,
        Method::Registry(entry) => {
            let (program, args) = split_command(&entry.uninstall_string)
                .ok_or_else(|| "The uninstaller's command line is empty".to_string())?;
            shell_execute(&program, &args)?;
        }
        Method::Epic => shell_open("com.epicgames.launcher://store/library")
            .map_err(|e| format!("Couldn't open Epic Games: {}", e))?,
        Method::Xbox => shell_open("ms-settings:appsfeatures")
            .map_err(|e| format!("Couldn't open Installed apps: {}", e))?,
        Method::None => return Err("No uninstaller found for this game".to_string()),
    }
    Ok(planned)
}

/// The registered uninstaller for a game folder: an entry whose install
/// location is that folder, or (when the entry records none) whose
/// uninstaller sits directly in it (GOG's `unins000.exe`). Never a folder
/// above or below the game's, so a broad path can't match another program.
fn registry_entry_for(install_path: &str, entries: &[UninstallEntry]) -> Option<UninstallEntry> {
    let target = path_key(install_path);
    if target.is_empty() || !target.contains('\\') {
        return None;
    }
    let usable = |e: &&UninstallEntry| !e.uninstall_string.trim().is_empty();
    entries
        .iter()
        .filter(usable)
        .find(|e| path_key(&e.install_location) == target)
        .or_else(|| {
            entries.iter().filter(usable).find(|e| {
                e.install_location.trim().is_empty()
                    && split_command(&e.uninstall_string)
                        .and_then(|(program, _)| {
                            Path::new(&program).parent().map(|p| path_key(&p.to_string_lossy()))
                        })
                        .is_some_and(|dir| dir == target)
            })
        })
        .cloned()
}

/// Split an UninstallString into program and arguments:
/// `"C:\G\unins000.exe" /SILENT` → (`C:\G\unins000.exe`, `/SILENT`),
/// `C:\Program Files\X\uninstall.exe -x` → up to `.exe`,
/// `MsiExec.exe /X{GUID}` → (`MsiExec.exe`, `/X{GUID}`).
fn split_command(command: &str) -> Option<(String, String)> {
    let s = command.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some((rest[..end].to_string(), rest[end + 1..].trim().to_string()));
    }
    // Unquoted: the program ends at ".exe" (it may contain spaces).
    let lower = s.to_ascii_lowercase();
    if let Some(i) = lower.find(".exe") {
        let end = i + 4;
        return Some((s[..end].to_string(), s[end..].trim().to_string()));
    }
    let mut parts = s.splitn(2, char::is_whitespace);
    let program = parts.next()?.to_string();
    Some((program, parts.next().unwrap_or("").trim().to_string()))
}

/// Run a program the way Explorer would, so an uninstaller that needs admin
/// rights gets its UAC prompt (spawning it directly fails with error 740).
#[cfg(target_os = "windows")]
fn shell_execute(program: &str, args: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }
    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }
    const SW_SHOWNORMAL: i32 = 1;

    let verb = wide("open");
    let file = wide(program);
    let params = wide(args);
    let dir = Path::new(program)
        .parent()
        .filter(|p| p.is_dir())
        .map(|p| wide(&p.to_string_lossy()));
    // SAFETY: every pointer is a NUL-terminated UTF-16 buffer that outlives the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            if args.is_empty() { std::ptr::null() } else { params.as_ptr() },
            dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    // Values above 32 mean success; 5 is "access denied" (UAC declined).
    match result {
        r if r > 32 => Ok(()),
        5 => Err("The uninstaller wasn't allowed to run".to_string()),
        r => Err(format!("Couldn't start the uninstaller (error {})", r)),
    }
}

#[cfg(not(target_os = "windows"))]
fn shell_execute(program: &str, args: &str) -> Result<(), String> {
    std::process::Command::new(program)
        .args(args.split_whitespace())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, location: &str, uninstall: &str) -> UninstallEntry {
        UninstallEntry {
            key: name.to_string(),
            display_name: name.to_string(),
            install_location: location.to_string(),
            uninstall_string: uninstall.to_string(),
            display_icon: String::new(),
        }
    }

    #[test]
    fn splits_uninstall_commands() {
        assert_eq!(
            split_command(r#""C:\GOG Games\Hades\unins000.exe" /SILENT"#),
            Some((r"C:\GOG Games\Hades\unins000.exe".into(), "/SILENT".into()))
        );
        assert_eq!(
            split_command(r"C:\Program Files\Ubi Game\uninstall.exe -x"),
            Some((r"C:\Program Files\Ubi Game\uninstall.exe".into(), "-x".into()))
        );
        assert_eq!(
            split_command("MsiExec.exe /X{1234-ABCD}"),
            Some(("MsiExec.exe".into(), "/X{1234-ABCD}".into()))
        );
        assert_eq!(split_command("  "), None);
    }

    #[test]
    fn matches_the_games_own_folder_only() {
        let entries = vec![
            entry("Other", r"D:\Games\Other", r#""D:\Games\Other\unins000.exe""#),
            entry("No location", "", r#""D:\Games\Hades\unins000.exe" /x"#),
            entry("Root installer", "", r#""D:\Games\setup-uninstall.exe""#),
            entry("Exact", r"D:\Games\Celeste\", r#""D:\Games\Celeste\unins000.exe""#),
            entry("Empty command", r"D:\Games\Empty", ""),
        ];
        let name = |p: &str| registry_entry_for(p, &entries).map(|e| e.display_name);
        assert_eq!(name(r"d:/games/celeste"), Some("Exact".into()));
        assert_eq!(name(r"D:\Games\Hades"), Some("No location".into()));
        // A broad folder never picks up a program inside or beside it.
        assert_eq!(name(r"D:\Games\Hades\bin"), None);
        assert_eq!(name(r"D:\Games\Empty"), None);
        assert_eq!(name(r"D:\"), None);
        assert_eq!(name(""), None);
    }
}
