//! Free games to claim: Epic's weekly giveaways (now and next) and paid games
//! that are 100% off elsewhere, for the Free games page.
//!
//! - Epic: the store's public `freeGamesPromotions` feed. A game is free when
//!   one of its promotional offers has `discountPercentage: 0` (Epic gives the
//!   share of the price left to pay); current offers must have started and not
//!   ended, upcoming ones haven't started yet.
//! - Everything else: CheapShark's deals API with `upperPrice=0`, which tracks
//!   Steam, GOG, Humble, Fanatical and others. Only real price drops count
//!   (a normal price above zero, 100% savings); Epic deals are left out because
//!   the Epic sections already list them. Web links go through CheapShark's
//!   redirect; Steam deals open in the Steam client instead when it's
//!   installed (the user's choice), which skips the redirect.

use crate::services::trending;
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(30 * 60);
const CHEAPSHARK_EPIC_STORE: &str = "25";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FreeGame {
    pub id: String,
    pub title: String,
    /// "Epic Games", "Steam", "GOG", ...
    pub store: String,
    pub image: Option<String>,
    /// The image is landscape (no portrait art was available).
    pub wide: bool,
    pub url: String,
    /// What it normally costs, e.g. "$14.99"; None for games that are
    /// always free (an Epic promo on a free-to-play game).
    pub normal_price: Option<String>,
    /// RFC 3339 times, when known.
    pub starts: Option<String>,
    pub ends: Option<String>,
    pub steam_app_id: Option<String>,
    /// The Epic store product slug, to open the page in the Epic Games
    /// Launcher (games only; bundles open in the browser).
    pub epic_slug: Option<String>,
    /// Steam user reviews of the game, when known.
    pub rating: Option<Rating>,
    /// Metacritic score (0–100), when CheapShark knows one.
    pub metacritic: Option<u32>,
}

/// A Steam user-review summary.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rating {
    /// e.g. "Very Positive".
    pub label: String,
    pub percent: Option<u32>,
    pub count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct FreeGames {
    pub epic_now: Vec<FreeGame>,
    pub epic_next: Vec<FreeGame>,
    pub deals: Vec<FreeGame>,
    /// One message per source that couldn't be read; the others still show.
    pub errors: Vec<String>,
}

static CACHE: Mutex<Option<(Instant, FreeGames)>> = Mutex::new(None);

/// Everything for the Free games page. Cached for 30 minutes unless `refresh`.
pub async fn free_games(client: &reqwest::Client, refresh: bool) -> FreeGames {
    if !refresh {
        if let Ok(cache) = CACHE.lock() {
            if let Some((at, games)) = cache.as_ref() {
                if at.elapsed() < TTL {
                    return games.clone();
                }
            }
        }
    }

    let cc = trending::country_code();
    let (epic, deals) = join(epic_giveaways(client, &cc), cheapshark_deals(client)).await;

    let mut out = FreeGames::default();
    match epic {
        Ok((now, next)) => {
            out.epic_now = now;
            out.epic_next = next;
        }
        Err(e) => out.errors.push(format!("Epic Games: {}", e)),
    }
    match deals {
        Ok(deals) => out.deals = deals,
        Err(e) => out.errors.push(format!("Other stores: {}", e)),
    }
    // Only keep a complete answer; a failed source is retried next time.
    if out.errors.is_empty() {
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Some((Instant::now(), out.clone()));
        }
    }
    out
}

/// Run two futures at once and wait for both (no `futures` crate needed).
async fn join<A, B>(a: A, b: B) -> (A::Output, B::Output)
where
    A: std::future::Future,
    B: std::future::Future,
{
    let a = std::pin::pin!(a);
    let b = std::pin::pin!(b);
    let mut a = Some(a);
    let mut b = Some(b);
    let mut ra = None;
    let mut rb = None;
    std::future::poll_fn(|cx| {
        use std::task::Poll;
        if let Some(f) = a.as_mut() {
            if let Poll::Ready(v) = f.as_mut().poll(cx) {
                ra = Some(v);
                a = None;
            }
        }
        if let Some(f) = b.as_mut() {
            if let Poll::Ready(v) = f.as_mut().poll(cx) {
                rb = Some(v);
                b = None;
            }
        }
        if a.is_none() && b.is_none() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    (ra.unwrap(), rb.unwrap())
}

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let response = client.get(url).send().await.map_err(|e| format!("couldn't connect ({})", e))?;
    if !response.status().is_success() {
        return Err(format!("the server returned {}", response.status()));
    }
    response.json().await.map_err(|e| format!("unexpected answer ({})", e))
}

// ── Epic ────────────────────────────────────────────────────────────────────

async fn epic_giveaways(client: &reqwest::Client, cc: &str) -> Result<(Vec<FreeGame>, Vec<FreeGame>), String> {
    let url = format!(
        "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country={0}&allowCountries={0}",
        cc
    );
    let json = get_json(client, &url).await?;
    let (mut now, mut next) = parse_epic(&json, Utc::now());
    let mut all: Vec<&mut FreeGame> = now.iter_mut().chain(next.iter_mut()).collect();
    add_epic_ratings(client, &mut all).await;
    Ok((now, next))
}

/// (free now, free next) from the promotions feed.
fn parse_epic(json: &Value, now: DateTime<Utc>) -> (Vec<FreeGame>, Vec<FreeGame>) {
    let mut current = Vec::new();
    let mut upcoming = Vec::new();
    let elements = json
        .pointer("/data/Catalog/searchStore/elements")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for el in &elements {
        let Some(title) = el.get("title").and_then(|v| v.as_str()).filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        if let Some((start, end)) = free_offer(el.pointer("/promotions/promotionalOffers")) {
            let live = parse_time(&start).map_or(true, |s| s <= now) && parse_time(&end).map_or(true, |e| e > now);
            if live {
                current.push(epic_game(el, title, Some(start), Some(end)));
                continue;
            }
        }
        if let Some((start, end)) = free_offer(el.pointer("/promotions/upcomingPromotionalOffers")) {
            if parse_time(&start).map_or(true, |s| s > now) {
                upcoming.push(epic_game(el, title, Some(start), Some(end)));
            }
        }
    }
    let by_start = |a: &FreeGame, b: &FreeGame| a.starts.cmp(&b.starts);
    upcoming.sort_by(by_start);
    (current, upcoming)
}

/// The first offer that makes the game free: (start, end).
fn free_offer(groups: Option<&Value>) -> Option<(String, String)> {
    groups?.as_array()?.iter().find_map(|group| {
        group.get("promotionalOffers")?.as_array()?.iter().find_map(|offer| {
            let pct = offer.pointer("/discountSetting/discountPercentage")?.as_f64()?;
            if pct != 0.0 {
                return None;
            }
            let field = |k: &str| offer.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            Some((field("startDate"), field("endDate")))
        })
    })
}

fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(&Utc))
}

fn epic_game(el: &Value, title: &str, starts: Option<String>, ends: Option<String>) -> FreeGame {
    let slug = epic_slug(el);
    let bundle = el.get("offerType").and_then(|v| v.as_str()) == Some("BUNDLE");
    let url = match &slug {
        Some(s) if bundle => format!("https://store.epicgames.com/en-US/bundles/{}", s),
        Some(s) => format!("https://store.epicgames.com/en-US/p/{}", s),
        None => format!(
            "https://store.epicgames.com/en-US/browse?q={}",
            crate::services::http::encode_query(title)
        ),
    };
    let (image, wide) = epic_image(el);
    let original = el.pointer("/price/totalPrice/originalPrice").and_then(|v| v.as_u64()).unwrap_or(0);
    let normal_price = (original > 0)
        .then(|| el.pointer("/price/totalPrice/fmtPrice/originalPrice").and_then(|v| v.as_str()))
        .flatten()
        .map(str::to_string);
    let id = el.get("id").and_then(|v| v.as_str()).unwrap_or(title);
    FreeGame {
        id: format!("epic:{}", id),
        title: title.trim().to_string(),
        store: "Epic Games".into(),
        image,
        wide,
        url,
        normal_price,
        starts,
        ends,
        steam_app_id: None,
        epic_slug: slug.filter(|s| !bundle && is_slug(s)),
        rating: None,
        metacritic: None,
    }
}

/// An Epic product slug ("bread-and-fred-1db362"): safe to put in a launcher link.
pub fn is_slug(s: &str) -> bool {
    !s.is_empty() && s.len() <= 120 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Steam user reviews for the Epic games, found by an exact title match on
/// the Steam store (the same game sold there). No match, no rating.
async fn add_epic_ratings(client: &reqwest::Client, games: &mut [&mut FreeGame]) {
    let mut handles = Vec::new();
    for (i, g) in games.iter().enumerate() {
        let client = client.clone();
        let title = g.title.clone();
        handles.push(tauri::async_runtime::spawn(async move { (i, steam_app_for(&client, &title).await) }));
    }
    let mut found: Vec<(usize, u64)> = Vec::new();
    for h in handles {
        if let Ok((i, Some(app))) = h.await {
            found.push((i, app));
        }
    }
    if found.is_empty() {
        return;
    }
    let ids: Vec<u64> = found.iter().map(|(_, id)| *id).collect();
    let Ok(reviews) = trending::reviews(client, &ids).await else { return };
    for (i, app) in found {
        if let Some((_, rating)) = reviews.iter().find(|(id, _)| *id == app) {
            games[i].rating = Some(rating.clone());
        }
    }
}

/// The Steam app whose name is exactly this title (ignoring case and
/// punctuation), or else the base game of a "… Deluxe Edition".
async fn steam_app_for(client: &reqwest::Client, title: &str) -> Option<u64> {
    let full = normalize(title);
    let mut wanted = vec![full.clone()];
    if let Some(base) = base_title(&full) {
        wanted.push(base);
    }
    for want in wanted {
        let url = format!(
            "https://store.steampowered.com/api/storesearch/?term={}&cc=us&l=en",
            crate::services::http::encode_query(&want)
        );
        let Ok(json) = get_json(client, &url).await else { return None };
        let hit = json.get("items").and_then(|v| v.as_array()).and_then(|items| {
            items.iter().find_map(|item| {
                let name = item.get("name")?.as_str()?;
                (normalize(name) == want).then(|| item.get("id")?.as_u64()).flatten()
            })
        });
        if hit.is_some() {
            return hit;
        }
    }
    None
}

/// "skull and bones deluxe edition" → "skull and bones": the game without an
/// edition name, whose reviews cover the edition too.
fn base_title(normalized: &str) -> Option<String> {
    const EDITIONS: [&str; 12] = [
        "digital deluxe edition", "deluxe edition", "standard edition", "gold edition",
        "ultimate edition", "complete edition", "definitive edition", "game of the year edition",
        "goty edition", "premium edition", "enhanced edition", "special edition",
    ];
    EDITIONS.iter().find_map(|e| {
        let base = normalized.strip_suffix(e)?.trim_end();
        (!base.is_empty()).then(|| base.to_string())
    })
}

/// Lowercase letters and digits, words separated by one space ("Skull and
/// Bones™: Deluxe" → "skull and bones deluxe").
fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The store page slug: `productSlug` (minus a trailing "/home"), else the
/// product-home page mapping.
fn epic_slug(el: &Value) -> Option<String> {
    let product = el
        .get("productSlug")
        .and_then(|v| v.as_str())
        .map(|s| s.trim_end_matches("/home").trim_matches('/'))
        .filter(|s| !s.is_empty() && *s != "[]");
    if let Some(s) = product {
        return Some(s.to_string());
    }
    for list in ["/offerMappings", "/catalogNs/mappings"] {
        let found = el.pointer(list).and_then(|v| v.as_array()).and_then(|maps| {
            maps.iter()
                .find(|m| m.get("pageType").and_then(|v| v.as_str()) == Some("productHome"))
                .and_then(|m| m.get("pageSlug").and_then(|v| v.as_str()))
                .filter(|s| !s.is_empty())
        });
        if let Some(s) = found {
            return Some(s.to_string());
        }
    }
    None
}

/// Portrait art first; a wide image only when there's nothing else.
fn epic_image(el: &Value) -> (Option<String>, bool) {
    let images = el.get("keyImages").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let find = |kind: &str| {
        images
            .iter()
            .find(|i| i.get("type").and_then(|v| v.as_str()) == Some(kind))
            .and_then(|i| i.get("url").and_then(|v| v.as_str()))
            .filter(|u| u.starts_with("https://"))
            .map(str::to_string)
    };
    for kind in ["OfferImageTall", "DieselStoreFrontTall", "Thumbnail"] {
        if let Some(url) = find(kind) {
            return (Some(card_size(url, false)), false);
        }
    }
    for kind in ["OfferImageWide", "DieselStoreFrontWide"] {
        if let Some(url) = find(kind) {
            return (Some(card_size(url, true)), true);
        }
    }
    (None, false)
}

/// Epic's key images are full-size (often over 1 MB); its CDN resizes on
/// request, which makes a card's image ~25x smaller.
fn card_size(url: String, wide: bool) -> String {
    if !url.starts_with("https://cdn1.epicgames.com/") || url.contains('?') {
        return url;
    }
    let (w, h) = if wide { (640, 360) } else { (360, 480) };
    format!("{}?h={}&quality=medium&resize=1&w={}", url, h, w)
}

// ── CheapShark ──────────────────────────────────────────────────────────────

async fn cheapshark_deals(client: &reqwest::Client) -> Result<Vec<FreeGame>, String> {
    let deals = get_json(client, "https://www.cheapshark.com/api/1.0/deals?upperPrice=0&pageSize=60").await?;
    // Store names are a nicety: fall back to "Store <id>" if this fails.
    let stores = get_json(client, "https://www.cheapshark.com/api/1.0/stores").await.unwrap_or(Value::Null);
    let names: HashMap<String, String> = stores
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|s| {
                    Some((
                        s.get("storeID")?.as_str()?.to_string(),
                        s.get("storeName")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut games = parse_cheapshark(&deals, &names);

    // Steam games get their portrait art; the deal's thumbnail is a small banner.
    let steam_ids: Vec<u64> = games
        .iter()
        .filter_map(|g| g.steam_app_id.as_deref()?.parse().ok())
        .collect();
    if !steam_ids.is_empty() {
        if let Ok(covers) = trending::portrait_covers(client, &steam_ids).await {
            for g in &mut games {
                let id = g.steam_app_id.as_deref().and_then(|s| s.parse::<u64>().ok());
                if let Some((_, _, url)) = covers.iter().find(|(c, _, _)| Some(*c) == id) {
                    g.image = Some(url.clone());
                    g.wide = false;
                }
            }
        }
        // Steam games CheapShark has no rating for: ask Steam.
        let unrated: Vec<u64> = games
            .iter()
            .filter(|g| g.rating.is_none())
            .filter_map(|g| g.steam_app_id.as_deref()?.parse().ok())
            .collect();
        if !unrated.is_empty() {
            if let Ok(reviews) = trending::reviews(client, &unrated).await {
                for g in games.iter_mut().filter(|g| g.rating.is_none()) {
                    let id = g.steam_app_id.as_deref().and_then(|s| s.parse::<u64>().ok());
                    g.rating = reviews.iter().find(|(r, _)| Some(*r) == id).map(|(_, rating)| rating.clone());
                }
            }
        }
    }
    Ok(games)
}

fn parse_cheapshark(deals: &Value, store_names: &HashMap<String, String>) -> Vec<FreeGame> {
    let text = |d: &Value, k: &str| d.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let num = |d: &Value, k: &str| text(d, k).parse::<f64>().unwrap_or(0.0);
    let mut seen = std::collections::HashSet::new();
    deals
        .as_array()
        .map(|list| list.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|d| {
            num(d, "salePrice") == 0.0
                && num(d, "normalPrice") > 0.0
                && num(d, "savings") >= 99.9
                && text(d, "storeID") != CHEAPSHARK_EPIC_STORE
        })
        .filter_map(|d| {
            let title = text(d, "title");
            let deal = text(d, "dealID");
            if title.is_empty() || deal.is_empty() {
                return None;
            }
            let store_id = text(d, "storeID");
            // One entry per game and store.
            if !seen.insert((text(d, "gameID"), store_id.clone())) {
                return None;
            }
            let thumb = text(d, "thumb");
            Some(FreeGame {
                id: format!("cs:{}", deal),
                title,
                store: store_names.get(&store_id).cloned().unwrap_or_else(|| format!("Store {}", store_id)),
                image: thumb.starts_with("https://").then_some(thumb),
                wide: true,
                // dealID is already URL-encoded.
                url: format!("https://www.cheapshark.com/redirect?dealID={}", deal),
                normal_price: Some(format!("${}", text(d, "normalPrice"))),
                starts: None,
                ends: None,
                steam_app_id: Some(text(d, "steamAppID")).filter(|s| !s.is_empty() && s != "null"),
                epic_slug: None,
                rating: Some(text(d, "steamRatingText")).filter(|s| !s.is_empty()).map(|label| Rating {
                    label,
                    percent: Some(num(d, "steamRatingPercent") as u32).filter(|&p| p > 0),
                    count: Some(num(d, "steamRatingCount") as u64).filter(|&n| n > 0),
                }),
                metacritic: Some(num(d, "metacriticScore") as u32).filter(|&m| m > 0 && m <= 100),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn offer(pct: u32, start: &str, end: &str) -> Value {
        json!([{ "promotionalOffers": [{
            "startDate": start, "endDate": end,
            "discountSetting": { "discountType": "PERCENTAGE", "discountPercentage": pct }
        }]}])
    }

    #[test]
    fn epic_now_and_next() {
        let feed = json!({ "data": { "Catalog": { "searchStore": { "elements": [
            {
                "title": "Bread and Fred", "id": "a", "productSlug": null, "offerType": "BASE_GAME",
                "offerMappings": [{ "pageSlug": "bread-and-fred-1db362", "pageType": "productHome" }],
                "keyImages": [
                    { "type": "OfferImageWide", "url": "https://cdn/wide.jpg" },
                    { "type": "OfferImageTall", "url": "https://cdn/tall.jpg" }
                ],
                "price": { "totalPrice": { "discountPrice": 0, "originalPrice": 1499, "fmtPrice": { "originalPrice": "$14.99" } } },
                "promotions": {
                    "promotionalOffers": offer(0, "2026-11-26T16:00:00.000Z", "2026-12-03T16:00:00.000Z"),
                    "upcomingPromotionalOffers": offer(40, "2026-12-10T16:00:00.000Z", "2026-12-17T16:00:00.000Z")
                }
            },
            {
                "title": "Eternal Threads", "id": "b", "productSlug": null,
                "keyImages": [],
                "promotions": { "promotionalOffers": offer(20, "2026-11-26T16:00:00.000Z", "2026-12-01T15:00:00.000Z"), "upcomingPromotionalOffers": [] }
            },
            {
                "title": "Strange Antiquities", "id": "c", "productSlug": "strange-antiquities/home", "offerType": "BASE_GAME",
                "keyImages": [{ "type": "OfferImageWide", "url": "https://cdn/sa-wide.jpg" }],
                "price": { "totalPrice": { "originalPrice": 1799, "fmtPrice": { "originalPrice": "$17.99" } } },
                "promotions": { "promotionalOffers": [], "upcomingPromotionalOffers": offer(0, "2026-12-03T16:00:00.000Z", "2026-12-10T16:00:00.000Z") }
            },
            {
                "title": "LISA Bundle", "id": "d", "productSlug": "lisa-the-definitive-edition", "offerType": "BUNDLE",
                "promotions": { "promotionalOffers": offer(0, "2026-11-26T16:00:00.000Z", "2026-12-03T16:00:00.000Z") }
            },
            { "title": "No promo", "id": "e", "promotions": null }
        ]}}}});
        let now = parse_time("2026-11-29T12:00:00Z").unwrap();
        let (current, next) = parse_epic(&feed, now);

        assert_eq!(current.len(), 2);
        let bread = &current[0];
        assert_eq!(bread.title, "Bread and Fred");
        assert_eq!(bread.url, "https://store.epicgames.com/en-US/p/bread-and-fred-1db362");
        assert_eq!(bread.image.as_deref(), Some("https://cdn/tall.jpg"));
        assert!(!bread.wide);
        assert_eq!(bread.normal_price.as_deref(), Some("$14.99"));
        assert_eq!(bread.ends.as_deref(), Some("2026-12-03T16:00:00.000Z"));
        assert_eq!(current[1].url, "https://store.epicgames.com/en-US/bundles/lisa-the-definitive-edition");
        assert_eq!(current[1].normal_price, None);

        assert_eq!(next.len(), 1);
        assert_eq!(next[0].title, "Strange Antiquities");
        assert_eq!(next[0].url, "https://store.epicgames.com/en-US/p/strange-antiquities");
        assert!(next[0].wide);

        // Launcher links for games, not bundles.
        assert_eq!(bread.epic_slug.as_deref(), Some("bread-and-fred-1db362"));
        assert_eq!(current[1].epic_slug, None);
        assert_eq!(next[0].epic_slug.as_deref(), Some("strange-antiquities"));

        assert_eq!(
            card_size("https://cdn1.epicgames.com/spt-assets/a/b.jpg".into(), false),
            "https://cdn1.epicgames.com/spt-assets/a/b.jpg?h=480&quality=medium&resize=1&w=360"
        );
        assert_eq!(card_size("https://other.host/b.jpg".into(), false), "https://other.host/b.jpg");

        // After the giveaway ends it's no longer "now".
        let later = parse_time("2026-12-04T00:00:00Z").unwrap();
        assert!(parse_epic(&feed, later).0.is_empty());
    }

    /// Real network: `cargo test --lib free_games::tests::live_free_games -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_free_games() {
        let client = crate::services::http::http_client().unwrap();
        let out = tauri::async_runtime::block_on(free_games(&client, true));
        for (label, list) in [("now", &out.epic_now), ("next", &out.epic_next), ("deal", &out.deals)] {
            for g in list {
                println!("{} | {} | {} | {:?} | {:?}–{:?} | {:?} | {} | slug {:?} | {:?} | mc {:?}", label, g.title, g.store, g.normal_price, g.starts, g.ends, g.image, g.url, g.epic_slug, g.rating, g.metacritic);
            }
        }
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert!(!out.epic_now.is_empty() || !out.epic_next.is_empty());
    }

    #[test]
    fn cheapshark_keeps_real_100_percent_drops() {
        let deals = json!([
            { "title": "Bread and Fred", "dealID": "x1", "storeID": "25", "gameID": "1", "salePrice": "0.00", "normalPrice": "14.99", "savings": "100.000000", "steamAppID": "1607680", "thumb": "https://t/1.jpg" },
            { "title": "Old Classic", "dealID": "a%2Fb", "storeID": "7", "gameID": "2", "salePrice": "0.00", "normalPrice": "9.99", "savings": "100.000000", "steamAppID": null, "thumb": "https://t/2.jpg",
              "steamRatingText": "Very Positive", "steamRatingPercent": "92", "steamRatingCount": "1234", "metacriticScore": "85" },
            { "title": "Old Classic", "dealID": "dup", "storeID": "7", "gameID": "2", "salePrice": "0.00", "normalPrice": "9.99", "savings": "100.000000", "thumb": "" },
            { "title": "Always Free", "dealID": "f", "storeID": "1", "gameID": "3", "salePrice": "0.00", "normalPrice": "0.00", "savings": "0.000000" },
            { "title": "Half Off", "dealID": "h", "storeID": "1", "gameID": "4", "salePrice": "4.99", "normalPrice": "9.99", "savings": "50.000000" }
        ]);
        let names = HashMap::from([("7".to_string(), "GOG".to_string())]);
        let games = parse_cheapshark(&deals, &names);
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.title, "Old Classic");
        assert_eq!(g.store, "GOG");
        assert_eq!(g.url, "https://www.cheapshark.com/redirect?dealID=a%2Fb");
        assert_eq!(g.normal_price.as_deref(), Some("$9.99"));
        assert_eq!(g.steam_app_id, None);
        assert!(g.wide);
        assert_eq!(
            g.rating,
            Some(Rating { label: "Very Positive".into(), percent: Some(92), count: Some(1234) })
        );
        assert_eq!(g.metacritic, Some(85));
    }

    #[test]
    fn slugs_and_names() {
        assert!(is_slug("bread-and-fred-1db362"));
        assert!(!is_slug(""));
        assert!(!is_slug("a/b"));
        assert!(!is_slug("x?y=1"));
        assert!(!is_slug("a b"));
        assert_eq!(normalize("Skull and Bones™: Deluxe Edition"), "skull and bones deluxe edition");
        assert_eq!(normalize("  LISA: The  Definitive "), "lisa the definitive");
        assert_eq!(base_title("skull and bones deluxe edition").as_deref(), Some("skull and bones"));
        assert_eq!(base_title("deluxe edition"), None);
        assert_eq!(base_title("hades"), None);
    }
}
