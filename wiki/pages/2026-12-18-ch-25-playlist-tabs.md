---
title: 'CH-25: Playlist tabs'
generated: {by: demetra, at: '2026-12-18T00:00:00Z'}
description: Implemented playlist tabs in Skald, enabling multiple playlists with individual track orders, names, and playback states, while maintaining persistence and legacy migration.
type: implementation
status: stable
session_id: ses_d7aa7319dffeJLLFcc5Au6VFQ2
services: [AGENTS, README, app, mod, tags_tests, repo_tests, metadata_tests, playlist_tabs, theme, INDEX, MORE, 2026-12-18-playlist-tabs]
branch: ch-25-playlist-tabs
tickets: [CH-25]
tags: [wiki, feature]
related: []
---

# CH-25: Playlist tabs

## TL;DR

Implemented playlist tabs in Skald, allowing multiple playlists with individual track orders, names, and playback states. The active playlist's tracks live in `SkaldApp`'s existing fields while inactive playlists are parked in a new `playlists` vector. Playlists persist in `state.json` with their saved order preserved through a new `library::read_tracks` function. The implementation includes tab reordering via drag, renaming via right-click menu, and a + button for new playlists.

## Overview

The change introduces multiple playlists while maintaining the existing single-playlist behavior for the active tab. Key components:

1. New `Playlist` struct holding parked playlist state
2. Tab strip UI with drag reordering and right-click rename
3. State persistence preserving playlist order
4. Migration from legacy single-playlist format

## Step 1 — Playlist storage model

**File:** src/app.rs:65-93

```rust
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Track>,
    pub selected: HashSet<usize>,
    pub current: Option<usize>,
    pub scroll: usize,
    pub position: f64,
}
```

The active playlist continues using `SkaldApp`'s direct fields while inactive playlists are stored in this struct. `park_active`/`load_active` methods swap between them.

## Step 2 — State persistence

**File:** src/settings/mod.rs

Playlists persist in `state.json` with a new schema:

```json
{
  "playlists": [
    {
      "name": "Default",
      "tracks": ["/path/to/track.flac"],
      "last_track": "/path/to/track.flac",
      "last_position_ms": 48250
    }
  ],
  "active": 0
}
```

Legacy single-playlist files are automatically migrated to this format.

## Step 3 — Ordered track restoration

**File:** src/library/mod.rs

Added `read_tracks` to restore playlists in saved order rather than alphabetically:

```rust
pub fn read_tracks(paths: &[PathBuf]) -> Vec<Track> {
    paths.iter().filter_map(|path| read_track(path)).collect()
}
```

## Step 4 — Tab strip UI

**File:** src/ui/playlist_tabs.rs

New module implementing:
- Fixed-width tabs with close buttons
- Drag reordering with visual drop indicator
- Right-click rename menu
- + button for new playlists

## Test Results

- Unit tests cover state migration, track ordering, and geometry
- Manual verification of:
  - Drag reordering persistence
  - Rename workflow
  - Playback state restoration
  - Legacy file migration
- All existing tests pass

## Follow-ups

- Tabs currently clip when too many exist (no scrolling)
- No keyboard controls for tab switching/reordering
- Playback stops on tab switch
- Import race condition possible when closing tabs

## References
- External: -
