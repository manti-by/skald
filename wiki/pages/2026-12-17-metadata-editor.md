# MNT-347: Metadata editor

Date: 2026-12-17
Ticket: MNT-347 (branch `mnt-347-metadata-editor`)

## Context

The playlist could read tags but never change them: there was no way to fix a
mistyped artist, fill in a missing album or attach cover art. The ticket asked
for a right-click menu on a playlist row with one entry, **Edit Metadata**, that
opens a form for the standard tags and the embedded cover.

Symphonia, which already reads tags for the playlist rows, is read-only, so the
editor writes through `lofty` — ID3v2 for MP3 and WAV, Vorbis comments for FLAC,
pictures in both.

## What changed

- `Cargo.toml`, `Cargo.lock` — added `lofty = "0.26"`; the lockfile is refreshed
  because CI builds with `--locked`.
- `src/library/tags.rs` — `Metadata` (the seven fields), `CoverEdit`
  (`Keep` / `Set` / `Remove`), `Snapshot` and `read` / `write`. `read` takes the
  primary tag, falls back to `first_tag`, joins an ID3v2 `TrackNumber` and
  `TrackTotal` back into `3/12` and picks the front cover else the first
  picture. `write` copies the track to `.{stem}.skald-tmp.{ext}`, edits the
  copy and renames it over the track; a cleared field calls `remove_key`, the
  date is written as `RecordingDate` with any `Year` item dropped, `3/12` is
  split into number and total, and `Set` refuses anything but JPEG and PNG
  before clearing the old pictures.
- `src/app.rs` — `RowMenu` and `MetadataEditor`, the `row_menu` and `editor`
  state and the `open_row_menu`, `close_row_menu`, `open_metadata_editor`,
  `set_editor_focus`, `pick_cover`, `remove_cover`, `save_metadata`,
  `close_editor` and `cancel_metadata` methods. `close_overlay` now also closes
  the menu and the editor, `shortcuts_blocked` covers both, and the six file,
  equalizer and About actions step aside while either is open. Saving replaces
  the row with a fresh `library::read_track` and reloads the cover when the
  edited row is the current track.
- `src/ui/row_menu.rs` — the popup card, clamped inside the window at the
  pointer, with a click-away catcher and one **Edit Metadata** entry.
- `src/ui/metadata_overlay.rs` — the modal form: seven fields, the cover
  preview and **Add…** / **Replace…** / **Delete**, **Save** and **Cancel**, an
  error line, and `apply_text_key` / `field_value` / `field_value_mut` with
  `FIELD_LABELS` and `FIELD_EDIT_MAX`.
- `src/ui/track_list.rs` — a right-button `on_mouse_down` on each row opens the
  popup for that row without changing the selection.
- `wiki/docs/MORE.md` — an "Editing metadata" section and two shortcut rows.
- `AGENTS.md` — the new modules in the `src/ui/` and `src/library/` lines.

## Decisions

- **lofty for both directions.** One crate reads and writes ID3v2, Vorbis
  comments and pictures for all three extensions Skald advertises, and its
  `primary_tag_type()` is `Id3v2` for MP3/WAV and `VorbisComments` for FLAC, so
  one code path covers them. Symphonia stays the reader for the playlist rows.
- **Primary tag only.** An edit writes into `primary_tag_mut()`, inserting
  `Tag::new(primary_tag_type())` when the file has no tag, which is the flow
  lofty's own `tag_writer` example uses. Reading falls back to `first_tag()` so
  a WAV carrying only a RIFF INFO list still shows its values.
- **Temp copy plus rename.** The edit is built on a sibling copy with the
  original extension and renamed over the track, matching the atomic-write rule
  in `AGENTS.md`. A decoder that already has the file open keeps reading the
  old inode, so saving the playing track does not break playback, and a failed
  save removes the copy and leaves the track alone.
- **Number and date fields are text.** `3/12` becomes `TrackNumber` and
  `TrackTotal` because ID3v2 parses each as a number and silently drops a
  slash-containing `TrackNumber`; on the way back in the pair is joined again.
  The date is written to `RecordingDate` and any `Year` item is removed so a
  stale value cannot shadow it.
- **One cover slot.** Add and Replace clear every embedded picture and push the
  new one as `CoverFront`; Delete clears them all. Only JPEG and PNG are
  accepted, matching the reader and the file picker.
- **Typed fields, not a GPUI input.** Text entry reuses the key-listener pattern
  the volume and position fields use: GPUI resolves key bindings before key
  listeners, so the popup and the modal block the playlist shortcuts
  (`shortcuts_blocked`) and `on_key_down` routes to `handle_editor_key`. No new
  action or key binding was added, so `bind_keys` still lists 15 bindings.
- **Click outside does not close the editor.** Unlike the equalizer and About,
  the form holds unsaved typing; the scrim swallows the click and Cancel, the
  close dot or `Esc` are the ways out.

## Follow-ups

- A WAV that carries only a RIFF INFO list is read from it but gets a new
  ID3v2 tag on save, so a stale RIFF copy can remain in the file.
- Fields support append, backspace and `Tab` only — no caret movement,
  selection, paste or IME. A follow-up could move the form to
  `EntityInputHandler`.
- A track number typed without a total drops the old `TrackTotal`, because the
  form shows one `n/total` field.

## Verification

- `cargo check` is green, with a stub `alsa.pc` because the session sandbox
  has no ALSA development package.
- The tag layer was exercised in a scratch crate outside the repository: a
  WAV and a FLAC round trip all seven fields and the cover, `Keep` and `Remove`
  behave, GIF/BMP/WebP/garbage covers are refused, a read-only file and a
  read-only directory fail without touching the track or leaving a temp copy,
  and an open read handle keeps reading the old file after a save.
- `make check` and the new `src/library/tags_tests.rs`, `src/ui/metadata_tests.rs`
  and `src/repo_tests.rs` cases come from the tests agent; run them on both
  platforms before merging.
