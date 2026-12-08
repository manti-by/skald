---
title: 'MNT-339: Playlist manager'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Implemented playlist management features using GPUI 0.2.2's drag-and-drop APIs, enabling file import, track reordering, and immediate state persistence, verified through unit and manual testing.
type: implementation
status: stable
session_id: ses_daf747e3dffe69k6aC5g6fv9vK
services: [app, track_list, INDEX, MORE, 2026-12-07-playlist-manager]
branch: mnt-339-playlist-manager
tickets: [MNT-339]
tags: [wiki, feature]
related: []
---

# MNT-339: Playlist manager

## TL;DR

Implemented playlist management features including drag-and-drop file import, track reordering, and immediate state persistence. Used GPUI 0.2.2's native drag-and-drop APIs for both external file drops and internal track reordering. All changes were verified through unit tests and manual testing.

## Overview

Added three key playlist management features:
1. Window-wide drag-and-drop file import
2. Track reordering via drag-and-drop
3. Immediate persistence of playlist state

The implementation leverages GPUI's native drag-and-drop support while maintaining the existing selection and playback behavior.

## Step 1 — Core App Changes

**File:** src/app.rs

Added core functionality for handling drag operations and immediate persistence:

```rust
pub struct RowDrag {
    pub index: usize,
    pub label: SharedString,
}

pub(crate) fn drop_rows(&mut self, dragged: usize, slot: usize, cx: &mut Context<Self>) {
    // Handles selection-aware reordering
}

fn reorder_order(order: &[usize], moving: &HashSet<usize>, slot: usize) -> Vec<usize> {
    // Pure permutation helper
}

fn save_state(&mut self) {
    // Immediate persistence
    self.persist_state();
    self.state_dirty = false;
}
```

Key changes:
- New `RowDrag` payload type for track reordering
- Selection-aware reordering logic in `drop_rows`
- Pure permutation helper `reorder_order`
- Immediate persistence via `save_state`

## Step 2 — Track List UI

**File:** src/ui/track_list.rs

Added drag sources and drop targets to the track list:

```rust
row = row.on_drag(
    RowDrag { index, label },
    |drag, _offset, _window, cx| cx.new(|_| RowDragPreview { .. })
);

.on_drag_move::<RowDrag>(cx.listener(|this, event: &DragMoveEvent<RowDrag>, _, cx| {
    // Update drop slot position
}))

.on_drop::<RowDrag>(cx.listener(|this, drag: &RowDrag, _, cx| {
    // Finalize drop
}))

fn drop_slot(y: f32, panel_top: f32, scroll: usize, count: usize) -> usize {
    // Convert screen position to playlist slot
}
```

## Step 3 — Documentation

**File:** wiki/docs/MORE.md

Added user-facing documentation covering:
- Drag-and-drop behavior
- File drop behavior
- Track reordering
- Immediate persistence

## Test Results

All implementation verification passed:
- `cargo fmt --check` clean
- `cargo clippy --all-targets -- -D warnings` clean (0 errors)
- All 49 existing tests plus new unit tests pass
- Manual smoke test confirms:
  - Window-wide file drops work
  - Track reordering with selection awareness
  - Immediate state.json updates
  - Visual feedback during operations

## Follow-ups

- None

## References

- External: https://linear.app/mnt/issue/MNT-339/playlist-manager
