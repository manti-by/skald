---
title: 'CH-21: Sliders UX'
generated: {by: demetra, at: '2026-12-07T00:00:00Z'}
description: Rebuilt the volume and seek sliders in `src/ui/now_playing.rs` with a modern UX including 32px hit areas, opaque thumbs, hover feedback, live value display, keyboard navigation, and editable fields while moving drag tracking to window-level listeners.
type: implementation
status: stable
session_id: ses_dae43b936ffeXvbgXWhKIwqGMl
services: [app, now_playing, theme, INDEX, MORE, 2026-12-07-slider-ux]
branch: ch-21-sliders-ux
tickets: [CH-21]
tags: [wiki, feature]
related: []
---

# CH-21: Sliders UX

## TL;DR

Rebuilt the volume and seek sliders in `src/ui/now_playing.rs` to follow modern UX principles while working within GPUI 0.2.2's constraints. The new design features a 32px hit area, opaque thumb, hover halo, live value display, keyboard navigation, and editable number fields. The implementation shares a common slider component shape and moves drag tracking to window-level listeners.

## Overview

The previous slider implementation had several UX issues:
- 6px hit targets that broke drag operations when cursor left the bar
- Translucent thumb handles (alpha 0x55)
- No hover feedback or live value display
- No keyboard control or precise number input

The new implementation addresses these while adapting web-based UX rules to GPUI's capabilities.

## Step 1 — Shared slider component

**File:** src/ui/now_playing.rs

Created a shared `slider_parts` component with:
- 32px tall invisible hit container (`HIT_HEIGHT = 32.0`)
- 6px visible track (`TRACK_HEIGHT = 6.0`)
- Opaque 16px thumb (`THUMB_SIZE = 16.0`) using `palette.text`
- Hover halo with `fade(palette.text, 0.18)`
- Value chip positioned `TOOLTIP_GAP = 14.0` above thumb

```rust
pub(crate) fn slider_parts(
    fraction: f32,
    active: bool,
    label: impl Into<SharedString>,
    palette: &Palette,
) -> impl Render {
    // Implementation details...
}
```

## Step 2 — Window-level drag tracking

**File:** src/app.rs

Moved drag handling to window-level listeners to prevent drag breaks:
- Root view binds `on_mouse_move`, `on_mouse_up`, `capture_any_mouse_down`
- `begin_slider_drag` combines click-to-jump and drag start
- `drag_slider_to` follows cursor anywhere in window
- `end_slider_drag` handles cleanup

```rust
pub(crate) fn begin_slider_drag(
    &mut self,
    slider: Slider,
    x: Pixels,
    window: &Window,
    cx: &mut Context<Self>,
) {
    self.commit_slider_edit(cx);
    self.slider_focus = Some(slider);
    self.drag = Some(slider);
    self.slide_to(slider, x, window, cx);
    cx.notify();
}
```

## Step 3 — Keyboard and text input

Added keyboard navigation and editable fields:
- Arrow keys for small steps
- PageUp/PageDown for larger jumps
- Home/End for min/max
- Volume percentage and time position can be typed directly

```rust
pub(crate) fn nudge_slider(&mut self, slider: Slider, step: Step, cx: &mut Context<Self>) {
    match slider {
        Slider::Volume => {
            let volume = apply_step(
                f64::from(self.settings.volume),
                f64::from(settings::MIN_VOLUME),
                f64::from(settings::MAX_VOLUME),
                step,
                f64::from(VOLUME_STEP),
                f64::from(VOLUME_PAGE),
            );
            self.set_volume_fraction(volume as f32, cx);
        }
        // Similar for progress slider...
    }
}
```

## Test Results

All 57 unit tests pass (`make check`). Key test coverage includes:
- `fraction_at` position calculation
- Keyboard step handling (`step_for_key`, `apply_step`)
- Volume percentage and time parsing (`parse_volume_percent`, `parse_clock`)
- Text field editing (`edit_text`)

## Follow-ups

- Update EQ sliders in `src/ui/eq_overlay.rs` to use new component
- Address potential hover state lag after drag ends outside bar
- Implement touch support if GPUI gains touch input capabilities

## References
- External: <linear ticket URL>
