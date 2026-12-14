# Slider thumb colour

Date: 2026-12-09
Ticket: none (design tweak requested in session)

## Context

The thumbs on the volume and position bars were drawn in `palette.text`
(opaque white, or near-black in the light palette). The bars themselves are
translucent grey (`palette.bar_fill`, alpha `0x66` dark and `0x33` light), so
the thumb read as a different object sitting on top of the bar rather than as
part of it. The request was for the thumbs to be a soft grey instead of pure
white or black: light grey on the dark palette, dark grey on the light one.

## What changed

- `src/ui/theme.rs` — `Palette` gains a `thumb` field: `0xC0C0C0` in `dark()`,
  `0x484848` in `light()`. The `slider_thumb_is_an_opaque_grey` test checks
  that both are opaque, neutral grey and never near white or black.
- `src/ui/now_playing.rs` — `slider_parts` paints the thumb `palette.thumb`.
  Both bars share that shape, so the volume and the position thumbs changed
  together.

## Decisions

- **A dedicated palette field, not `bar_fill`** — the bar fill is also used for
  the add-overlay buttons, where the light palette's near-black text needs a
  light surface. Reusing it for the thumb would have made those buttons dark.
- **The halo keeps `fade(palette.text, 0.18)`** — the halo marks hover, drag
  and keyboard focus, and a pale glow still reads as feedback over the blurred
  cover.

## Follow-ups

- The five EQ sliders in `src/ui/eq_overlay.rs` keep their own thumbs
  (`palette.eq_thumb`); they were outside this change.
- [CH-21: Slider UX](2026-12-07-slider-ux.md) described the thumb as
  `palette.text`; that page now points here.
