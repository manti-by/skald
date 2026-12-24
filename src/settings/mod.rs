//! On-disk settings and playlist state.
//!
//! Skald keeps two JSON files in [`config_dir`]: `settings.json` (window,
//! volume, equalizer) and `state.json` (the playlists and the last playback
//! position). Both are created on first run and written through a temporary
//! file followed by a rename so an interrupted write can never truncate the
//! previous copy.

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const EQ_BANDS: usize = 5;
pub const MIN_VOLUME: f32 = 0.0;
pub const MAX_VOLUME: f32 = 1.0;

/// Name of the playlist a fresh install starts with, and of the one an older
/// single-playlist `state.json` migrates into.
pub const DEFAULT_PLAYLIST_NAME: &str = "Default";

/// Directory that owns both JSON files.
///
/// Linux honours `$XDG_CONFIG_HOME`; macOS always uses `~/.config/skald`, as
/// the ticket requires, instead of `~/Library/Application Support`.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir).join("skald");
    }

    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("skald")
}

/// The geometry of the main window, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowState {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// `settings.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub window: Option<WindowState>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default, rename = "eq", alias = "eq_gains")]
    pub eq: [f32; EQ_BANDS],
}

fn default_volume() -> f32 {
    0.8
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            window: None,
            volume: default_volume(),
            eq: [0.0; EQ_BANDS],
        }
    }
}

impl Settings {
    /// Reads `settings.json`, returning defaults when the file is absent or
    /// unreadable. Invalid values are clamped rather than rejected.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("settings.json");
        let mut settings = match fs::read_to_string(&path) {
            Ok(contents) => match serde_json::from_str::<Self>(&contents) {
                Ok(settings) => settings,
                Err(error) => {
                    log::warn!("ignoring invalid {}: {error}", path.display());
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                log::warn!("could not read {}: {error}", path.display());
                Self::default()
            }
        };
        settings.sanitize();
        settings
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let mut settings = self.clone();
        settings.sanitize();
        write_json_atomic(&dir.join("settings.json"), &settings)
    }

    pub fn sanitize(&mut self) {
        if !self.volume.is_finite() {
            self.volume = default_volume();
        }
        self.volume = self.volume.clamp(MIN_VOLUME, MAX_VOLUME);
        for gain in &mut self.eq {
            if !gain.is_finite() {
                *gain = 0.0;
            }
            *gain = gain.clamp(-6.0, 6.0);
        }
    }
}

/// One saved playlist. `tracks` is ordered: the array order is the playlist
/// order, and restore reads the paths back in the order they are written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlaylistState {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tracks: Vec<PathBuf>,
    #[serde(default)]
    pub last_track: Option<PathBuf>,
    #[serde(default)]
    pub last_position_ms: u64,
}

/// `state.json`: every playlist in tab order and the index of the active one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    #[serde(default)]
    pub playlists: Vec<PlaylistState>,
    #[serde(default)]
    pub active: usize,
    /// The single-playlist fields from files written before playlist tabs
    /// existed. [`PlayerState::normalize`] folds them into a `Default` playlist;
    /// they are never written back.
    #[serde(default, skip_serializing)]
    pub tracks: Vec<PathBuf>,
    #[serde(default, skip_serializing)]
    pub last_track: Option<PathBuf>,
    #[serde(default, skip_serializing)]
    pub last_position_ms: u64,
}

impl PlayerState {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("state.json");
        let mut state = match fs::read_to_string(&path) {
            Ok(contents) => match serde_json::from_str::<Self>(&contents) {
                Ok(state) => state,
                Err(error) => {
                    log::warn!("ignoring invalid {}: {error}", path.display());
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                log::warn!("could not read {}: {error}", path.display());
                Self::default()
            }
        };
        state.normalize();
        state
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let mut state = self.clone();
        state.normalize();
        write_json_atomic(&dir.join("state.json"), &state)
    }

    /// Folds a pre-tab `state.json` into one `Default` playlist, guarantees at
    /// least one playlist, and keeps `active` inside the list.
    pub fn normalize(&mut self) {
        if self.playlists.is_empty() {
            self.playlists.push(PlaylistState {
                name: DEFAULT_PLAYLIST_NAME.to_string(),
                tracks: std::mem::take(&mut self.tracks),
                last_track: self.last_track.take(),
                last_position_ms: self.last_position_ms,
            });
        }
        self.tracks.clear();
        self.last_track = None;
        self.last_position_ms = 0;
        for playlist in &mut self.playlists {
            playlist.name = playlist.name.trim().to_string();
            if playlist.name.is_empty() {
                playlist.name = DEFAULT_PLAYLIST_NAME.to_string();
            }
        }
        self.active = self.active.min(self.playlists.len() - 1);
    }
}

/// Creates the config directory and both files with defaults when this is the
/// first launch. Existing files are left untouched.
pub fn ensure_first_run(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;

    let settings = dir.join("settings.json");
    if !settings.exists() {
        Settings::default().save(dir)?;
    }

    let state = dir.join("state.json");
    if !state.exists() {
        PlayerState::default().save(dir)?;
    }

    Ok(())
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path
        .parent()
        .with_context(|| format!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;

    let tmp = path.with_extension("json.tmp");
    {
        let mut file = File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        let json = serde_json::to_vec_pretty(value)?;
        file.write_all(&json)
            .with_context(|| format!("writing {}", tmp.display()))?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }

    fs::rename(&tmp, path)
        .with_context(|| format!("replacing {} with {}", path.display(), tmp.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("skald-settings-{name}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn defaults_are_written_on_first_run() {
        let dir = temp_dir("first-run");
        ensure_first_run(&dir).unwrap();
        assert!(dir.join("settings.json").is_file());
        assert!(dir.join("state.json").is_file());

        let settings_raw = fs::read_to_string(dir.join("settings.json")).unwrap();
        let settings: Settings = serde_json::from_str(&settings_raw).unwrap();
        assert_eq!(settings, Settings::default());
        let settings_lower = settings_raw.to_lowercase();
        assert!(!settings_lower.contains("playlist"));
        assert!(!settings_lower.contains("\"tracks\""));
        let state: PlayerState =
            serde_json::from_str(&fs::read_to_string(dir.join("state.json")).unwrap()).unwrap();
        assert_eq!(state.playlists.len(), 1);
        assert_eq!(state.playlists[0].name, DEFAULT_PLAYLIST_NAME);
        assert!(state.playlists[0].tracks.is_empty());
        assert_eq!(state.active, 0);
        assert_eq!(PlayerState::load(&dir), state);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_round_trip_and_clamp() {
        let dir = temp_dir("round-trip");
        let settings = Settings {
            window: Some(WindowState::new(10.0, 20.0, 1320.0, 768.0)),
            volume: 3.0,
            eq: [-9.0, -1.0, 0.0, 2.5, 8.0],
        };
        settings.save(&dir).unwrap();

        let loaded = Settings::load(&dir);
        assert_eq!(loaded.volume, 1.0);
        assert_eq!(loaded.eq, [-6.0, -1.0, 0.0, 2.5, 6.0]);
        assert_eq!(
            loaded.window,
            Some(WindowState::new(10.0, 20.0, 1320.0, 768.0))
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_accept_legacy_eq_key() {
        let dir = temp_dir("legacy");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("settings.json"),
            br#"{"volume": 0.5, "eq_gains": [1.0, 2.0, 3.0, 4.0, 5.0]}"#,
        )
        .unwrap();

        let settings = Settings::load(&dir);
        assert_eq!(settings.volume, 0.5);
        assert_eq!(settings.eq, [1.0, 2.0, 3.0, 4.0, 5.0]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_json_falls_back_to_defaults() {
        let dir = temp_dir("broken");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("settings.json"), b"{not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());

        fs::write(dir.join("state.json"), b"[1, 2, 3]").unwrap();
        let state = PlayerState::load(&dir);
        assert_eq!(state.playlists.len(), 1);
        assert_eq!(state.playlists[0].name, DEFAULT_PLAYLIST_NAME);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_round_trip() {
        let dir = temp_dir("state");
        let state = PlayerState {
            playlists: vec![
                PlaylistState {
                    name: "Default".to_string(),
                    tracks: vec![
                        PathBuf::from("/music/a.flac"),
                        PathBuf::from("/music/b.mp3"),
                    ],
                    last_track: Some(PathBuf::from("/music/a.flac")),
                    last_position_ms: 48_250,
                },
                PlaylistState {
                    name: "Road trip".to_string(),
                    tracks: vec![PathBuf::from("/music/c.wav")],
                    last_track: None,
                    last_position_ms: 0,
                },
            ],
            active: 1,
            ..Default::default()
        };
        state.save(&dir).unwrap();
        assert_eq!(PlayerState::load(&dir), state);

        let json = fs::read_to_string(dir.join("state.json")).unwrap();
        assert!(json.contains("\"last_position_ms\": 48250"));
        let saved: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(saved.get("playlists").is_some());
        assert!(saved.get("tracks").is_none());
        assert!(saved.get("last_track").is_none());
        assert_eq!(saved["playlists"][0]["tracks"][0], "/music/a.flac");
        assert_eq!(saved["active"], 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pre_tab_state_migrates_into_one_default_playlist() {
        let dir = temp_dir("legacy-state");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("state.json"),
            br#"{
                "tracks": ["/music/b.flac", "/music/a.flac"],
                "last_track": "/music/a.flac",
                "last_position_ms": 1500
            }"#,
        )
        .unwrap();

        let state = PlayerState::load(&dir);
        assert_eq!(state.playlists.len(), 1);
        assert_eq!(state.playlists[0].name, DEFAULT_PLAYLIST_NAME);
        assert_eq!(
            state.playlists[0].tracks,
            vec![
                PathBuf::from("/music/b.flac"),
                PathBuf::from("/music/a.flac")
            ]
        );
        assert_eq!(
            state.playlists[0].last_track,
            Some(PathBuf::from("/music/a.flac"))
        );
        assert_eq!(state.playlists[0].last_position_ms, 1500);
        assert_eq!(state.active, 0);

        // Saving writes the new shape only.
        state.save(&dir).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("state.json")).unwrap()).unwrap();
        assert!(saved.get("playlists").is_some());
        assert!(saved.get("active").is_some());
        assert!(saved.get("tracks").is_none());
        assert!(saved.get("last_track").is_none());
        assert!(saved.get("last_position_ms").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_clamps_the_active_tab_and_fills_blank_names() {
        let mut state = PlayerState {
            playlists: vec![
                PlaylistState {
                    name: "  ".to_string(),
                    ..Default::default()
                },
                PlaylistState {
                    name: "  Mix  ".to_string(),
                    ..Default::default()
                },
            ],
            active: 9,
            ..Default::default()
        };
        state.normalize();
        assert_eq!(state.active, 1);
        assert_eq!(state.playlists[0].name, DEFAULT_PLAYLIST_NAME);
        assert_eq!(state.playlists[1].name, "Mix");

        let mut empty = PlayerState::default();
        empty.normalize();
        assert_eq!(empty.playlists.len(), 1);
        assert_eq!(empty.active, 0);
    }

    #[test]
    fn empty_and_out_of_range_state_normalizes_to_a_usable_playlist_list() {
        let dir = temp_dir("normalize-empty");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("state.json"), br#"{"playlists": [], "active": 0}"#).unwrap();
        let empty = PlayerState::load(&dir);
        assert_eq!(empty.playlists.len(), 1);
        assert_eq!(empty.playlists[0].name, DEFAULT_PLAYLIST_NAME);
        assert!(empty.playlists[0].tracks.is_empty());
        assert_eq!(empty.active, 0);

        fs::write(
            dir.join("state.json"),
            br#"{
                "playlists": [
                    {"name": "Default", "tracks": ["/music/z.flac"]},
                    {"name": "Road", "tracks": []}
                ],
                "active": 7
            }"#,
        )
        .unwrap();
        let clamped = PlayerState::load(&dir);
        assert_eq!(clamped.playlists.len(), 2);
        assert!(clamped.active < clamped.playlists.len());
        assert!(
            clamped
                .playlists
                .iter()
                .all(|playlist| !playlist.name.trim().is_empty())
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_an_empty_playlist_list_round_trips_as_one_default() {
        let dir = temp_dir("save-empty");
        let emptied = PlayerState::default();
        emptied.save(&dir).unwrap();

        let loaded = PlayerState::load(&dir);
        assert_eq!(loaded.playlists.len(), 1);
        assert_eq!(loaded.playlists[0].name, DEFAULT_PLAYLIST_NAME);
        assert!(loaded.playlists[0].tracks.is_empty());
        assert_eq!(loaded.active, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let dir = temp_dir("atomic");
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
                tracks: vec![PathBuf::from("/music/c.mp3")],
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

        let _ = fs::remove_dir_all(&dir);
    }
}
