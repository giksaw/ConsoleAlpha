//! Play time the stores keep on this PC.
//!
//! - Steam: each account's `userdata/<id>/config/localconfig.vdf` has, under
//!   `Software/Valve/Steam/apps/<appid>`, a `playtime` in minutes (the total
//!   Steam shows). Read fresh on each call: it changes after every session.
//! - Epic (new launcher only): `playtime-cache.json` in the account's cache,
//!   `totalTime` in seconds per app (see `scanners::epic_v2`).
//!
//! Other stores keep no play time on disk that can be read without signing in.

use crate::scanners::steam::get_steam_path;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Game id ("steam_<appid>") → seconds played.
pub fn playtimes() -> HashMap<String, u64> {
    let mut out = HashMap::new();
    if let Some(path) = steam_localconfig() {
        if let Ok(text) = fs::read_to_string(path) {
            for (app, minutes) in parse_steam_playtime(&text) {
                out.insert(format!("steam_{}", app), minutes * 60);
            }
        }
    }
    for (app, secs) in crate::scanners::epic_v2::playtimes() {
        out.insert(format!("epic_{}", app), secs);
    }
    out
}

/// The signed-in Steam account's localconfig.vdf (else the most recently used).
fn steam_localconfig() -> Option<PathBuf> {
    let steam = get_steam_path()?;
    let accounts: Vec<PathBuf> = fs::read_dir(steam.join("userdata"))
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()))
        .map(|e| e.path())
        .collect();
    let dir = crate::services::steam_library::active_account_dir(&accounts)?;
    let file = dir.join("config").join("localconfig.vdf");
    file.is_file().then_some(file)
}

/// (app id, minutes) for every app with a non-zero `playtime` under
/// `Software/Valve/Steam/apps/<appid>`.
pub fn parse_steam_playtime(text: &str) -> Vec<(u32, u64)> {
    let mut out = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let mut pending: Option<String> = None; // a key waiting for its value or block
    for token in tokens(text) {
        match token {
            Token::Open => {
                path.push(pending.take().unwrap_or_default().to_ascii_lowercase());
            }
            Token::Close => {
                pending = None;
                path.pop();
            }
            Token::Str(s) => match pending.take() {
                None => pending = Some(s),
                Some(key) => {
                    if key.eq_ignore_ascii_case("playtime") {
                        if let Some(app) = steam_app_in(&path) {
                            if let Ok(minutes) = s.parse::<u64>() {
                                if minutes > 0 {
                                    out.push((app, minutes));
                                }
                            }
                        }
                    }
                }
            },
        }
    }
    out
}

/// The app id when `path` ends in software/valve/steam/apps/<appid>.
fn steam_app_in(path: &[String]) -> Option<u32> {
    let n = path.len();
    if n < 5 || path[n - 5..n - 1] != ["software", "valve", "steam", "apps"] {
        return None;
    }
    path[n - 1].parse().ok()
}

enum Token {
    Open,
    Close,
    Str(String),
}

/// Text-VDF tokens: quoted strings (with \" escapes), braces; `//` comments skipped.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            if let Some(next) = chars.next() {
                                s.push(next);
                            }
                        }
                        '"' => break,
                        _ => s.push(c),
                    }
                }
                out.push(Token::Str(s));
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_playtime() {
        let vdf = r#""UserLocalConfigStore"
{
	"Software"
	{
		"valve"
		{
			"Steam"
			{
				"apps"
				{
					"760"
					{
						"cloud" { "quota_bytes" "20000000000" }
					}
					"70"
					{
						"LastPlayed"		"1735119182"
						"playtime"		"556"
						"PlaytimeDisconnected"		"386"
					}
					"480"
					{
						"playtime"		"0"
					}
					"620"
					{
						"cloud" { "playtime" "99" }
						"Playtime"		"12"
					}
				}
			}
		}
	}
	"apps"
	{
		"999" { "playtime" "5" }
	}
	"note"	"a \"quoted\" { brace"
}"#;
        let got = parse_steam_playtime(vdf);
        assert_eq!(got, vec![(70, 556), (620, 12)]);
    }

    /// This PC's real file: `cargo test --lib live_playtime -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_playtime() {
        let all = playtimes();
        let mut list: Vec<_> = all.iter().collect();
        list.sort_by(|a, b| b.1.cmp(a.1));
        for (id, secs) in list.iter().take(10) {
            println!("{} {:.1} h", id, **secs as f64 / 3600.0);
        }
        assert!(!all.is_empty());
    }
}
