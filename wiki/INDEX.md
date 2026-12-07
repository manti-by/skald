# Skald Wiki

Session knowledge base for the Skald project — one Markdown page per debugging
chase, investigation, code review, or set of changes. See [README.md](README.md)
for conventions and [TEMPLATE.md](TEMPLATE.md) for the page template.

## Pages

_Newest first._

- [CH-21: Sliders UX](pages/2026-12-07-ch-21-sliders-ux.md) — Implementation of CH-21: Sliders UX (2026-12-07)
- [CH-21: Slider UX for volume and position](pages/2026-12-07-slider-ux.md) —
  rebuilt both sliders around a 32px hit container, opaque thumb, hover halo,
  live value chip, window-level drag, keyboard steps and editable values
  (2026-12-07)
- [MNT-242: Skald follow-ups — reordering and progress knobs](pages/2026-11-09-reordering-and-knobs.md)
  — round bar knobs sized from the bar height, and `Alt+Up` / `Alt+Down` row
  reordering (2026-11-09)
- [MNT-242: Skald player](pages/2026-10-28-skald-player.md) — built the player
  from the MNT-242 wireframes: GPUI shell, playlist, audio engine, cover theme,
  spectrogram, EQ and persisted state (2026-10-28)

## By topic

- **Audio** — decoder, cpal output, biquad EQ, spectrum tap.
- **UI** — design-frame geometry, theme derivation, overlays, sliders.
- **Release** — CI, release assets, install script.