---
title: 'MNT-339: Playlist manager'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Implemented playlist management in Skald using GPUI 0.2.2's drag-and-drop API, adding window-wide file drops, track reordering with selection awareness, and immediate state persistence.
type: implementation
status: stable
session_id: ses_dafa9a538ffeukY0YNdwBYofxg
services: [app, track_list, INDEX, MORE, 2026-12-07-playlist-manager]
branch: mnt-339-playlist-manager
tickets: [MNT-339]
tags: [wiki, feature]
related: []
---

# MNT-339: Playlist manager

## TL;DR

Implemented playlist management features in Skald using GPUI 0.2.2's native drag-and-drop API. Added window-wide file drops, track reordering via row dragging, and immediate state persistence. The changes reuse existing selection and import logic while adding pure helper functions for reordering and drop targeting.

## Overview

The implementation adds:
1. Window-wide file drop handling that appends to playlist
2. Track row dragging with selection awareness
3. Immediate persistence of playlist changes
4. Visual feedback during drag operations

Key decisions:
- Used native GPUI drag APIs instead of custom mouse tracking
- Made file drops work anywhere in the window
- Preserved selection behavior during drag operations
- Added pure helper functions with isolated tests
- Persisted state immediately on playlist changes

## Step 1 — App core changes

**File:** src/app.rs

Added core drag-and-drop infrastructure:
- `RowDrag` payload type carrying index and label
- `drop_slot` tracking for visual feedback
- `drop_rows` method handling reordering logic
- `reorder_order` pure helper for permutation math
- Immediate state persistence via `save_state`

```rust
pub struct RowDrag {
    pub index: usize,
    pub label: SharedString,
}

pub(crate) fn drop_rows(&mut self, dragged: usize, slot: usize, cx: &mut Context<Self>) {
    // Handles selection-aware reordering
    // and immediate state persistence
}

fn reorder_order(order: &[usize], moving: &HashSet<usize>, slot: usize) -> Vec<usize> {
    // Pure permutation helper
}
```

## Step 2 — Track list UI

**File:** src/ui/track_list.rs

Implemented drag sources and drop targets:
- Added `on_drag` to track rows
- Created `RowDragPreview` for visual feedback
- Added `on_drag_move` and `on_drop` handlers
- Implemented drop slot calculation
- Added insertion indicator rendering

```rust
.on_drag(RowDrag { index, label }, |drag, _offset, _window, cx| {
    cx.new(|_| RowDragPreview { ... })
})

.on_drag_move::<RowDrag>(cx.listener(|this, event: &DragMoveEvent<RowDrag>, _, cx| {
    // Update drop slot position
}))
```

## Step 3 — Documentation updates

**File:** wiki/docs/MORE.md

Added user-facing documentation covering:
- File drop behavior
- Track reordering
- Immediate persistence
- Selection behavior during drags

**File:** wiki/INDEX.md
Updated index to include new session page.

## Test Results

- All 49 existing tests pass
- New `reorder_order` and `drop_slot` tests pass
- Manual verification of:
  - File drops append to playlist
  - Row dragging maintains selection
  - State persists immediately
  - Visual feedback works as expected

## Follow-ups

- No auto-scroll during drag operations (limited to visible viewport)
- ALSA/X11/fontconfig dev packages needed for full test suite

## References
- External: https://linear.app/mnt/issue/MNT-339/playlist-manager
