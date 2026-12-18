//! Repository-level checks for the MNT-347 acceptance criteria, extended for
//! CH-25: the wiki page and its index, the relative-link check from
//! `wiki/AGENTS.md`, the user-facing documentation in `wiki/docs/MORE.md`,
//! the documented shortcut table and state example, and the persisted playlist
//! collection. The CH-25 pure UI helpers live in `src/ui/metadata_tests.rs`
//! and the playlist restore path in `src/library/tags_tests.rs`.

use crate::actions::bind_keys;
use crate::settings::{PlayerState, PlaylistState, Settings, ensure_first_run};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use walkdir::WalkDir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wiki_pages(wiki: &Path) -> Vec<PathBuf> {
    let mut pages: Vec<_> = fs::read_dir(wiki.join("pages"))
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("md"))
        .collect();
    pages.sort();
    pages
}

fn page_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().to_string()
}

fn markdown_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        links.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    links
}

#[test]
fn wiki_has_an_indexed_page_for_the_metadata_editor() {
    let wiki = repo_root().join("wiki");
    let pages = wiki_pages(&wiki);
    let mut found = None;
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        let has_ticket = text.lines().any(|line| {
            let line = line.trim();
            line.strip_prefix("Ticket:")
                .is_some_and(|value| value.split_whitespace().any(|token| token == "MNT-347"))
        });
        if has_ticket {
            found = Some((page_name(page), text));
            break;
        }
    }
    let (name, text) = found.expect("a wiki page carrying `Ticket: MNT-347`");
    let lower = text.to_lowercase();
    assert!(
        lower.contains("metadata"),
        "the MNT-347 page must mention the metadata editor"
    );
    assert!(lower.contains("editor") || lower.contains("edit"));

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    for page in &pages {
        let name = page_name(page);
        assert!(
            index.contains(name.as_str()),
            "wiki page {name} is missing from wiki/INDEX.md"
        );
    }
    let pages_section = index
        .split_once("## Pages")
        .and_then(|(_, rest)| rest.split_once("## By topic"))
        .map(|(pages, _)| pages)
        .expect("wiki/INDEX.md has both a `## Pages` and a `## By topic` section");
    assert!(
        pages_section.contains(name.as_str()),
        "the MNT-347 page is not listed under `## Pages`"
    );
    let topic_section = index
        .split_once("## By topic")
        .map(|(_, section)| section)
        .expect("wiki/INDEX.md has a `## By topic` section");
    assert!(
        topic_section.contains(name.as_str()),
        "the MNT-347 page is not listed under a topic cluster"
    );
}

#[test]
fn every_relative_wiki_link_resolves_and_every_page_is_indexed() {
    let wiki = repo_root().join("wiki");
    let mut checked = 0usize;
    for entry in WalkDir::new(&wiki)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("md") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(path).unwrap();
        for url in markdown_links(&text) {
            if url.starts_with("http") || url.starts_with('#') {
                continue;
            }
            let target = url.split('#').next().unwrap_or("");
            if target.is_empty() {
                continue;
            }
            let target_path = path.parent().unwrap().join(target);
            assert!(
                target_path.exists(),
                "broken relative link {url:?} in {}",
                path.display()
            );
        }
    }
    assert!(checked > 0, "no wiki markdown files found");

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    for page in wiki_pages(&wiki) {
        let name = page_name(&page);
        assert!(index.contains(name.as_str()), "unindexed wiki page {name}");
    }
}

#[test]
fn user_visible_metadata_editing_is_documented_once() {
    let root = repo_root();
    let more = fs::read_to_string(root.join("wiki/docs/MORE.md")).unwrap();
    let lower = more.to_lowercase();
    assert!(
        lower.contains("metadata"),
        "MORE.md must document the metadata editor"
    );
    assert!(
        lower.contains("right-click") || lower.contains("right click"),
        "MORE.md must document the right-click row menu"
    );
    for field in [
        "artist", "title", "album", "year", "track", "comment", "genre",
    ] {
        assert!(
            lower.contains(field),
            "MORE.md must document the editable {field} field"
        );
    }
    assert!(
        lower.contains("cover"),
        "MORE.md must document the cover actions"
    );
    for action in ["add", "replace", "delete"] {
        assert!(
            lower.contains(action),
            "MORE.md must document the cover {action} action"
        );
    }

    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let readme_lower = readme.to_lowercase();
    assert!(
        !readme_lower.contains("metadata editor") && !readme_lower.contains("edit metadata"),
        "README.md must not restate the metadata editor docs owned by MORE.md"
    );
    assert!(
        !readme_lower.contains("right-click"),
        "README.md must not restate the right-click metadata menu"
    );
}

#[test]
fn wiki_has_an_indexed_page_for_playlist_tabs() {
    let wiki = repo_root().join("wiki");
    let pages = wiki_pages(&wiki);
    let mut found = None;
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        let has_ticket = text.lines().any(|line| {
            let line = line.trim();
            line.strip_prefix("Ticket:")
                .is_some_and(|value| value.split_whitespace().any(|token| token == "CH-25"))
        });
        if has_ticket {
            found = Some((page_name(page), text));
            break;
        }
    }
    let (name, text) = found.expect("a wiki page carrying `Ticket: CH-25`");
    let lower = text.to_lowercase();
    assert!(
        lower.contains("playlist"),
        "the CH-25 page must mention playlists"
    );
    assert!(lower.contains("tab"), "the CH-25 page must mention tabs");

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    let pages_section = index
        .split_once("## Pages")
        .and_then(|(_, rest)| rest.split_once("## By topic"))
        .map(|(pages, _)| pages)
        .expect("wiki/INDEX.md has both a `## Pages` and a `## By topic` section");
    assert!(
        pages_section.contains(name.as_str()),
        "the CH-25 page is not listed under `## Pages`"
    );
    let topic_section = index
        .split_once("## By topic")
        .map(|(_, section)| section)
        .expect("wiki/INDEX.md has a `## By topic` section");
    assert!(
        topic_section.contains(name.as_str()),
        "the CH-25 page is not listed under a topic cluster"
    );
}

#[test]
fn user_visible_playlist_tabs_are_documented_once() {
    let root = repo_root();
    let more = fs::read_to_string(root.join("wiki/docs/MORE.md")).unwrap();
    let lower = more.to_lowercase();
    assert!(
        lower.contains("playlist tabs"),
        "MORE.md must document the playlist tabs"
    );
    for action in ["add", "close", "rename", "reorder"] {
        assert!(
            lower.contains(action),
            "MORE.md must document the tab {action} action"
        );
    }
    assert!(
        lower.contains("playlists"),
        "MORE.md must document the playlists state key"
    );

    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let readme_lower = readme.to_lowercase();
    assert!(
        !readme_lower.contains("right-click"),
        "README.md must not restate the right-click tab menu"
    );
}

// ------------------------------------------------------- CH-25 state schema

static CH25_NEXT: AtomicU64 = AtomicU64::new(0);

fn ch25_temp_dir(name: &str) -> PathBuf {
    let id = CH25_NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("skald-ch25-{name}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn assert_usable_state(state: &PlayerState) {
    assert!(!state.playlists.is_empty(), "at least one playlist");
    for playlist in &state.playlists {
        assert!(!playlist.name.trim().is_empty());
    }
    assert!(state.active < state.playlists.len());
}

#[test]
fn ch25_fresh_install_starts_with_one_default_playlist() {
    let dir = ch25_temp_dir("first-run");
    ensure_first_run(&dir).unwrap();

    assert!(dir.join("state.json").is_file());
    let raw = fs::read_to_string(dir.join("state.json")).unwrap();
    let parsed: PlayerState = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed.playlists.len(), 1);
    assert_eq!(parsed.playlists[0].name, "Default");
    assert!(parsed.playlists[0].tracks.is_empty());
    assert_eq!(parsed.active, 0);

    let loaded = PlayerState::load(&dir);
    assert_eq!(loaded.playlists.len(), 1);
    assert_eq!(loaded.playlists[0].name, "Default");
    assert!(loaded.playlists[0].tracks.is_empty());
    assert_eq!(loaded.active, 0);

    let settings_raw = fs::read_to_string(dir.join("settings.json")).unwrap();
    let settings: Settings = serde_json::from_str(&settings_raw).unwrap();
    assert_eq!(settings, Settings::default());
    let settings_lower = settings_raw.to_lowercase();
    assert!(!settings_lower.contains("playlist"));
    assert!(!settings_lower.contains("\"tracks\""));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_named_playlists_round_trip_with_their_own_order() {
    let dir = ch25_temp_dir("multi-state");
    fs::create_dir_all(&dir).unwrap();
    Settings::default().save(&dir).unwrap();
    let settings_before = fs::read_to_string(dir.join("settings.json")).unwrap();

    let state = PlayerState {
        playlists: vec![
            PlaylistState {
                name: "Default".to_string(),
                tracks: vec![
                    PathBuf::from("/music/z.flac"),
                    PathBuf::from("/music/a.mp3"),
                ],
                last_track: Some(PathBuf::from("/music/z.flac")),
                last_position_ms: 0,
            },
            PlaylistState {
                name: "Road".to_string(),
                tracks: vec![
                    PathBuf::from("/music/q.wav"),
                    PathBuf::from("/music/b.flac"),
                    PathBuf::from("/music/m.mp3"),
                ],
                last_track: Some(PathBuf::from("/music/q.wav")),
                last_position_ms: 48_250,
            },
            PlaylistState {
                name: "Party".to_string(),
                tracks: vec![PathBuf::from("/music/y.mp3"), PathBuf::from("/music/c.wav")],
                last_track: None,
                last_position_ms: 0,
            },
        ],
        active: 1,
        ..Default::default()
    };
    state.save(&dir).unwrap();

    let loaded = PlayerState::load(&dir);
    assert_eq!(loaded, state);

    let raw = fs::read_to_string(dir.join("state.json")).unwrap();
    assert!(raw.contains("\"playlists\""));
    for name in ["Default", "Road", "Party"] {
        assert!(raw.contains(name), "state.json is missing {name}");
    }

    let settings_after = fs::read_to_string(dir.join("settings.json")).unwrap();
    assert_eq!(settings_after, settings_before);
    assert!(!settings_after.to_lowercase().contains("playlist"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_legacy_state_without_playlists_migrates_to_one_default_playlist() {
    let dir = ch25_temp_dir("legacy-state");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("state.json"),
        br#"{"tracks": ["/music/a.flac", "/music/b.mp3"], "last_track": "/music/a.flac", "last_position_ms": 48250}"#,
    )
    .unwrap();

    let loaded = PlayerState::load(&dir);
    assert_ne!(loaded, PlayerState::default());
    assert_eq!(loaded.playlists.len(), 1);
    assert_eq!(loaded.playlists[0].name, "Default");
    assert_eq!(
        loaded.playlists[0].tracks,
        vec![
            PathBuf::from("/music/a.flac"),
            PathBuf::from("/music/b.mp3")
        ]
    );
    assert_eq!(
        loaded.playlists[0].last_track,
        Some(PathBuf::from("/music/a.flac"))
    );
    assert_eq!(loaded.playlists[0].last_position_ms, 48_250);
    assert_eq!(loaded.active, 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_damaged_or_out_of_range_state_degrades_to_a_usable_state() {
    let dir = ch25_temp_dir("damaged");
    fs::create_dir_all(&dir).unwrap();

    for broken in [&b"{not json"[..], &b"[1, 2, 3]"[..]] {
        fs::write(dir.join("state.json"), broken).unwrap();
        let loaded = PlayerState::load(&dir);
        assert_eq!(loaded.playlists.len(), 1);
        assert_eq!(loaded.playlists[0].name, "Default");
        assert!(loaded.playlists[0].tracks.is_empty());
        assert_eq!(loaded.active, 0);
        assert_usable_state(&loaded);
    }

    fs::write(dir.join("state.json"), br#"{"playlists": [], "active": 0}"#).unwrap();
    let empty = PlayerState::load(&dir);
    assert_eq!(empty.playlists.len(), 1);
    assert_eq!(empty.playlists[0].name, "Default");
    assert!(empty.playlists[0].tracks.is_empty());
    assert_usable_state(&empty);

    fs::write(
        dir.join("state.json"),
        br#"{
            "playlists": [
                {"name": "One", "tracks": ["/music/a.flac"]},
                {"name": "Two", "tracks": []}
            ],
            "active": 7
        }"#,
    )
    .unwrap();
    let clamped = PlayerState::load(&dir);
    assert_eq!(clamped.playlists.len(), 2);
    assert!(clamped.active < clamped.playlists.len());
    assert_usable_state(&clamped);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_saving_playlists_is_atomic_and_replaces_the_previous_state() {
    let dir = ch25_temp_dir("atomic-state");
    let first = PlayerState {
        playlists: vec![
            PlaylistState {
                name: "Default".to_string(),
                tracks: vec![PathBuf::from("/music/a.flac")],
                ..Default::default()
            },
            PlaylistState {
                name: "Road".to_string(),
                tracks: vec![PathBuf::from("/music/b.wav")],
                ..Default::default()
            },
        ],
        active: 1,
        ..Default::default()
    };
    first.save(&dir).unwrap();

    let second = PlayerState {
        playlists: vec![PlaylistState {
            name: "Focus".to_string(),
            tracks: vec![
                PathBuf::from("/music/c.mp3"),
                PathBuf::from("/music/d.flac"),
            ],
            ..Default::default()
        }],
        active: 0,
        ..Default::default()
    };
    second.save(&dir).unwrap();

    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["state.json".to_string()]);
    assert!(!dir.join("state.json.tmp").exists());

    let loaded = PlayerState::load(&dir);
    assert_eq!(loaded, second);
    assert_ne!(loaded, first);
    assert_eq!(loaded.playlists.len(), 1);

    let _ = fs::remove_dir_all(&dir);
}

// ------------------------------------------------- CH-25 docs and repo files

#[test]
fn ch25_every_bound_key_has_a_row_in_the_shortcut_table() {
    let more = fs::read_to_string(repo_root().join("wiki/docs/MORE.md")).unwrap();
    let lower = more.to_lowercase();
    let table = lower
        .split_once("## shortcuts")
        .and_then(|(_, rest)| rest.split_once("\n## "))
        .map(|(section, _)| section)
        .expect("MORE.md has a Shortcuts section");
    let bindings = bind_keys();
    assert!(!bindings.is_empty());
    let tokens: Vec<&str> = table
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .flat_map(|line| line.split(|character: char| !character.is_ascii_alphanumeric()))
        .filter(|token| !token.is_empty())
        .collect();
    for binding in bindings {
        let key = binding.keystrokes()[0].key().to_lowercase();
        let documented = if key == "escape" { "esc" } else { key.as_str() };
        assert!(
            tokens.contains(&documented),
            "bound key {key} is missing from the MORE.md Shortcuts table"
        );
    }
}

#[test]
fn ch25_wiki_page_for_playlist_tabs_is_linked_and_indexed() {
    let wiki = repo_root().join("wiki");
    let pages = wiki_pages(&wiki);
    let mut found = None;
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        let has_ticket = text.lines().any(|line| {
            let line = line.trim();
            line.strip_prefix("Ticket:")
                .is_some_and(|value| value.split_whitespace().any(|token| token == "CH-25"))
        });
        if has_ticket {
            found = Some((page.clone(), text));
            break;
        }
    }
    let (page, text) = found.expect("a wiki page carrying `Ticket: CH-25`");
    let name = page_name(&page);
    let lower = text.to_lowercase();
    assert!(
        lower.contains("playlist"),
        "the CH-25 page must mention playlists"
    );
    assert!(lower.contains("tab"), "the CH-25 page must mention tabs");

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    let pages_section = index
        .split_once("## Pages")
        .and_then(|(_, rest)| rest.split_once("## By topic"))
        .map(|(pages, _)| pages)
        .expect("wiki/INDEX.md has both `## Pages` and `## By topic`");
    assert!(
        pages_section.contains(&name),
        "the CH-25 page is not listed under `## Pages`"
    );
    let topic_section = index
        .split_once("## By topic")
        .map(|(_, section)| section)
        .expect("wiki/INDEX.md has a `## By topic` section");
    let playlist_cluster = topic_section
        .split_once("### Playlist")
        .map(|(_, rest)| {
            rest.split_once("\n### ")
                .map(|(section, _)| section)
                .unwrap_or(rest)
        })
        .expect("wiki/INDEX.md has a `### Playlist` cluster");
    assert!(
        playlist_cluster.contains(&name),
        "the CH-25 page is not listed under the `### Playlist` cluster"
    );

    for entry in WalkDir::new(&wiki)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("md") {
            continue;
        }
        let text = fs::read_to_string(path).unwrap();
        for url in markdown_links(&text) {
            if url.starts_with("http") || url.starts_with('#') {
                continue;
            }
            let target = url.split('#').next().unwrap_or("");
            if target.is_empty() {
                continue;
            }
            assert!(
                path.parent().unwrap().join(target).exists(),
                "broken relative link {url:?} in {}",
                path.display()
            );
        }
    }
    for page in &pages {
        let page = page_name(page);
        assert!(
            index.contains(page.as_str()),
            "wiki page {page} is missing from wiki/INDEX.md"
        );
    }
}

#[test]
fn ch25_playlist_tabs_are_documented_once() {
    let root = repo_root();
    let more = fs::read_to_string(root.join("wiki/docs/MORE.md")).unwrap();
    let lower = more.to_lowercase();
    assert!(lower.contains("playlist tabs"));
    assert!(lower.contains("add"));
    assert!(lower.contains("right-click") || lower.contains("right click"));
    assert!(lower.contains("rename"));
    assert!(lower.contains("close button") || (lower.contains("close") && lower.contains("tab")));
    assert!(lower.contains("state.json"));
    assert!(lower.contains("playlists"));

    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let readme_lower = readme.to_lowercase();
    for forbidden in [
        "right-click",
        "rename",
        "close button",
        "tab menu",
        "drag a tab",
        "drag it to reorder",
    ] {
        assert!(
            !readme_lower.contains(forbidden),
            "README.md must not restate the tab behaviour ({forbidden})"
        );
    }
}

#[test]
fn ch25_documented_state_json_example_loads_with_the_real_schema() {
    let more = fs::read_to_string(repo_root().join("wiki/docs/MORE.md")).unwrap();
    let after = more
        .split_once("### `~/.config/skald/state.json`")
        .map(|(_, rest)| rest)
        .expect("MORE.md documents the state.json shape");
    let fence_start = after
        .find("```json")
        .map(|index| index + "```json".len())
        .expect("the state.json section has a json block");
    let fence = &after[fence_start..];
    let body_start = fence.find('\n').map(|index| index + 1).unwrap_or(0);
    let body = &fence[body_start..];
    let body_end = body.find("```").expect("the json block is closed");
    let json = &body[..body_end];

    let state: PlayerState =
        serde_json::from_str(json).expect("the documented state.json example must load");
    assert_eq!(state.playlists.len(), 1);
    let playlist = &state.playlists[0];
    assert_eq!(playlist.name, "Default");
    assert_eq!(
        playlist.tracks,
        vec![
            PathBuf::from("/Users/me/Music/Album/01 - Track.flac"),
            PathBuf::from("/Users/me/Music/Album/02 - Track.mp3")
        ]
    );
    assert_eq!(
        playlist.last_track,
        Some(PathBuf::from("/Users/me/Music/Album/01 - Track.flac"))
    );
    assert_eq!(playlist.last_position_ms, 48_250);
    assert_eq!(state.active, 0);
}

#[test]
fn ch25_every_source_module_is_listed_in_agents_md() {
    let root = repo_root();
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    let mut checked = 0usize;
    for folder in ["src/ui", "src/library"] {
        for entry in fs::read_dir(root.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if !name.ends_with(".rs") || name == "mod.rs" || name.ends_with("_tests.rs") {
                continue;
            }
            let stem = name.trim_end_matches(".rs");
            checked += 1;
            assert!(
                agents.contains(stem),
                "AGENTS.md Layout is missing {folder}/{name}"
            );
        }
    }
    assert!(checked > 0, "no source modules found");
}

#[test]
fn ch25_wiki_has_no_stray_files() {
    let wiki = repo_root().join("wiki");
    let mut stray = Vec::new();
    for entry in WalkDir::new(&wiki)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        if matches!(extension, "lock" | "tmp" | "m3u") {
            stray.push(
                path.strip_prefix(&wiki)
                    .unwrap()
                    .to_string_lossy()
                    .to_string(),
            );
        }
    }
    assert!(stray.is_empty(), "stray files in wiki/: {stray:?}");
}
