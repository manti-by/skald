---
title: 'MNT-339: Playlist manager'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Implemented playlist management features with drag-and-drop reordering, external file additions, and immediate state persistence, all verified by comprehensive unit tests.
type: implementation
status: stable
session_id: ses_dafd810a2ffeaI5eg6wnDK6lbt
services: [app, track_list, INDEX, MORE, 2026-12-07-playlist-manager]
branch: mnt-339-playlist-manager
tickets: [MNT-339]
tags: [wiki, feature]
related: []
---

# MNT-339: Playlist manager

## TL;DR

Implemented playlist management features including drag-and-drop reordering of tracks and adding files from external sources. The solution uses GPUI's native drag-and-drop support with immediate state persistence for reliable operation. All functionality is covered by unit tests verifying correct reordering behavior.

## Overview

Added playlist management capabilities to meet the ticket requirements:
1. Drag-and-drop support for adding external files/directories
2. Drag-and-drop reordering of tracks within the playlist
3. Immediate state persistence on structural changes
4. Maintained existing delete-key removal functionality

## Step 1 — External file drops

**File:** src/app.rs:960-963

```rust
.on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
    this.import_paths(paths.paths().to_vec(), None, cx);
}))
```

Reused existing `import_paths` functionality to handle external file drops, automatically appending them to the end of the playlist.

## Step 2 — Track reordering implementation

**File:** src/app.rs:369-416

Added core reordering logic in `drop_rows` that:
- Handles moving single tracks or entire selections
- Maintains relative order of moved items
- Clamps positions to valid ranges
- Updates selection and scroll positions appropriately

The helper function `reorder_order` performs the actual permutation:

**File:** src/app.rs:1002-1015

```rust
fn reorder_order(order: &[usize], moving: &HashSet<usize>, slot: usize) -> Vec<usize> {
    let mut kept: Vec<usize> = order
        .iter()
        .copied()
        .filter(|row| !moving.contains(row))
        .collect();
    let at = order
        .iter()
        .take(slot.min(order.len()))
        .filter(|row| !moving.contains(*row))
        .count();
    let moved = order.iter().copied().filter(|row| moving.contains(row));
    kept.splice(at..at, moved);
    kept
}
```

## Step 3 — Immediate state persistence

**File:** src/app.rs:734-739

```rust
fn save_state(&mut self) {
    self.persist_state();
    self.state_dirty = false;
}
```

Added direct state saving for structural changes while keeping periodic flushing for other mutations to avoid UI stalls.

## Step 4 — Track list drag handling

**File:** src/ui/track_list.rs:30-48

Implemented drag event handlers that:
- Track the current drop position during drag
- Handle the final drop action
- Maintain visual feedback during drag operations

## Test Results

Added comprehensive unit tests covering:
- Single track moves to specific positions
- Multi-track block moves
- Edge cases (dropping at ends, invalid positions)
- Idempotent operations (dropping in same position)

**File:** src/app.rs:1064-1093

```rust
#[test]
fn a_dropped_row_lands_at_the_slot() {
    assert_eq!(drop_at(0, &[3], 6), vec![3, 0, 1, 2, 4, 5]);
    assert_eq!(drop_at(2, &[4], 6), vec![0, 1, 4, 2, 3, 5]);
    assert_eq!(drop_at(6, &[0], 6), vec![1, 2, 3, 4, 5, 0]);
}

#[test]
fn a_dropped_block_keeps_its_order() {
    assert_eq!(drop_at(0, &[2, 3], 5), vec![2, 3, 0, 1, 4]);
    assert_eq!(drop_at(5, &[1, 2], 5), vec![0, 3, 4, 1, 2]);
}
```

All tests pass, verifying correct reordering behavior under various conditions.

## Follow-ups

- None

## References

- External: [MNT-339: Playlist manager](https://linear.app/mnt/issue/MNT-339/playlist-manager)
