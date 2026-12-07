---
title: 'MNT-339: Playlist manager'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Implemented drag-and-drop playlist management in Skald using GPUI 0.2.2's native APIs, enabling window-wide file drops, track reordering with selection awareness, and immediate state persistence while maintaining all existing tests and zero-warning status.
type: implementation
status: stable
session_id: ses_daf840572ffewda9qWIsg0auXw
services: [app, track_list, INDEX, MORE, 2026-12-07-playlist-manager]
branch: mnt-339-playlist-manager
tickets: [MNT-339]
tags: [wiki, feature]
related: []
---

# MNT-339: Playlist manager

## TL;DR

Implemented drag-and-drop playlist management in Skald using GPUI 0.2.2's native APIs, enabling window-wide file drops, track reordering with selection awareness, and immediate state persistence. The solution integrates with existing selection and import systems while adding pure helper functions for permutation math and drop targeting. All 49 existing tests plus new unit tests pass, maintaining the project's zero-warning clippy/fmt status.

## Overview

This implementation adds three key behaviors:
1. Window-wide file/folder drops that append to playlist
2. Track row dragging that reorders the playlist
3. Immediate persistence of playlist changes to `state.json`

Key decisions:
- Used native GPUI drag APIs instead of custom mouse tracking
- Made file drops work anywhere in the window
- Preserved selection behavior during drag operations
- Added pure helper functions with isolated tests
- Persisted state immediately on playlist changes

## Step 1 — App core changes

**File:** src/app.rs

Added core drag handling infrastructure:
- `RowDrag` payload struct carrying track index and label
- `drop_rows` method handling reordering logic
- `reorder_order` pure helper for permutation math
- `save_state` for immediate persistence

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

## Step 2 — Track list UI

**File:** src/ui/track_list.rs

Added drag sources and drop targets:
- Row `on_drag` handlers with preview
- Panel `on_drag_move` and `on_drop` handlers
- Visual drop indicator
- `drop_slot` pure helper for position math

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
