# Game Launcher — Development Log

## Project Info
- **Stack:** Rust + Tauri (backend), HTML/CSS/JS (frontend)
- **Build location:** `C:\Users\91623\code\GAMELAUCNHER\src-tauri` (NOT Desktop — file-lock issues)
- **Working dir (Desktop copy):** `C:\Users\91623\Desktop\code\GAMELAUCNHER` (causes build failures due to file locks)

---

## Environment Setup

### MSVC Linker (resolved)
- Installed Visual Studio Build Tools with C++ workload
- Provides `link.exe` needed by Rust on Windows

### Build-File Lock Issue
- **Symptom:** `The process cannot access the file because it is being used by another process (os error 32)`
- **Cause:** Desktop folder locks files (likely OneDrive.Sync.Service or Windows Defender)
- **Fix:** Build from `C:\Users\91623\code\GAMELAUCNHER` instead of Desktop

---

## Phase 1 — MVP (Completed)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/lib.rs` | Added `.manage(Mutex::new(AppState { cache_dir }))` — fixed "state not managed" Tauri error |
| `src-tauri/src/scanners/epic.rs` | Changed `parse_manifest` to accept `&Path` instead of `&PathBuf`, added `Path` import |
| `src-tauri/src/scanners/gog.rs` | Fixed `game_path.to_string_lossy().to_string()` → `game_path.clone()` |
| `src-tauri/icons/icon.ico` | Created valid icon file (was missing, caused build failure) |

### Frontend Changes
| File | Change |
|---|---|
| `src/main.js` | Initial scan, render grid/list, launch, search, cache |
| `src/styles/main.css` | Dark theme, sidebar, grid/list views, loading states |
| `index.html` | Basic layout with sidebar + games container |

### Tauri Commands Available
- `scan_all_games` — Scan all platforms
- `get_cached_games` — Load cached results
- `launch_game` — Launch a game
- `rescan_platform` — Rescan single platform

---

## Phase 2 — Polish (Completed)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/services/cache.rs` | Added `load_favorites()` and `save_favorites()` for persistent favorites |
| `src-tauri/src/commands/mod.rs` | Added `toggle_favorite`, `get_favorites`, `get_game_details` commands |
| `src-tauri/src/lib.rs` | Registered 3 new commands in invoke handler |
| `src-tauri/src/scanners/steam.rs` | Deduplication via HashSet, Steam CDN cover image URLs |

### Frontend Changes
| File | Change |
|---|---|
| `src/main.js` | Category filtering (All/Recent/Favorites/A-Z), platform filtering, favorites (star button), game details panel (slide-in), better cover art fallbacks with per-platform colors |
| `src/styles/main.css` | `.fav-btn` styles (hover-only visibility), `.details-panel` with slide-in animation, `.nav-section-title` |
| `index.html` | Library section (category tabs) + Platforms section, `<div id="details-panel">` |

### New Tauri Commands
- `toggle_favorite(game_id)` — Toggle favorite status
- `get_favorites()` — Get all favorite game IDs
- `get_game_details(game_id)` — Get full game details

### Phase 2 Features
| Feature | Status |
|---|---|
| Cover art loading (Steam CDN) | ✅ Fixed |
| Categories (All, Recent, Favorites, A-Z) | ✅ Working |
| Dark theme | ✅ Working |
| Game details panel | ✅ Working |
| Playtime tracking | ⏭️ Skipped per user request (UI fully removed in Phase 5) |

---

## Build & Run

### Debug Build (requires frontend dev server)
```powershell
# Terminal 1 — Frontend
cd C:\Users\91623\code\GAMELAUCNHER
npm install
npm run dev

# Terminal 2 — Backend
cd C:\Users\91623\code\GAMELAUCNHER\src-tauri
cargo build
.\target\debug\game-launcher.exe
```

### Release Build (standalone exe)
```powershell
cd C:\Users\91623\code\GAMELAUCNHER
npm run build
cd src-tauri
cargo build --release
# Exe at: target\release\game-launcher.exe
```

### Clean Build
```powershell
cd C:\Users\91623\code\GAMELAUCNHER\src-tauri
cargo clean
cargo build
```

---

## Phase 3 — Cabinet Design Redesign (Paused → Resumed)

### Overview
Complete frontend redesign following the "Cabinet: Game Launcher" design specification. Phase 3 was paused to prioritize implementing the new design correctly. All features from the design have been implemented.

### Folder Structure Changes
| File | Change |
|---|---|
| `src-tauri/assets/design/Cabinet_ Game Launcher.html` | Moved to `src/assets/design/` — design is a frontend asset, not Tauri-specific |

### New Folder Structure
```
game-launcher/
├── src/
│   ├── main.js                  # Complete rewrite — Cabinet design logic
│   ├── styles/
│   │   └── main.css             # Complete rewrite — Cabinet design styles
│   └── assets/
│       └── design/
│           └── Cabinet_ Game Launcher.html  # Design reference (moved from src-tauri)
├── src-tauri/
│   ├── src/                     # Rust backend (unchanged)
│   └── ...
├── index.html                   # Complete rewrite — Cabinet layout
└── CHANGELOG.md                 # This file
```

### Design Implementation Details

#### Visual Design
| Feature | Status |
|---|---|
| Typography (Schibsted Grotesk, 800 weight headings) | ✅ Implemented |
| Color palette (#151719 bg, #101214 rail, #e8e5de text) | ✅ Exact match |
| 34px title bar with window controls | ✅ Implemented |
| 200px sidebar with sections (Library/Stores/App) | ✅ Implemented |
| Top bar with title, count, search, sort, view toggle, add game | ✅ Implemented |
| 2:3 aspect ratio covers | ✅ Implemented |
| Gradient cover generation (5 patterns, 12 color palettes) | ✅ Implemented |
| Responsive layout (760px breakpoint) | ✅ Implemented |

#### Grid View
| Feature | Status |
|---|---|
| Auto-fill grid (minmax 150px, 1fr) | ✅ Implemented |
| Cover with gradient background + title overlay | ✅ Implemented |
| Play button on hover (top-right) | ✅ Implemented |
| Game name + source/hours below cover | ✅ Implemented |
| Favorite button on hover | ✅ Implemented |

#### List View
| Feature | Status |
|---|---|
| Table with thumbnail, title, store, last played, size | ✅ Implemented (real cover thumbs; *Played* column dropped in Phase 5; size is measured on disk) |
| Small gradient thumbnails (30x44) | ✅ Implemented |
| Play button per row | ✅ Implemented |
| Hover highlight | ✅ Implemented |

#### Details Panel
| Feature | Status |
|---|---|
| Slide-in panel from right (min 440px, 100%) | ✅ Implemented |
| Large cover with game info | ✅ Implemented |
| Play + Favorite buttons | ✅ Implemented |
| Status segmented control (Backlog/Playing/Finished) | ✅ Implemented |
| Details grid (Last played, Install size, Location) | ✅ Implemented (real on-disk size in Phase 5; *Played* row dropped) |
| Persistent game statuses (localStorage) | ✅ Implemented |

#### Settings Page
| Feature | Status |
|---|---|
| Detected stores section with status dots | ✅ Implemented |
| Store game counts from real scan data | ✅ Implemented |
| Other launchers section | ✅ Implemented |
| Behavior toggles (4 settings) | ✅ Implemented |
| Toggles persist to localStorage | ✅ Implemented |
| Rescan now button | ✅ Implemented |

#### Controller Mode
| Feature | Status |
|---|---|
| Full-screen overlay | ✅ Implemented |
| Horizontal carousel of covers | ✅ Implemented |
| Focused cover highlight (larger, glow) | ✅ Implemented |
| Game info at bottom | ✅ Implemented |
| Keyboard navigation (Arrow keys, Enter, Escape) | ✅ Implemented |
| Controller key hints (A=Play, B=Back, Y=Favorite) | ✅ Implemented |

#### Add Game Dialog
| Feature | Status |
|---|---|
| Modal dialog with backdrop | ✅ Implemented |
| Executable path + Browse button | ✅ Implemented |
| Name field | ✅ Implemented |
| Launch arguments field | ✅ Implemented |
| Custom games persist to localStorage | ✅ Implemented |
| Custom games appear in library | ✅ Implemented |

#### Other Features
| Feature | Status |
|---|---|
| Toast notifications | ✅ Implemented |
| Search with focus preservation | ✅ Implemented |
| Sort (Recently played, A-Z) | ✅ Implemented (*Most played* dropped in Phase 5) |
| Category filtering with counts | ✅ Implemented |
| Platform filtering | ✅ Implemented |
| Favorites (Tauri backend + browser fallback) | ✅ Implemented |
| Game launching (Tauri backend + browser fallback) | ✅ Implemented |
| Cached games loading | ✅ Implemented |
| Real cover images (Steam CDN) with gradient fallback | ✅ Implemented |
| Relative time display (Today, Yesterday, N days ago) | ✅ Implemented |
| Hide uninstalled games toggle | ✅ Implemented |

### Backend Integration
- All existing Tauri commands preserved: `scan_all_games`, `get_cached_games`, `launch_game`, `toggle_favorite`, `get_favorites`
- Browser mode: graceful fallback with localStorage for favorites, custom games, settings, and statuses
- No backend changes required

---

## Phase 3 (cont.) — Bug Fixes & Polish (Oct 14, 2026)

### Fixes (Oct 14, 2026)

| Issue | Fix |
|---|---|
| **Tauri detection failing** — `window.__TAURI__` not always set in Tauri v2 | Updated `isTauri` check to also test `__TAURI_INTERNALS__` and `__TAURI_METADATA__` |
| **Steam games not showing** — `hide_removed` default was `true`, filtering out uninstalled games | Changed default to `false` so all scanned games appear |
| **Only Epic game visible** — caused by `hide_removed` filtering + cache having stale data | Fixed by the above; added diagnostic logging (`[SCAN]` / `[RENDER]` console logs) |
| **Fake title bar** — user wanted native OS title bar only | Removed `.tb` from HTML and CSS; set `"decorations": true` in tauri.conf.json |
| **Scan error not visible** — errors were silent | Added toast + inline error message showing actual error text |
| **Self-referencing bug** in `getFilteredGames()` | Removed erroneous `let games = getFilteredGames` line |

### Changes
- Removed fake in-app title bar (native OS title bar used instead)
- Added diagnostic console logging for scan and render pipeline
- `hide_removed` setting now defaults to `false`
- `decorations: true` in tauri.conf.json (native title bar with min/max/close)

### Diagnostic Logs (for debugging)
Open DevTools (F12) → Console to see:
- `[SCAN] allGames set to N games` — backend scan results
- `[SCAN] Sources: ["Steam", ...]` — detected sources
- `[RENDER] allGames: N filtered: M` — filter pipeline output

---

## Phase 4 — Stores, Local Games & Custom Artwork (Oct 15–16, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/models/store_config.rs` | **New** — `StoreConfig` (`stores: HashMap<String, bool>`), persisted to `store_config.json` |
| `src-tauri/src/commands/mod.rs` | Added `get_store_config` / `set_store_config`, `open_url`, `open_game_folder` |
| `src-tauri/src/services/aggregator.rs` | Added `scan_enabled()` and `scan_platform()` so only enabled stores get scanned |
| `src-tauri/src/lib.rs` | Registered the new commands |
| `scripts/generate-icons.mjs` | **New** — builds the app icon set (cabinet + gamepad mark) and per-store PNGs via `sharp` |
| `src-tauri/icons/*` | Regenerated — multi-size `icon.ico`, `icon.icns`, plus `store-*.png` |

### Bug Fixes
| Issue | Fix |
|---|---|
| **Steam games never appeared** | Scanner looked in `<library>\common\<installdir>`; the real path is `<library>\steamapps\common\<installdir>`, so `is_installed` was always `false`. Now derived from the manifest's parent directory. |
| **Settings toggles toggled each other** | Behavior and store toggles both used `.tg`. Behavior toggles now carry `data-setting` and the click handler checks it. |

### Frontend Changes
- **Stores can be hidden, never deleted.** Disabling a store moves it to a *Hidden stores* section in Sources with an **Add back** button.
- **Local Games** collection: add games that aren't in any store library (executable, name, launch args) via a modal dialog; stored in `localStorage`.
- **Custom cover art** for *any* game (store or local): file → canvas-downscale to ≤600×900, or paste a URL. Stored in IndexedDB (`cabinet` → `covers`) and cached in an in-memory map so rendering stays synchronous.
- **Hide game** from the three-dot menu; hidden games are filtered everywhere except the new *Hidden* collection, so hiding is always reversible.
- **Never lose a title:** *All games* and *Uninstalled* always show the full set; `hide_removed` only trims scoped views.
- **Per-game three-dot menu:** Play, favorites, Set cover image, Hide/Unhide, Open install folder, View details, Remove (local games only).
- **Better cover sources:** Steam `library_600x900.jpg` (600×900, matches the 2:3 grid) with a `capsule_616x353 → header → gradient` fallback chain; Epic uses `VaultThumbnailUrl`.
- **UI polish:** real cover images in list view, three-dot moved into the title row (right-aligned, always visible), game name no longer overlaid on real cover art, details panel made responsive (actions wrap; ≤560px and ≤400px breakpoints).

---

## Phase 5 — Name-based Covers, Real Sizes & Wider Store Support (Oct 16, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/commands/mod.rs` | **New** `search_steam_covers`, `get_game_size`, `detect_stores` |
| `src-tauri/src/models/mod.rs` | **New** `CoverSuggestion`, `DetectedStore` |
| `src-tauri/Cargo.toml` | Added `reqwest` (already in the dep tree) with **`native-tls`**, not the default rustls stack |

- **`search_steam_covers(name)`** — looks a game up on the Steam store by name so Epic/GOG/local titles can borrow Steam's 600×900 art. Important detail: it then **HEAD-checks each candidate's `library_600x900.jpg` in parallel and only returns entries whose art actually exists**. The top search hit is usually a DLC, sequel or demo with no portrait art (e.g. "Control" → *CONTROL Resonant* = no art, *CONTROL Ultimate Edition* = 200 OK).
- **`get_game_size(path)`** — walks the install folder with `walkdir` and returns the exact sum of file sizes. Runs via `spawn_blocking` so the UI thread is never held up.
- **`detect_stores()`** — reports which common launchers are present (Steam, Epic, GOG, Battle.net, Ubisoft Connect, EA App, Xbox, Amazon Games, itch.io, Rockstar) using registry keys and well-known install paths.
- **Dependency note:** reqwest's default features pulled in 47 extra crates including `aws-lc-sys` (requires cmake) and QUIC. Switched to `native-tls` (Windows schannel) — now 19 crates, no C toolchain needed.

### Frontend Changes
- **Epic/GOG covers fixed.** Games are looked up by name once, cached in `localStorage`, and filled in progressively; a store's own art is the fallback. The lookup runs sequentially in the background so startup is never blocked.
- **Artwork suggestions while adding games.** The Add-game dialog searches as you type (700 ms debounce) and shows clickable 2:3 thumbnails; the Change-cover dialog got the same *Find artwork* button, so any game can be re-covered.
- **Real install size on disk.** Measured lazily — one game at a time, only for rows currently in view (IntersectionObserver) or the details panel you opened. Games that can't be measured show `—` instead of a made-up number.
- **Play-time tracking removed entirely** (per user request): the setting, the list *Played* column, the *Most played* sort, the card meta text and the panel row are all gone — it was never actually recorded anyway.
- **Stores in the sidebar are optional.** New *Show stores in the sidebar* behavior toggle; the group now only appears when it actually has games.
- **Sources checks 10 launchers** with install detection, a status dot and a per-store toggle. Launchers that can't be scanned yet are labelled honestly rather than showing a fake game count.

---

## Phase 6 — Bug Sweep, Tray Mode & Gamepad (Nov 19, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/lib.rs` | Data now lives in `app_data_dir()` (`%APPDATA%\com.gamelauncher.app`); state is managed inside `setup` |
| `src-tauri/src/services/cache.rs` | Writes create the folder first (`write_file`) |
| `src-tauri/src/services/launcher.rs` | Protocol links go through a new `shell_open` (no `cmd`); launch arguments are passed; working dir guarded |
| `src-tauri/src/commands/mod.rs` | `scan_all_games` / `rescan_platform` are async (`spawn_blocking`); `rescan_platform` merges; `open_url` uses `shell_open` |
| `src-tauri/src/scanners/steam.rs` | Reads `LastPlayed`; skips Steamworks Common Redistributables (228980) |
| `src-tauri/src/scanners/epic.rs` | Launches via `com.epicgames.launcher://apps/<ns>%3A<item>%3A<app>?action=launch&silent=true`; skips DLC/add-ons |
| `src-tauri/src/scanners/gog.rs` | Uses the registry's `exe` / `launchParam` when present (exe guessing kept as fallback) |
| `src-tauri/src/tray.rs` | **New** — tray icon (Show / Quit), hide-on-close, `set_keep_in_tray` command |
| `src-tauri/Cargo.toml` | Added `tray-icon` feature; removed unused `tokio`, `dirs`, `sysinfo` |

### Bug Fixes
| Issue | Fix |
|---|---|
| **Favorites / scan cache / store config never persisted** — state pointed at `%TEMP%\game-launcher`, which nothing created, and `fs::write` doesn't create folders. The cache save error was discarded, so the saved library was always empty; toggling a favorite failed (logged to console only) until a store toggle happened to create the folder. | Moved to the app data dir and made every write create its folder. Old data in `%TEMP%` is not migrated (none existed on the dev machine). |
| **"Recently played" always empty, default sort a no-op** — every scanner set `last_played: None` | Steam's `LastPlayed` is parsed; the frontend also records launches from Cabinet (`cabinet_last_launched`), so Epic/GOG/local games count too |
| **Custom-game launch arguments ignored** — stored in `launch_command`, but only `executable_path` was run | Arguments = what follows the exe in `launch_command`, passed verbatim (`raw_arg`). Works for games saved by earlier versions. |
| **"Search the web" lost its query** — `cmd /C start` treats `&` as a command separator | `shell_open` uses `rundll32 url.dll,FileProtocolHandler`; Steam and Epic links go the same way |
| **Epic games started from the exe**, skipping the launcher's login | Launch through the Epic launcher link |
| **Window froze during a scan** — sync Tauri commands run on the main thread | Scans run on the blocking pool |
| **`rescan_platform` wiped other stores from the cache** | Merges by id prefix |
| **"Scan on startup" did nothing; startup scan replaced the saved library with "Scanning…"** | Setting respected (always scans if nothing is saved); startup refresh is quiet and keeps the list on screen |
| **"Keep running in the tray" did nothing** | Implemented (`tray.rs`); the tray icon only appears while the setting is on |
| **Controller mode was keyboard-only and showed hidden games** | Gamepad support (A/B/Y, d-pad / left stick with repeat); hidden games excluded |

---

## Phase 7 — Seven More Launchers, SteamGridDB Art, Saved Sizes (Nov 19, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/scanners/common.rs` | **New** — Windows uninstall-registry reader, exe guessing, flag/XML parsers, `make_entry` |
| `src-tauri/src/scanners/{battlenet,ubisoft,ea,xbox,amazon,itch,rockstar}.rs` | **New** scanners (formats in README → Store Detection) |
| `src-tauri/src/models/mod.rs` | New `GameSource` variants (`itch.io` serialized with its dot); `ALL_STORES` scan order |
| `src-tauri/src/models/store_config.rs` | `enabled_stores()` walks `ALL_STORES`, so stores missing from an old `store_config.json` are scanned |
| `src-tauri/src/services/aggregator.rs` | All 10 scanners; same install folder from two stores is kept once (first store wins) |
| `src-tauri/src/services/launcher.rs` | `shell:AppsFolder\…` targets (Xbox) are opened with Explorer |
| `src-tauri/src/commands/mod.rs` | **New** `search_steamgriddb_covers(name, api_key)` — 600×900 static grids for the top 3 matches |
| `src-tauri/Cargo.toml` | Added `flate2` (already in the tree) for itch.io's gzipped receipts |

### Frontend Changes
- **All 10 launchers are scanned**; Sources shows real game counts for each, and store names display properly ("Battle.net", not "BattleNet").
- **Artwork for non-Steam games:** optional SteamGridDB API key under *Sources & settings → Artwork*. Automatic lookups take an exact Steam match first, then SteamGridDB, and only then Steam's loose top hit (Steam's search is fuzzy, so for a non-Steam game that hit is often a different game). Both *Find artwork* buttons show results from both. Saving a key re-checks every automatic cover once; covers you picked yourself are untouched.
- **Nested executables start from their own folder** (as a double-click would), not the install root — needed for exes like EA's `Game\Launcher\x.exe`.
- **EA titles prefer the `en_US` name** from `installerdata.xml`.
- **"No match" lookups retry after 14 days** instead of being cached forever (`cabinet_cover_miss`).
- **Install sizes are saved** (`cabinet_sizes`) and reused for 7 days while the install folder is unchanged; an older size is shown immediately while it's re-measured.
- **Start on a gamepad opens controller mode** (watched only while a controller is connected and the window is visible).
- Toggling a store now rescans in the background; a background scan no longer replaces the settings page with "Scanning…".

### Verification
- 14 unit tests cover the parsers (uninstall strings, `installerdata.xml`, `MicrosoftGame.config`, `.GamingRoot`, itch receipts/manifests, path de-duplication).
- A full scan on the dev machine still returns exactly its 3 real games. Leftover launcher data there — EA registry keys, an EA-published game in a Steam folder (*It Takes Two*), Battle.net agent data without the client, an empty `XboxGames` folder — produced no false entries.
- SteamGridDB routes were confirmed to exist (401 without a key), but no response has been parsed with a real key yet.
- **Not tested against real installs:** none of the seven new launchers has games on the dev machine.

---

## Phase 8 — Game Folders: Auto-detect Local Games (Nov 24, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/services/game_folders.rs` | **New** — game folders saved in `game_folders.json`: watched folders, the 30-minute switch, and every subfolder the user answered (`added` / `ignored`). `candidates()` offers direct subfolders that aren't in the library, skipping answered, hidden/system and launcher-library folders (`SteamLibrary`, `Epic Games`…), folders with no exe yet, and anything created or changed in the last 60 s (still copying) — those are re-checked later, not marked seen. Epic (`.egstore`) and GOG (`goggame-*.info`) installs are skipped so a store install caught by the 30-minute check before a rescan isn't listed twice |
| `src-tauri/src/commands/game_folders.rs` | **New** commands: `get/add/remove_game_folder(s)`, `set_game_folders_periodic`, `mark_game_folders`, `reset_ignored_folders`, `check_game_folders(known_paths)` (custom-game paths from the frontend + store games from the saved library), and native `pick_folder` / `pick_executable` |
| `src-tauri/src/scanners/common.rs` | `list_executables()` returns the ranked exe list (`guess_executable` now uses it); **new** `clean_title()` turns `Hades_v1.38 [GOG]` into `Hades` |
| `src-tauri/src/lib.rs`, `Cargo.toml` | Added `tauri-plugin-dialog` (used from Rust only, so no capability file is needed) |

### Frontend Changes
- **Sources & settings → Game folders:** add/remove folders, *Check now*, "N ignored · Suggest again", and *Check every 30 minutes* (on by default).
- **Checks on launch** (after the store scan, so fresh store installs aren't offered) and every 30 minutes while running, including in the tray.
- **One new game → popup** (name, exe picker, Ignore / Not now / Add game), shown only while the window is in front and nothing else is open — otherwise it waits behind a banner and opens when the window regains focus. **Several → banner** that opens a checklist; unticked games are ignored. *Not now* (or Escape) snoozes until the next launch.
- Detected games are custom games whose install folder is the game folder itself, so *Open install folder* and the size cover the whole game.
- **Add game → Browse** now uses the native file picker; the webview file input only gave the file name, not the full path.
- Custom-game ids get a counter suffix so games added in the same millisecond can't collide.
- Removing a custom game marks its folder *ignored*, so it isn't offered straight back but *Suggest again* restores it.

### Verification
- 4 new unit tests (`clean_title`, `list_executables`, candidate filtering, config round-trip); 19 total pass.
- Real app (debug build, isolated WebView2 profile, driven over CDP): launch check → banner → checklist; untick/rename/exe choice saved correctly; ignored count + *Suggest again*; single popup Ignore / Not now / Escape; popup held while unfocused and shown on focus; 30-minute switch persists. `C:\Games` dry run found its one game in 45 ms.
- Native pickers: folder and exe pickers open owned by the main window and return full paths (`C:\Games`, `…\notepad.exe`); cancel returns `null`. *Add folder* → pick `C:\Games` → popup offered "over the hill"; *Browse* opens the exe picker.
- **Not verified:** a real 30-minute timer tick.

---

## Phase 9 — Steam: Owned Games & Install from the App (Nov 24, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/services/steam_library.rs` | **New.** `owned_uninstalled_games()` reads the Steam client's own caches, so it needs no login or Web API key: `appcache/packageinfo.vdf` (licenses → app ids; package 0 skipped, since every account has it) and `appcache/appinfo.vdf` (name + type; only wanted entries are parsed). Handles packageinfo v27/v28 and appinfo v27/v28/v29; an unknown format returns nothing instead of garbage. When several accounts have used the PC, the list is narrowed to the current account's `userdata/<id>/config/librarycache`. `install_status(app_ids)` reports queued / preparing / downloading / verifying / installing / paused / installed / failed from `logs/content_log.txt`, with progress from `steamapps/downloading/state_<app>_<depot>.patch` (24 bytes per finished chunk ÷ "Downloading N chunks for depot D (manifest)"; the file's header holds the manifest id). Between checkpoints the estimate moves at the logged download rate but never more than one 64-chunk batch past the checkpoint, since Steam rewrites the file every ~64 chunks. Chunk totals are keyed by (depot, manifest) and the largest kept, because a retry can log only the chunks still missing; a resume's `update started : download a/b` sets a floor |
| `src-tauri/src/commands/mod.rs`, `lib.rs` | **New** commands `get_store_library(store)`, `install_store_game(store, app_id)` (opens `steam://install/<id>`, digits only) and `store_install_status(store, app_ids)` |
| `src-tauri/src/scanners/steam.rs` | Skips manifests without the "fully installed" flag (a first install still downloading), so they aren't listed as removed games; helpers shared with the new module |

### Frontend Changes
- **A store's page lists owned games that aren't installed**, after the installed ones: dimmed art, "Steam · Not installed", and **Install** in place of Play (grid, list, details panel, three-dot menu with *Open store page*). They never appear in All games, Recently played, Favorites or the other collections, and are kept apart from `allGames`, where `is_installed: false` means "removed". Hidden ones show under Hidden.
- **Install** opens Steam's own install dialog; the card then shows *Waiting for Steam… → Downloading 42% · 2.3 MB/s* (bar never moves backwards) *→ Verifying → Installing*, and when Steam reports it installed, rescans Steam so it becomes a normal playable card. Installs started in Steam itself are picked up while the Steam page is open (checked every 30 s). Status is polled every 2 s only while an install is moving or waiting for Steam after a click; paused or queued ones drop to every 30 s.
- Setting **Show games I own but haven't installed** (on by default).
- A cover whose every image fails now falls back to the generated title tile instead of a blank card.

### Research (why it works this way)
- Steam's app manifest only gets `BytesDownloaded` when a download stops, and Steam preallocates *and zero-fills* every file up front, so manifest fields, folder size and NTFS valid-data length are all useless for live progress. The chunk-state file is the only on-disk counter; Steam flushes it every few minutes, hence the rate-based extrapolation between checkpoints.
- Paused downloads: Steam's log history has `update canceled : Disabled (Suspended)` before each later resume, so that's read as "paused". Inferred from history, not watched live (see Verification).
- Epic: `com.epicgames.launcher://apps/<ns>%3A<id>%3A<app>?action=install` is handled by Epic's `AppInstallUriHandler` (confirms ownership, opens the install-location picker); `Data/Catalog/catcache.bin` (base64 JSON) lists owned items, and `releaseInfo[0].appId` is the manifest `AppName`. Epic logs no live progress — only a pending manifest with `InstallSize`. Not built yet.

### Verification
- 6 new unit tests (packageinfo skips package 0, appinfo v29 name/type, unknown formats, progress maths and the one-batch cap, finished/paused/failed states, resume with a partial chunk count); 25 total pass.
- Real files: 138 owned-not-installed games read in 33 ms.
- Real installs: Bongo Cat (88 MB) via `steam://install` while logging every signal; Find 100 Ducks and Blast Them! (813 MB) from the app's Install button (debug build, isolated WebView2 profile, driven over CDP): *Waiting for Steam… → Downloading 14% · 2.3 MB/s → … → Verifying files… →* toast "…is installed", rescan, card becomes a playable Steam game. A restarted app picked up the running download by itself.
- The first build ran 19 points ahead of Steam (67% shown vs 48% real) after the speed collapsed from 2.8 MB/s to 11 KB/s; the one-batch cap fixed it (59% shown = 59% checkpoint).
- **Not verified:** pausing/resuming live (the download finished first), Family Sharing, and a PC with more than one Steam account.

---

## Phase 10 — Epic Games: Owned Games & Install from the App (Nov 24, 2026)

### Backend Changes
| File | Change |
|---|---|
| `src-tauri/src/services/epic_library.rs` | **New.** Ownership comes from the launcher's ownership cache `%LOCALAPPDATA%\EpicGamesLauncher\Saved\Data\OC_<account>.dat` (v3: account id, count, then namespace / catalog item id / app name + flag + SHA-1 per entitlement; newest file wins; any other version returns nothing). Names and portrait box art (`DieselGameBoxTall`) come from `catcache.bin`, keeping only base games (in "games", not add-ons, no main game). Installed = a finished `Manifests\*.item`. Install opens `com.epicgames.launcher://apps/<ns>%3A<catalog id>%3A<app>?action=install` (each part checked to be `[A-Za-z0-9._-]`). Progress: bytes in the install folder ÷ the `Manifests\Pending\*.item` `InstallSize`; speed averaged over 10 s; "paused" after 60 s with no new bytes; "verifying" once ≥ 98% is on disk and the `.egstore` staging folder is empty |
| `src-tauri/src/services/store_library.rs` | **New.** Shared `LibraryGame` (now with `store`) and `InstallStatus`, and the per-store dispatch used by the three commands |
| `src-tauri/src/scanners/epic.rs` | Skips manifests marked `bIsIncompleteInstall` |

### Frontend Changes
- The Epic Games page lists owned games that aren't installed, the same way as Steam. Loading, installing and polling now work per store (`OWNED_STORES`); texts name the store ("Waiting for Epic Games…").
- *Open store page* for Epic searches the Epic Store by title (the catalog cache has no product slug).
- Store pages are titled with the store's display name ("Epic Games", not "Epic").

### Research
- **`catcache.bin` is not the library.** It held 112 "games" here, but Epic logs "found 64 entitled apps" and its ownership cache lists 65 entries: 6 games, plus Unreal Engine versions and plugins. Only games in the ownership cache are shown.
- The ownership cache can lag: Epic logged "cache reported NotOwned" for a newly claimed game and refreshed it on install. A game claimed on the website appears after the launcher next refreshes.
- `Data\DownloadManager\DownloadState_*.json` is just the queue (no progress), and the log has no progress lines. Bytes on disk do track the download well, because Epic writes into `.egstore\bps` as it goes rather than preallocating.

### Verification
- 7 new unit tests (ownership cache parsing and bad versions, base-game filter, install-link validation, base64, verifying phase, rate window, stall timer); 32 total pass.
- Real files: 4 owned-not-installed Epic games (Fallout 3 GOTY, Fortnite, Hogwarts Legacy, The Callisto Protocol), read in 36 ms.
- Real install: Melvor Idle (732 MB) from the app's Install button (debug build, isolated WebView2 profile, over CDP): *Waiting for Epic Games… → Downloading 19% · 10.4 MB/s → … 90% → 99% →* toast "Melvor Idle is installed", rescan, playable card. That run showed 30 s at "99%" while Epic verified, and a jumpy 2-second speed; both were fixed afterwards (unit-tested, not re-run live).
- A paused or cancelled Epic download leaves its Pending manifest behind; after 60 s with no new bytes it shows as *Paused in Epic Games* and drops to the 30 s poll. Checked against a real abandoned Unreal Engine 4.27 install ("downloading" → "paused" after 61 s).
- **Not verified:** pausing and resuming an Epic game live, and updates to installed games.

---

## Phase 10.1 — Right-click Menu, Store Pages, Game Folders (Nov 24, 2026)

### Frontend Changes
- **Right-click a game** (grid card or list row) to open its menu at the pointer; the keyboard's context-menu key opens it at the card. The webview's own menu no longer appears on games.
- **Open store page** for installed store games too: Steam opens the game's page by app id; Epic, GOG and itch.io search their store by title, and Xbox searches the Microsoft Store. Battle.net, Ubisoft, EA, Amazon and Rockstar don't get the item (no reliable link).
- Custom games: **Open game folder**, which falls back to the executable's folder when a game added by an older version saved no install folder.

### Verification
- Real app over CDP: right-click on a Steam, an Epic, an owned-not-installed and a custom game shows the right items at the pointer; the keyboard path positions under the card. *Open store page* opened the Steam page and Epic searches in the browser (the IPC intercept meant to stop that didn't hold). The folder fallback was checked offline (`C:\Games\Old Game\game.exe` → `C:\Games\Old Game`).

---

## Phase 11 — Trending Page (Nov 25, 2026)

### Backend Changes
- New `services/trending.rs` with two commands: `get_trending_games(list)` and `search_store_games(query)`. All data comes from Steam and needs no API key.
- Where each list comes from:
  - **Top sellers** and **Upcoming**: Steam's store search JSON (`filter=topsellers` / `popularcomingsoon`, `category1=998` for games only).
  - **Most played**: the official `ISteamChartsService/GetMostPlayedGames` chart.
  - **New & trending**: the first 200 of Steam's `popularnew` list, keeping only games released in the last 90 days. Steam's own list is mostly evergreen hits like CS2 and Dota 2.
- The search JSON has no app id field, so ids are read from the capsule URL (`/steam/apps/<id>/`); bundles and packages are skipped.
- One `IStoreBrowseService/GetItems` call turns the ids into names, covers, description, developer/publisher, release info, price and reviews. Anything that isn't `type` 0 (game) is dropped, which removes Wallpaper Engine from Most played.
- Cover URLs are built from each item's `asset_url_format`, because many file names are hashed. The fallback order is portrait `library_capsule`, then `main_capsule`, then `header`.
- Prices use the Windows "Country or region" setting (`HKCU\Control Panel\International\Geo\Name`) and fall back to US.
- Lists are cached in memory for 30 min and searches for 5 min, keyed by region.
- `http_client` and `encode_query` moved to `services/http.rs` so the commands and the trending service share them.

### Frontend Changes
- New **Discover → Trending** item in the sidebar.
- The page has tabs for Top sellers, New & trending, Most played and Upcoming, plus a **Search Steam** box. The search waits 400 ms after typing (Enter runs it at once), needs at least 2 characters, and keeps the cursor in the box while results load.
- Cards reuse the library grid. Corner tags show **Installed** or **Owned** (matched on `steam_<appid>`) and the discount. Below each card is the price (with the old price struck through when discounted), "Free to play", or the release date for upcoming games.
- Clicking a card opens a details panel with the description, developer, publisher, release date, reviews and price. It offers **Play** (installed), **Install** (owned; uses the existing install flow and progress) and **View on Steam**.
- Loading shows placeholder cards. Errors show **Try again**, and a search with no matches says so.
- Trending cards don't use `data-id`, so the library's right-click menu, game menu and cover lookups never touch them.
- The privacy policy now lists the Steam requests the Trending page makes (search terms and region).

### Verification
- 3 new unit tests (app ids from capsule URLs, parsing a store item, dropping non-games and empty reviews). The live test `cargo test --lib live_steam -- --ignored --nocapture` passes.
- Real debug app over CDP:
  - Results: Top sellers 48, New & trending 42, Most played 47, Upcoming 48. Prices were in ₹ (region IN) and no images were broken.
  - Library tags: "Owned" appeared on Apex, CS2 and PUBG. The Apex panel offers Install with the Steam install line.
  - Search: "hollow knight" kept focus and Hollow Knight came first. A query with no matches showed the empty message.
  - Clicking a tab clears the search, and the library still works afterwards.

## Phase 11.0.1 — Torrent Availability (Nov 25, 2026; released in 0.5.0)
- New `services/torrent.rs` and `check_torrent_availability(name)` command. It reads Hydra-format community catalogs (FitGirl, DODI and others) from raw.githubusercontent.com, with jsDelivr as a fallback, and caches them for 6 hours. Titles are matched on the user's PC.
- The Trending details panel has a **Torrents** row. It lists the sources whose catalog has the game and links to each site's search. When no catalog has the game, or none could be read, it shows plain site searches instead. Nothing is downloaded by the app.
- The privacy policy lists the catalog hosts and the site links (added with the 0.5.0 release).

## Phase 11.1 — Trending: Paging, Multiplayer Tab, Filters (Nov 26, 2026)

### Backend
- `get_trending_games` and `search_store_games` are replaced by `browse_store(tab, query, filters, start)`, which returns one page `{ games, total, next_start }`, and `store_filter_options()` (Steam's ~430 user tags from `tagdata/populartags`, cached for a day, plus the 30 store languages).
- Store pages now use the search page's `infinite=1` format: 50 rows per page, app ids from `data-ds-appid` (bundles and packages skipped), and the total match count. Paging follows the raw search offset, so rows GetItems drops never shift a page.
- Search was capped at 48 results with no way to see more. It now pages through everything Steam has ("portal": 3,385).
- New **Multiplayer** tab: top sellers with store category 1 (Multi-player). Choosing a sort browses every multiplayer game in that order instead.
- Filters sent to the store search: tags (all of), excluded tags, player modes and features (store categories, all of), OS, Steam Deck Verified/Playable, VR, language, free / paid, on sale, hide Early Access, and sort (Search and Multiplayer only; the store ignores `sort_by` under its ranked `filter=` lists).
- Filters checked on the GetItems data because the store search can't do them: max price (from `final_price_in_cents`; the store's `maxprice` only takes some per-currency values), lowest review %, fewest reviews, released within N days, year range. When these thin a page out, up to 6 store pages are read until 24 games remain.
- Most played (the weekly chart, ~100 games) has no search parameters, so every filter is applied to its GetItems data and the result is paged 50 at a time.
- GetItems now also returns tags, store categories, platforms (Windows/macOS/Linux, Deck rating, VR) and supported languages for each game.
- A 429 from Steam shows "The Steam store is busy" instead of a raw status.

### Frontend
- Infinite scroll: the next page loads when the grid's end is within 900 px, and new cards are appended without redrawing the grid. A "Load more" button is the fallback, and auto-loading stops after three pages in a row add nothing.
- A **Filters** button opens the filter panel. The panel has rows for Genres & tags, Players, Features, Price, Reviews, Release, Platform, Language and Library, plus "Clear all filters".
  - Tag chips cycle through include, exclude and off. Any of Steam's tags can be added from a searchable list.
  - "Hide games I own or have installed" is applied in the page.
- Filters are shared by all tabs and saved in localStorage. Text boxes wait 700 ms after typing before searching; other controls wait 250 ms.
- The count next to the title is Steam's total when it's known. Otherwise it's the number of games loaded, with "+" when more are available.
- The details panel adds Players, Platforms and Tags rows. Clicking a tag filters by it.

### Verified
- `cargo test --lib trending` covers the filter→parameter mapping, the result-row parser and the local and chart filters. The ignored `live_steam` test passed against the real store, including page 2 of every tab, search paging without duplicates, co-op + Linux, cheap + well reviewed, chart filters, and the language numbering checked against Elden Ring.
- Real debug app over CDP:
  - Top sellers went from 50 to 99 on scroll.
  - Multiplayer showed 2,759 games; adding Online co-op + Linux brought it to 202.
  - The Horror chip went include → exclude.
  - Most played with max ₹1000 and 80%+ reviews showed 35 of 94.
  - Search "portal" went from 50 to 100 on scroll, and the "Best reviewed" sort worked.
  - The Release filter is disabled on Upcoming.
  - Clicking a tag in the panel added it as a filter.

## Release 0.6.0 (Nov 29, 2026)
Phases 12 to 12.5 below: removed games move to Uninstalled, a Library refresh button, artwork search in the cover dialog, Uninstall from the Library, Riot Games detection, and the Free games page. The README, TECHNICAL.md and the privacy policy are updated to match.

## Phase 12 — Removed Games Move to Uninstalled, Library Refresh (Nov 29, 2026)
- A game whose folder was deleted (or left empty) no longer looks installed. It only appears under **Uninstalled** (and Hidden): faded cover, "not on this PC", no Play. Its panel explains why and offers Store page, or Remove from library for local games. Before, it sat in All games with a Play button that failed.
- The "Hide games I've removed" setting is gone. Hiding removed games is now always on.
- Backend: after each scan, a store game counts as installed only when its folder exists and isn't empty (`scanners::common::install_present`). A folder that can't be listed (WindowsApps) still counts as installed. New `missing_paths(paths)` command for a quick disk check without a full scan.
- Local games are checked too, by their executable. A game on an unplugged drive moves to Uninstalled and comes back when the drive does.
- New refresh button (↻) on the Library top bar. It rescans every store and re-checks local games while the library stays on screen, then reports what changed ("2 moved to Uninstalled"). The disk is also re-checked at startup and when the window regains focus (at most every 30 s).
- Trending no longer marks a Steam game whose files are gone as "Installed".

## Phase 12.1 — Artwork Search in the Cover Dialog (Nov 29, 2026)
- The cover dialog has its own **Search artwork** box. It opens pre-filled with the game's name and searches right away; edit the text and press Enter to search again (a shorter name, the original title, a sequel). Results come from Steam and, with a key, SteamGridDB, and each tile is labelled by source. The dialog is wider, with the preview beside the search.
- If no SteamGridDB key is set, or the key was rejected, the dialog offers a key field right there. Saving it searches again at once, with no trip to Settings.
- Steam art is now found through the item API's asset list (`trending::portrait_covers`), up to 10 matches. Newer Steam games keep their art under hashed file names, which the old fixed `library_600x900.jpg` URL missed. The old URL plus HEAD check remains as a fallback if the item API is down. Automatic covers for Epic, GOG and local games use the same search, so they benefit too.
- SteamGridDB returns up to 6 covers per matching game (was 4). Steam and SteamGridDB are searched at the same time.
- "Search the web" is now "Google Images" and searches for what's in the search box. A web image search inside the app was tried and dropped: Bing's results without an API key were full of spam, including explicit results for plain game names.

## Phase 12.2 — Uninstall from the Library (Nov 29, 2026)
- **Uninstall…** is in every installed game's ⋯ / right-click menu and its details panel. The app never deletes files itself; it hands off to whoever installed the game:
  - Steam games: `steam://uninstall/<id>`, so Steam asks to confirm and removes the files.
  - Everything else with a Windows uninstaller (GOG, EA, Ubisoft, Battle.net, Amazon, Rockstar, most local games with an installer): the entry in the registry's Uninstall list whose InstallLocation is the game's folder, or, when it records none, whose uninstaller sits directly in that folder (GOG's `unins000.exe`). It's started with `ShellExecuteW`, so an uninstaller that needs admin gets its UAC prompt. The confirmation names the program as Windows lists it.
  - Epic Games has no uninstall link, so the Epic library opens with directions (⋯ → Uninstall). Xbox games open Windows' Installed apps.
  - No uninstaller (a portable local game): the app offers to open the folder so the user can delete it. The game then moves to Uninstalled on its own.
- New `uninstall_plan(game)` / `uninstall_game(game)` commands in `services/uninstall.rs`. The backend looks up the uninstaller from the game's folder, so the page never passes a command line to run.
- After an uninstall starts, the game's folder is checked every 5 s (for up to 15 minutes). Once it's gone the library rescans and a toast confirms; Steam and Epic games then show as owned, with Install, on their store's page.

## Phase 12.3 — Riot Games (VALORANT, League of Legends) (Nov 29, 2026)
- New **Riot Games** source (`scanners/riot.rs`, store id `riot`, `GameSource::Riot`). It's on by default and listed under Stores & launchers.
- Games come from the Riot Client's entries in Windows' Uninstall list (`RiotClientServices.exe --uninstall-product=valorant --uninstall-patchline=live`), with the client's own `Metadata\<product>.<patchline>\*.product_settings.yaml` as a fallback. The Riot Client itself is skipped.
- Launching goes through the Riot Client (`RiotClientServices.exe --launch-product=valorant --launch-patchline=live`), as Riot's own shortcuts do. Login, patching and Vanguard work as normal.
- Uninstall (Phase 12.2) finds Riot's registered uninstaller for each game.
- `split_command` moved to `scanners/common.rs` for both modules.
- Verified on a real install: the ignored `live_riot` test found `riot_valorant | VALORANT | C:\Riot Games\VALORANT\live` with the right launch command. Launching wasn't tried, because it starts the Riot Client and Vanguard.

## Phase 12.4 — Free Games Page: Epic Giveaways and 100%-off Deals (Nov 29, 2026)
- New **Free games** page under Discover. The sidebar shows how many games are free to claim right now. It loads in the background at startup.
  - **Free on Epic Games now:** the current weekly giveaways, with when each ends ("Free until Thu, Dec 3, 9:30 PM", "Ends in 4 days") and the usual price struck out.
  - **Coming next on Epic:** next week's free games, with their start date.
  - **100% off in other stores:** paid games that are temporarily free to keep on Steam, GOG, Humble, Fanatical and other stores. Separate from regular sales; credited to CheapShark.
  - Cards show "Owned" / "In library" when you already have the game (by Steam app id, else by name). Clicking a card opens its store page in the browser to claim it. A refresh button re-checks right away.
- Backend: `services/free_games.rs` and `get_free_games(refresh)`. Epic data comes from the store's public `freeGamesPromotions` feed, in the user's region, so prices are in their currency. A game counts as free when an offer has `discountPercentage: 0` and is live, or upcoming for the next section. Store links come from `productSlug` or the product-home page mapping, with `/bundles/` for bundles. Portrait art (`OfferImageTall`) is preferred.
- Other stores come from CheapShark `deals?upperPrice=0`. Only real drops count (normal price > 0, 100% savings); Epic's own deals are skipped because the Epic sections list them. Links use CheapShark's redirect, as its terms ask. Steam deals get portrait art through `portrait_covers`.
- Both sources are fetched together and cached for 30 minutes. If one fails, the other still shows, with a note.
- The privacy policy lists the two new hosts and the artwork-search change.
- Verified: unit tests cover the Epic feed (now / next / ended / bundle links / price) and the CheapShark filter. The ignored `live_free_games` test read the real feeds: Firestone and Bread and Fred (₹539) are free now, and Strange Antiquities (₹639) is free from Dec 3. Nothing is 100% off outside Epic today.

## Phase 12.5 — Fixes from the Real-app Smoke Test (Nov 29, 2026)
- The cover search offered soundtracks and DLC ("Hollow Knight - Official Soundtrack", "Gods & Nightmares") as covers. `portrait_covers` now keeps only GetItems type 0 (games); soundtracks are type 11 and DLC type 4.
- Free games cards took seconds to show, because Epic's key images are full size (Bread and Fred: 1.25 MB). The CDN's resize parameters make it 47 KB.
- Riot games no longer take Steam's loose cover match: "League of Legends" picked up the spin-off "CONVERGENCE".
- Smoke-tested in a debug build over CDP, with a clean console:
  - Library loads, and ↻ toasts "Library is up to date".
  - The Uninstalled and Riot Games views load; VALORANT is listed.
  - `uninstall_plan` returns registry for VALORANT and steam for a Steam game. No uninstall was started.
  - The ⋯ menu has Uninstall….
  - The cover dialog searches on open (VALORANT: no Steam art, plus the SteamGridDB key prompt), and Enter searches again.
  - Free games shows 2 now and 1 next, with local dates, and the sidebar shows 2.
  - Trending still loads, and Settings lists Riot Games.

## Release 0.7.0 (Dec 15, 2026)
Phase 13 below: the new Epic Games Launcher, play time, an update checker, Free games improvements and themes. The README, TECHNICAL.md and the privacy policy are updated to match.

## Phase 13 — New Epic Launcher, Play Time, Updates, Themes (Dec 15, 2026)
- **New Epic Games Launcher.** Epic's December 2026 launcher moved everything to `%LOCALAPPDATA%\com.epicgames.eglv2` and deleted the old manifests, so Epic games and the launcher stopped being detected. Installed games, owned games, install progress and detection now read the new launcher's files, and the old launcher's as a fallback. Game ids are unchanged, so favorites and covers carry over. Owned games already installed through another store (VALORANT via Riot) aren't offered for install.
- **Play time** from Steam (`localconfig.vdf`) and the new Epic launcher (`playtime-cache.json`): in the details panel, a list-view column and a **Most played** sort. Epic's last played date is read too.
- **Update checker** for the GitHub build: once a day it asks GitHub for the latest release and shows a banner (Download / Later). Settings → Updates has the version, Check now and an on/off toggle. The Microsoft Store build never checks.
- **Free games:**
  - New giveaways are highlighted, and the sidebar count turns green until the page is opened.
  - Epic's "free now" and "coming next" share one row.
  - Steam user reviews and Metacritic scores are shown.
  - Clicking opens the game in the Epic Games Launcher or Steam when installed.
- **Steam links** (Store page, Trending's Open in Steam, Steam deals) open in the Steam client, and only fall back to the website when Steam isn't installed.
- **Themes:** Settings → Appearance. Default keeps the current look; **Snow** is a blue-grey winter night with falling snow. (A Christmas theme was tried and replaced.)
- The GitHub installer and uninstaller use the app icon instead of NSIS's default.

---

## Known Issues
- **The seven new scanners are untested against real installs** — Battle.net, Ubisoft, EA, Xbox, Amazon, itch.io and Rockstar were written from each launcher's documented on-disk format and unit-tested with sample data only.
- **SteamGridDB response parsing is untested with a real key** — the field names (`data[].id/name/url`) follow the API docs.
- **Xbox scan probes drives C:–Z:** — a disconnected mapped network drive can make that check slow (the scan runs in the background, so the window stays responsive).
- **itch.io: only the default install folder** (`%APPDATA%\itch\apps`) is scanned; extra install locations set in the itch app are not.
- **EA, Rockstar, Battle.net, itch.io launch through the game's exe** (which hands off to its launcher); if a title's exe is guessed wrong, set it right by adding it as a local game.
- **Without a SteamGridDB key, games not on Steam get no artwork** — they fall back to the store thumbnail or a gradient tile.
- **Desktop folder builds fail** with file-lock errors — always build from `C:\Users\91623\code\GAMELAUCNHER`.
- **Git remote contains a plaintext PAT** in `.git/config` (and `.env.local`) — should be revoked and replaced with a credential helper.
- **GOG changes are untested** — no GOG install on the dev machine; registry value names (`exe`, `launchParam`) follow GOG's documented layout.
- **Steam tools still appear as games** — only the redistributables package is filtered; apps like Wallpaper Engine can be hidden from the three-dot menu.
- **Gamepad needs a first press** — WebView2 exposes controllers only after a button is pressed; controller mode is opened from the sidebar.

---

## File Structure
```
game-launcher/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs              # Entry point
│   │   ├── lib.rs               # Tauri builder + state management
│   │   ├── tray.rs              # Tray icon + "keep running in the tray"
│   │   ├── models/
│   │   │   ├── mod.rs           # GameEntry, GameSource, CoverSuggestion, DetectedStore
│   │   │   └── store_config.rs  # StoreConfig (store_config.json)
│   │   ├── scanners/
│   │   │   ├── mod.rs           # PlatformScanner trait
│   │   │   ├── common.rs        # Uninstall registry, exe guessing, parsers
│   │   │   ├── steam.rs         # Steam scanner (dedup + 600x900 covers)
│   │   │   ├── epic.rs          # Epic Games scanner
│   │   │   ├── gog.rs           # GOG scanner
│   │   │   ├── battlenet.rs     # Battle.net
│   │   │   ├── ubisoft.rs       # Ubisoft Connect
│   │   │   ├── ea.rs            # EA app / Origin
│   │   │   ├── xbox.rs          # Xbox app (XboxGames)
│   │   │   ├── amazon.rs        # Amazon Games
│   │   │   ├── itch.rs          # itch.io
│   │   │   └── rockstar.rs      # Rockstar Games Launcher
│   │   ├── services/
│   │   │   ├── mod.rs
│   │   │   ├── aggregator.rs    # Combines scanners; enabled stores; path de-dup
│   │   │   ├── cache.rs         # Disk cache + favorites persistence (app data dir)
│   │   │   ├── steam_library.rs # Owned Steam games + live install progress
│   │   │   ├── epic_library.rs  # Owned Epic games + install progress
│   │   │   ├── store_library.rs # Shared types + per-store dispatch
│   │   │   ├── trending.rs      # Trending tabs, Steam search + filters (Trending page)
│   │   │   ├── http.rs          # Shared HTTP client + URL encoding
│   │   │   └── launcher.rs      # Game launching + shell_open (links without cmd)
│   │   └── commands/mod.rs      # Tauri commands
│   ├── icons/                   # App icon set + per-store PNGs (generated)
│   └── tauri.conf.json
├── scripts/
│   └── generate-icons.mjs       # Icon generator (sharp)
├── src/
│   ├── main.js                  # Frontend logic
│   ├── styles/main.css          # Dark theme + UI styles
│   └── assets/design/           # Design reference
├── index.html                   # Entry HTML
├── CHANGELOG.md                 # This file
└── README.md
```
