//! "Is there a newer version?" for the GitHub build. Only tells the user and
//! links the release page; nothing is downloaded or installed here. The
//! Microsoft Store build is updated by the Store, so it never checks.

use serde::Serialize;

const LATEST_RELEASE: &str = "https://api.github.com/repos/giksaw/ConsoleAlpha/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheck {
    /// The running version, e.g. "0.6.0".
    pub current: String,
    /// The latest GitHub release's version, if it could be read.
    pub latest: Option<String>,
    /// True when `latest` is newer than `current`.
    pub available: bool,
    /// The release page to send the user to.
    pub url: Option<String>,
    /// True in the Microsoft Store (MSIX) build: no check is made.
    pub store_build: bool,
}

/// Whether this process runs with an app package identity (the MSIX / Store
/// build). The same exe is repackaged for the Store, so it's decided here at
/// run time.
#[cfg(target_os = "windows")]
pub fn is_packaged() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFullName(length: *mut u32, name: *mut u16) -> i32;
    }
    const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
    let mut len: u32 = 0;
    // With a zero-length buffer a packaged process gets ERROR_INSUFFICIENT_BUFFER.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
    rc != APPMODEL_ERROR_NO_PACKAGE
}

#[cfg(not(target_os = "windows"))]
pub fn is_packaged() -> bool {
    false
}

/// "v0.6.0" / "0.6.0" / "0.6" → [0, 6, 0]; None if it isn't a version.
pub fn parse_version(tag: &str) -> Option<[u64; 3]> {
    let core = tag.trim().trim_start_matches(['v', 'V']);
    // Drop any pre-release / build suffix ("0.7.0-beta.1").
    let core = core.split(['-', '+']).next()?;
    let mut out = [0u64; 3];
    let mut parts = core.split('.');
    for (i, slot) in out.iter_mut().enumerate() {
        match parts.next() {
            Some(p) => *slot = p.parse().ok()?,
            None if i > 0 => break,
            None => return None,
        }
    }
    if parts.next().is_some() {
        return None;
    }
    Some(out)
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub async fn check(client: &reqwest::Client) -> Result<UpdateCheck, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    if is_packaged() {
        return Ok(UpdateCheck { current, latest: None, available: false, url: None, store_build: true });
    }
    let response = client
        .get(LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {}", e))?;
    if !response.status().is_success() {
        return Err(format!("GitHub returned status {}", response.status()));
    }
    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Invalid GitHub response: {}", e))?;
    let tag = json.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    let latest = parse_version(tag).map(|[a, b, c]| format!("{}.{}.{}", a, b, c));
    let available = latest.as_deref().is_some_and(|l| is_newer(l, &current));
    let url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/"))
        .map(str::to_string);
    Ok(UpdateCheck { current, latest, available, url, store_build: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tags() {
        assert_eq!(parse_version("v0.6.0"), Some([0, 6, 0]));
        assert_eq!(parse_version("0.10.2"), Some([0, 10, 2]));
        assert_eq!(parse_version("v1.2"), Some([1, 2, 0]));
        assert_eq!(parse_version("v0.7.0-beta.1"), Some([0, 7, 0]));
        assert_eq!(parse_version("latest"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn compares_numerically() {
        assert!(is_newer("v0.10.0", "0.9.0"));
        assert!(is_newer("v0.6.1", "0.6.0"));
        assert!(!is_newer("v0.6.0", "0.6.0"));
        assert!(!is_newer("v0.5.9", "0.6.0"));
        assert!(!is_newer("garbage", "0.6.0"));
    }

    #[test]
    fn unpackaged_in_tests() {
        assert!(!is_packaged());
    }

    /// Hits the real GitHub API: `cargo test --lib live_update_check -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_update_check() {
        let client = crate::services::http::http_client().unwrap();
        let r = tauri::async_runtime::block_on(check(&client)).unwrap();
        println!("{:?}", r);
        assert!(r.latest.is_some());
    }
}
