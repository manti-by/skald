---
title: 'CH-20: Save a playlist'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: 'Implemented two File menu commands for exporting playlists: one saves as a portable M3U file with bare filenames, and the other copies audio files with collision-safe naming, both running asynchronously with proper error handling and user feedback.'
type: implementation
status: stable
session_id: ses_dae2a993dffeSb7saLB65CBWPs
services: [AGENTS, README, actions, app, export, mod, main, INDEX, MORE, 2026-12-07-save-a-playlist]
branch: ch-20-save-a-playlist
tickets: [CH-20]
tags: [wiki, feature]
related: []
---

# CH-20: Save a playlist

## TL;DR

Implemented two File menu commands for exporting the playlist: one saves it as a portable M3U file with bare filenames, the other copies the playlist's audio files to a chosen folder. Both operations run asynchronously, report failures through native dialogs, and never overwrite existing files. The implementation includes comprehensive tests and documentation.

## Overview

Added playlist export functionality with two distinct operations:
1. M3U file export with portable relative paths
2. Audio file copying with collision-safe naming

Key implementation points:
- New `src/library/export.rs` module handles core logic
- Menu entries added in `src/main.rs` and wired through `src/actions.rs`
- Asynchronous execution via GPUI's background executor
- Comprehensive error handling and user feedback

## Step 1 — M3U Export Implementation

**File:** src/library/export.rs

The M3U export generates an extended format playlist with:
- `#EXTM3U` header
- `#EXTINF` entries with duration and artist-title info
- Portable filenames only (no paths)

```rust
//! Exporting the playlist: a portable M3U file and a copy of the audio files.
//!
//! The M3U lists file names only, never paths, so it plays when the audio sits
//! in the same folder as the playlist.
```

The export uses atomic write via temp file + rename for safety.

## Step 2 — File Copy Implementation

**File:** src/library/export.rs

File copying features:
- Never overwrites existing files
- Uses `create_new` for atomic name claiming
- Automatically increments names (`file (2).ext`) on conflicts
- Reports skipped files

```rust
/// What a copy did: files written, and files skipped because the source was
/// missing or unreadable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CopyReport {
    pub copied: usize,
    pub skipped: usize,
}
```

## Step 3 — UI Integration

**File:** src/app.rs

Added two new methods:
- `export_playlist`: Shows save dialog prefilled with "playlist.m3u"
- `copy_playlist_files`: Shows folder picker dialog

Both:
- Validate playlist isn't empty
- Run operations on background executor
- Show appropriate success/failure dialogs

```rust
pub(crate) fn export_playlist(&mut self, cx: &mut Context<Self>) {
    if self.tracks.is_empty() {
        show_notice(
            rfd::MessageLevel::Info,
            "Nothing to export",
            "The playlist is empty. Add a folder or some files first.".to_string(),
            cx,
        );
        return;
    }
    // ... async execution logic
}
```

## Step 4 — Menu Wiring

**File:** src/main.rs

Added two new menu items under File:
- "Export Playlist as M3U…"
- "Copy Playlist Files to Folder…"

```rust
items: vec![
    MenuItem::action("Add Folder…", AddFolder),
    MenuItem::action("Add Files…", AddFiles),
    MenuItem::separator(),
    MenuItem::action("Export Playlist as M3U…", ExportPlaylist),
    MenuItem::action("Copy Playlist Files to Folder…", CopyPlaylistFiles),
],
```

## Test Results

- All new functionality is covered by unit tests in `export.rs`
- Tests verify:
  - M3U format generation
  - File copying with name collision handling
  - Error cases (missing files)
- CI checks (`cargo fmt`, `cargo clippy`) pass
- Manual testing confirms:
  - Dialogs appear correctly
  - Operations complete as expected
  - Error cases are properly reported

## Follow-ups

- Add progress indicator for long copy operations
- Make re-exports idempotent by comparing content
- Handle filename collisions in M3U when copying duplicate-named files
- Consider adding keyboard shortcuts

## References
- External: -
- Related: None
