---
title: 'MNT-339: Playlist manager'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Implemented drag-and-drop playlist management in Skald using GPUI 0.2.2, enabling window-wide file drops, track reordering, and immediate state persistence while integrating with existing selection and import systems.
type: implementation
status: stable
session_id: ses_daf8986a0ffeL2AdzEbuRmZ7w6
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

This implementation adds drag-and-drop playlist management with three key behaviors:
1. Window-wide file/folder drops that append to playlist
2. Track row dragging that reorders the playlist
3. Immediate persistence of playlist changes to `state.json`

The solution leverages GPUI's built-in drag events and integrates with Skald's existing selection and import systems.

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
- Immediate persistence
- Selection behavior during drags

## Test Results

- All 14 existing tests pass plus 8 new pure helper tests
- Manual verification:
  - File/folder drops append to playlist
  - Row dragging reorders tracks
  - Selection moves with dragged row when selected
  - `state.json` updates immediately after changes
  - Delete key removes selected tracks

## Follow-ups

- None

## References
- External: https://linear.app/mnt/issue/MNT-339/playlist-manager
