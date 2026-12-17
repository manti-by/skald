---
title: 'MNT-347: Metadata editor'
generated: {by: demetra, at: '2026-12-17T00:00:00Z'}
description: The metadata editor subsystem was implemented, enabling users to edit ID3 and Vorbis tags via a right-click context menu, with fields for artist, title, album, year, track number, comment, genre, and cover art management, using the `lofty` crate for backend operations.
type: implementation
status: stable
session_id: ses_d7d1c1ff6ffe7MHYWIm1vW8t6Q
services: [AGENTS, Cargo, app, mod, tags, tags_tests, main, repo_tests, metadata_overlay, metadata_tests, row_menu, track_list, INDEX, MORE, 2026-12-17-metadata-editor]
branch: mnt-347-metadata-editor
tickets: [MNT-347]
tags: [wiki, feature]
related: []
---

# MNT-347: Metadata editor

## TL;DR
This session implemented a metadata editor that allows users to edit standard ID3 and Vorbis tags for tracks in a playlist. The editor is accessible via a right-click context menu on playlist rows and provides fields for artist, title, album, year, track number, comment, and genre, along with cover art management. The implementation uses the `lofty` crate for tag reading/writing and integrates with the existing UI framework.

## Overview
The metadata editor adds:
1. A right-click context menu on playlist rows with an "Edit Metadata" option
2. A modal editor form with fields for standard metadata tags
3. Cover art management (add/replace/delete)
4. Backend tag reading/writing via `lofty`

The editor reuses existing UI patterns for text input and modal overlays to maintain consistency with the rest of the application.

## Step 1 — Add right-click context menu

**File:** src/ui/row_menu.rs

Added a context menu component that appears on right-click of playlist rows. The menu contains a single "Edit Metadata" entry that opens the editor modal.

```rust
pub struct RowMenu {
    pub index: usize,
    pub position: Point<Pixels>,
}
```

The menu positions itself within window bounds to prevent clipping.

## Step 2 — Implement metadata editor modal

**File:** src/ui/metadata_overlay.rs

Created a modal overlay component with:
- Text fields for artist, title, album, year, track number, comment, and genre  
- Cover art preview and management buttons (add/replace/delete)
- Save/cancel controls

```rust
pub struct MetadataEditor {
    pub index: usize,
    pub fields: Metadata,
    pub focus: usize,
    pub loaded: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub cover: CoverEdit,
    pub preview: Option<Arc<RenderImage>>,
    pub has_cover: bool,
}
```

The editor reuses the existing key-listener pattern from the volume/position controls.

## Step 3 — Add tag reading/writing backend

**File:** src/library/tags.rs

Implemented tag operations using `lofty` crate:
- Reads ID3v2 tags for MP3/WAV and Vorbis comments for FLAC
- Writes tags via temp file + rename for atomicity
- Handles embedded cover art

```rust
pub struct Metadata {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub year: String,
    pub track: String,
    pub comment: String,
    pub genre: String,
}
```

## Step 4 — Add documentation and tests

Added:
- Wiki page documenting the feature
- Unit tests for tag reading/writing
- Integration tests verifying editor behavior
- Documentation in wiki/MORE.md

## Test Results
All unit and integration tests passed. The editor was verified to:
- Correctly read/write tags for MP3, WAV, and FLAC files
- Handle cover art operations
- Maintain atomicity via temp file + rename
- Integrate properly with the existing UI

## Follow-ups
- None

## References
- External: https://linear.app/mnt/issue/MNT-347/metadata-editor
