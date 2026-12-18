# CH-25: Playlist tabs

Date: 2026-12-18
Ticket: CH-25 (branch `ch-25-playlist-tabs`)

## Context

Skald had one playlist, so a second set of tracks meant throwing the first one
away. The ticket asked for playlist tabs above the track list: one `Default`
tab on first run, a close button on every tab, a right-click **Rename** entry
that opens a modal, a **+** button that adds an empty playlist, imports into
the active tab, and the playlists saved to disk. Moving a playlist means
rearranging the tabs.

## What changed

- [`src/library/mod.rs`](../../src/library/mod.rs) — `read_tracks`, which
  reads a saved playlist's paths in the order they were stored and skips files
  that fail to parse. `scan` stays the import path, so a folder import still
  sorts and appends.
- [`src/settings/mod.rs`](../../src/settings/mod.rs) — `DEFAULT_PLAYLIST_NAME`,
  `PlaylistState` (`name`, `tracks`, `last_track`, `last_position_ms`) and the
  new `PlayerState` shape: `playlists` plus `active`. The old flat `tracks` /
  `last_track` / `last_position_ms` fields are kept read-only and never
  serialised; `PlayerState::normalize` folds them into one `Default` playlist,
  fills a blank name, and clamps `active`. `load` and `save` both normalise.
- [`src/app.rs`](../../src/app.rs) — `Playlist`, `TabMenu` and
  `PlaylistRename`; `playlists`, `active`, `tab_menu`, `rename` and
  `tab_drop_slot` on `SkaldApp`. `park_active` / `load_active` swap the live
  `tracks`, `selected`, `current`, `scroll` and `position` fields into and out
  of `playlists[active]`, so every existing playlist, drag, playback and
  export method works on the active tab unchanged. `activate_playlist`,
  `add_playlist`, `close_playlist`, `move_playlist`, `rename_playlist`,
  `open_tab_menu` / `close_tab_menu`, `open_rename` / `close_rename` /
  `commit_rename` / `handle_rename_key`, `stop_playback`, and the pure
  `next_playlist_name` and `reorder_playlists` helpers. `startup` and
  `finish_restore` restore every playlist in saved order; `persist_state`
  writes every tab; `import_paths` and `save_metadata` route their background
  result back to the playlist they started on; `close_overlay`,
  `shortcuts_blocked`, the root key listener and `render` cover the tab menu,
  the rename modal and the tab strip; `tick` clears a tab drop slot whose drag
  ended outside the strip.
- [`src/ui/playlist_tabs.rs`](../../src/ui/playlist_tabs.rs) — the tab strip
  (fixed-width tabs, close button, **+** button, drag reorder with a hairline),
  the right-click menu with its single **Rename** entry, the rename modal, the
  `TabDrag` payload and the pure `tab_slot`.
- [`src/ui/theme.rs`](../../src/ui/theme.rs) — `TABS_HEIGHT`, `TABS_GAP`,
  `TAB_WIDTH` and `TAB_CLOSE_SIZE`; `PANEL_HEIGHT` drops from 444 to 412 so
  the tab strip takes the panel's spare strip and the now-playing row below
  keeps its place.
- [`src/ui/mod.rs`](../../src/ui/mod.rs) — registers `playlist_tabs`.
- [`AGENTS.md`](../../AGENTS.md), [`README.md`](../../README.md) and
  [`wiki/docs/MORE.md`](../docs/MORE.md) — the `src/ui/` module list, the
  state description, the "no playlist tabs" line in the README, a "Playlist
  tabs" section, two shortcut-table rows and the new `state.json` sample.

## Decisions

- **Live fields stay, playlists are parked.** The active tab's rows live in
  `SkaldApp`'s own fields; `playlists[active]` holds only its name until
  `park_active` runs. Everything in `src/ui/track_list.rs`, `now_playing.rs`,
  `row_menu.rs` and `metadata_overlay.rs` reads the active playlist as before.
- **Playlists persist in `state.json`.** `settings.json` stays window, volume
  and EQ; `AGENTS.md` and `MORE.md` already give the playlist to `state.json`.
- **Order is the array order, and restore keeps it.** `PlaylistState::tracks`
  is an ordered list with no separate order field; restore reads it in order
  through `library::read_tracks`. That replaces the old restore, which
  re-sorted the saved paths alphabetically through `scan`.
- **Playback stops on a tab switch.** One `Player` exists, so switching tabs
  stops it and restores the target tab's remembered track and position,
  paused — the same rule startup follows.
- **The strip never empties.** Closing the last playlist leaves a fresh empty
  `Default` tab. A tab's close button deletes that tab's playlist, and
  playback stops only when the closed tab was the active one.
- **Reordering is a tab drag, not a menu entry.** The ticket fixes the
  right-click menu at one **Rename** entry, so moving uses the same GPUI drag
  API the rows use. Fixed-width tabs make the drop slot a pure function of the
  pointer's x, like `drop_slot`.
- **Tabs clip instead of scrolling.** gpui 0.2.2 has no scrollable overflow
  (`overflow_hidden`, `overflow_x_hidden`, `overflow_y_hidden` only), so a
  fixed-width strip clips at the right edge and the **+** button sits outside
  the clipped area.
- **Text entry reuses the metadata editor's key listener.** The rename modal
  types through `apply_text_key` and blocks playlist shortcuts with
  `shortcuts_blocked`, so no binding is added — `bind_keys` still has 15
  entries.

## Follow-ups

- More tabs than fit in the strip are cut off; a scrollable or shrinkable
  strip would reach them.
- No keyboard way to switch or reorder tabs, and no shortcut for rename.
- Switching tabs stops playback rather than letting the playing tab continue.
- A tab closed while an import or tag save is in flight can shift the target
  index; the import is dropped with a warning when that playlist no longer
  exists, otherwise the result lands on the tab that now holds that index.

## Verification

- The pure helpers are covered by unit tests: `read_tracks` order and skip in
  `src/library/mod.rs`, the `state.json` schema, legacy migration and active
  clamp in `src/settings/mod.rs`, `next_playlist_name` and `reorder_playlists`
  in `src/app.rs`, `tab_slot` in `src/ui/playlist_tabs.rs`, and the geometry
  check in `src/ui/theme.rs`.
- `src/repo_tests.rs` checks the CH-25 page is indexed and that `MORE.md`
  documents the tabs while `README.md` does not restate them.
- The drag reorder, rename modal, tab strip at 1320×768 and a restart that
  keeps a reordered playlist are a hand pass on both platforms.
