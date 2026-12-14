# Backdrop brightness cap and Select All

Date: 2026-12-12
Ticket: none (session asks)

## Context

Two UI asks landed in one session: a white or very bright cover made the
blurred backdrop just as bright, and there was no way to select every row in
the playlist so it could be removed at once. (The soft grey slider thumbs
were the earlier change in [Slider thumb colour](2026-12-09-slider-thumb-colour.md).)

## What changed

- `src/library/mod.rs` — `background_bitmap` now takes the palette wash and
  composites it into the blurred bitmap *before* capping brightness
  (`wash_over` then `cap_luminance`). The cap is one exposure factor derived
  from the brightest pixel, so the whole backdrop dims together: white becomes
  mid grey, shading and hue survive, and a dark cover under the dark wash stays
  under the cap and is left untouched. Tests: `background_brightness_is_capped`,
  `the_cap_dims_instead_of_flattening`, `background_cap_keeps_the_cover_hue`,
  `a_dark_cover_is_left_alone`.
- `src/ui/theme.rs` — `wash_rgba` turns a palette colour into the 8-bit RGBA
  `background_bitmap` expects; `the_wash_survives_the_trip_through_bytes` pins
  both tints. `Palette` also gains `backdrop_muted`, the secondary text drawn
  straight on the backdrop: `#888888` on the dark palette, `#2A2A2A` on the
  light one. `backdrop_text_contrasts_with_the_capped_backdrop` keeps it
  readable against the cap.
- `src/ui/now_playing.rs` — the quality line under the title, the volume
  percentage and the elapsed/total labels use `backdrop_muted` instead of
  `muted`; everything drawn on a panel keeps `muted`.
- `src/ui/shell.rs` — `backdrop` no longer paints `palette.overlay` over a cover
  bitmap, because the wash is already baked into it. The no-cover placeholder
  keeps its gradient and overlay.
- `src/app.rs` — `load_cover` builds the backdrop with
  `wash_rgba(palette_for(Some(cover.luminance)).overlay)`.
- `src/actions.rs` — new `SelectAll` action bound to `MOD+A`; the binding test
  now expects 15 shortcuts.
- `src/app.rs` — `select_all` fills the selection with every row index and
  clears `pending_collapse`; the root action handler skips it while a slider
  value is being typed.
- `src/main.rs` — “Select All” entry in the Playback menu.
- `wiki/docs/MORE.md` — the shortcut is in the table (`Cmd+A` / `Ctrl+A`).

## Decisions

- **The wash is part of the bitmap, not an extra layer** — capping the cover
  before the UI drew its tint could not work: the light palette's `#F7F7F7` at
  72% lifts even a grey bitmap to roughly 213/255. Baking the wash in lets the
  cap see the pixels the user actually sees.
- **Capping the wash made the backdrop mid grey, so panel text colours no
  longer work on it** — the light palette's `muted` (#6E6E6E) sits on a ~93 grey
  backdrop and disappears; that is why the quality line went missing. Text drawn
  on the backdrop gets its own colour instead of sharing the panel's.
- **Dim by exposure, not per pixel** — clamping each bright pixel to the cap
  flattened a washed white cover into one uniform grey rectangle. One factor
  keeps the relative shading, so the cover still reads as a picture.
- **The dark palette is untouched by the cap** — its wash tops out around
  86/255, below mid grey, so a cover that selects the dark theme keeps exactly
  the colour it always had.
- **Cap by perceived luma, not by the brightest channel** — luma is what makes
  a cover feel bright, and scaling all channels by the same factor preserves
  hue instead of shifting colours toward grey.
- **`MOD+A` follows the existing convention** — `Cmd+A` on macOS, `Ctrl+A`
  elsewhere, the same rule as every other shortcut in `actions.rs`.

## Follow-ups

- The 350px album-art tile in the sidebar still shows the cover unfiltered; the
  cap covers the backdrop only.
- Update (2026-12-14): the light `panel` is no longer 55% white; it is now
  `#DEDEDE` at 50% ([Light track-list panel and translucent spectrogram](2026-12-14-light-panel-and-spectrum-alpha.md)).

## Verification

`make check` passes: `cargo fmt --check`, clippy with `-D warnings`, and 79
unit tests. The light theme was checked in a window screenshot against a white
cover: the quality line, volume percentage and time labels all read on the
capped backdrop.
