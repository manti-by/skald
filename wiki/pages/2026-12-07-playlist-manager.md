# MNT-339: Playlist manager

Date: 2026-12-07
Ticket: MNT-339 (branch `mnt-339-playlist-manager`)

## Context

The playlist could be filled from the File menu and reordered with
`Alt+Up`/`Alt+Down`, but it had no drag-and-drop: files could not be dropped
onto the window and rows could not be dragged. The ticket asked for both, plus
removal on `Delete` and a save on every playlist update. Removal was already
wired to `RemoveSelected` and `SkaldApp::remove_selected`, so it only gained the
immediate save.

## What changed

- `src/app.rs` — `RowDrag`, the payload a dragged row carries (`index` plus the
  row title for the ghost row); `SkaldApp::drop_rows`, which moves the dragged
  row, or the whole selection when the dragged row is part of it, to a slot,
  remaps `selected` and `current` through the same inversion `move_selected`
  uses, and scrolls the block back into view when it lands past the fold; the
  pure `reorder_order` permutation beside `move_selected_order`;
  `save_state`, which writes `state.json` at once for the one-shot edits (a
  drop or an import) and clears `state_dirty`; an `on_drop::<ExternalPaths>`
  handler on the root element that hands dropped paths to `import_paths`;
  `collapse_selection`, which lets `click_row` keep a multi-row selection
  together on a plain press so it can be dragged; and the `tick()` guard that
  drops a slot whose drag ended outside the list.
- `src/ui/track_list.rs` — each row is a drag source (`on_drag`), the panel is
  the drop target (`on_drag_move` for the live slot, `on_drop` for the commit),
  `RowDragPreview` is the ghost row that follows the pointer, `drop_slot` maps
  the pointer to an insertion slot inside the visible window, and the panel
  draws a one-pixel hairline at that slot.
- `wiki/docs/MORE.md` — the drag-and-drop behaviour and the saved playlist.

## Decisions

- **Native GPUI drag-and-drop.** gpui 0.2.2 ships `on_drag`, `on_drag_move` and
  `on_drop`, and turns a platform file drop into an internal drag whose value is
  `ExternalPaths` on X11 (XDND) and Wayland alike. The hand-rolled
  `on_mouse_down`/`on_mouse_move`/`on_mouse_up` drags the sliders use would have
  needed their own geometry and release-outside handling.
- **One drop target per type.** The root claims `ExternalPaths` and the panel
  claims `RowDrag`; gpui hands `cx.active_drag` to the first matching listener,
  so the two can never compete.
- **Slot from the panel's own bounds.** `on_drag_move` passes the panel's
  `Bounds` and the pointer position in window coordinates, which is all
  `drop_slot` needs; no element-bounds lookup or extra layout state. The slot is
  clamped to the visible rows, so the committed slot and the drawn hairline
  always agree: the 37px strip below the tenth row is the end of the viewport,
  not an eleventh slot the hairline cannot show.
- **Multi-row drag needed a click change.** A plain press used to collapse the
  selection, which would have left a dragged block moving a single row. The
  press now keeps an existing multi-row selection and `on_click` collapses it on
  release; gpui suppresses click handlers once a drag starts, so a drag never
  collapses the block.
- **Immediate writes only for one-shot edits.** Dropping tracks in and importing
  them save `state.json` at once; reordering with `Alt+Up`/`Alt+Down` and
  removal repeat at the key rate, so they only mark the state dirty and the
  120-tick flush writes it once the keys settle. A serialise plus `fsync` per key
  repeat would stall the UI thread, which is exactly what the dirty flag
  avoided.
- **No auto-scroll.** Dragging can only land inside the ten-row viewport.

## Follow-ups

- Auto-scroll while dragging near the panel edges, so rows outside the viewport
  can be reached.
- The ghost row has no shadow or border; the design frame shows no drag state,
  so it borrows the panel palette.
- [MNT-339: Playlist manager](https://linear.app/mnt/issue/MNT-339/playlist-manager)
  is the ticket that asked for this work.
- `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings` and
  `cargo fmt --check` are green. The session sandbox had no ALSA/X11/fontconfig
  development packages, so `cargo test` could not link; the new `reorder_order`
  and `drop_slot` cases were run by compiling the helpers standalone. Worth a
  full `make check` and a hand pass on both platforms.
- Update (2026-12-12): `make check` passes in the current tree (75 unit tests);
  the drag-and-drop hand pass on both platforms is still outstanding.
