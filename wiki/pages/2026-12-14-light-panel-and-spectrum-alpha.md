# Light track-list panel and translucent spectrogram

Date: 2026-12-14
Ticket: none (session asks)

## Context

Two visual tweaks after the grey-capped backdrop landed: the track-list panel
still read as a white sheet in the light theme, and the spectrogram sat on
opaque black with no hint of the cover behind it.

## What changed

- `src/ui/theme.rs` — `light().panel` goes from `0xFFFFFF8C` (white at 55%) to
  `0xDEDEDE80` (neutral `#DEDEDE` at 50%). Over the 93–128 capped backdrop it
  composites around 150–160 instead of ~180. Test:
  `the_light_track_panel_is_not_white`.
- `src/ui/shell.rs` — `spectrum_raster` is split out of `spectrum_bitmap`, and
  every pixel is written with `SPECTRUM_ALPHA` (`0xF8`, 248/255, about 3%
  transparent). Test: `spectrogram_background_is_slightly_transparent`.
- `src/ui/sidebar.rs` — the wrapper around the spectrogram loses its opaque
  black background; the empty-state box uses `gpui::rgba(0x000000F8)` instead.

## Decisions

- **Transparency on the raster, not the container** — the spectrum image fills
  the whole 350×197 box, so lowering only the container's background would be
  hidden behind an opaque image. The raster itself carries the alpha.
- **Grey tone and lower alpha together** — dropping only the alpha left pure
  white showing; moving to `#DEDEDE` at 50% keeps the panel a soft card over the
  capped backdrop while the dark text still reads.
- **GPUI blends in linear space** — 3% of a ~117 backdrop lands at 8/255 in the
  screenshot, not 3/255, which is the expected result.

## Follow-ups

None.

## Verification

`make check` passes: `cargo fmt --check`, clippy with `-D warnings`, and 81
unit tests. Window screenshots in the light theme: the track-list panel sampled
154/255 (was 179), and the spectrogram background sampled 8/255 over the
backdrop.
