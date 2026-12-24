# Skald Wiki

Session knowledge base for the Skald project — one Markdown page per debugging
chase, investigation, code review, or set of changes. See [README.md](README.md)
for conventions and [TEMPLATE.md](TEMPLATE.md) for the page template.

## Pages

_Newest first._

- [CH-25: Playlist tabs](pages/2026-12-18-ch-25-playlist-tabs.md) — Implemented playlist tabs in Skald, enabling multiple playlists with individual track orders, names, and playback states, while maintaining persistence and legacy migration. (2026-12-18)
- [CH-25: Playlist tabs](pages/2026-12-18-playlist-tabs.md) — playlist tabs
  above the track list with add, close, rename and drag-to-reorder, saved to
  `state.json` and restored in saved order (2026-12-18)
- [MNT-347: Metadata editor](pages/2026-12-17-mnt-347-metadata-editor.md) — The metadata editor subsystem was implemented, enabling users to edit ID3 and Vorbis tags via a right-click context menu, with fields for artist, title, album, year, track number, comment, genre, and cover art management, using the `lofty` crate for backend operations. (2026-12-17)
- [MNT-347: Metadata editor](pages/2026-12-17-metadata-editor.md) — right-click
  row menu, metadata form for the seven standard tags and the embedded cover,
  written with `lofty` through a temp copy plus rename (2026-12-17)
- [Light track-list panel and translucent spectrogram](pages/2026-12-14-light-panel-and-spectrum-alpha.md)
  — greyer light `panel` colour and 3% alpha on the spectrogram raster
  (2026-12-14)
- [Backdrop brightness cap and Select All](pages/2026-12-12-backdrop-cap-and-select-all.md)
  — capped cover backdrop and `MOD+A` select-all (2026-12-12)
- [Slider thumb colour](pages/2026-12-09-slider-thumb-colour.md) — a dedicated
  grey `thumb` colour, never pure white or black, for both slider handles
  (2026-12-09)
- [MNT-339: Playlist manager](pages/2026-12-07-playlist-manager.md) — drag files
  and folders onto the window, drag rows to reorder, and save `state.json`
  immediately for drops and imports (2026-12-07)
- [CH-20: Saving the playlist](pages/2026-12-07-save-a-playlist.md) — two File
  menu entries: a portable M3U export and a copy of the playlist's files
  (2026-12-07)
- [CH-21: Slider UX for volume and position](pages/2026-12-07-slider-ux.md) —
  rebuilt both sliders around a 32px hit container, opaque thumb, hover halo,
  live value chip, window-level drag, keyboard steps and editable values
  (2026-12-07)
- [MNT-242: Skald follow-ups — reordering and progress knobs](pages/2026-11-09-reordering-and-knobs.md)
  — round bar knobs and `Alt+Up` / `Alt+Down` row reordering (2026-11-09)
- [MNT-242: Skald player](pages/2026-10-28-skald-player.md) — built the player
  from the MNT-242 wireframes: GPUI shell, playlist, audio engine, cover theme,
  spectrogram, EQ and persisted state (2026-10-28)

## By topic

### Playlist

- [CH-25: Playlist tabs](pages/2026-12-18-playlist-tabs.md)
- [MNT-339: Playlist manager](pages/2026-12-07-playlist-manager.md)
- [CH-20: Saving the playlist](pages/2026-12-07-save-a-playlist.md)
- [MNT-242: Skald follow-ups — reordering and progress knobs](pages/2026-11-09-reordering-and-knobs.md)
  (also slider knobs)
- [Backdrop brightness cap and Select All](pages/2026-12-12-backdrop-cap-and-select-all.md)
  (also backdrop)
- [Light track-list panel and translucent spectrogram](pages/2026-12-14-light-panel-and-spectrum-alpha.md)
  (also backdrop)

### Sliders, theme and backdrop

- [CH-21: Slider UX for volume and position](pages/2026-12-07-slider-ux.md)
- [Slider thumb colour](pages/2026-12-09-slider-thumb-colour.md)
- [MNT-242: Skald follow-ups — reordering and progress knobs](pages/2026-11-09-reordering-and-knobs.md)
  (the original knob sizing)
- [Backdrop brightness cap and Select All](pages/2026-12-12-backdrop-cap-and-select-all.md)
- [Light track-list panel and translucent spectrogram](pages/2026-12-14-light-panel-and-spectrum-alpha.md)
- [CH-25: Playlist tabs](pages/2026-12-18-ch-25-playlist-tabs.md) — 2026-12-18

### Metadata

- [MNT-347: Metadata editor](pages/2026-12-17-metadata-editor.md)
- [MNT-347: Metadata editor](pages/2026-12-17-mnt-347-metadata-editor.md) — 2026-12-17

### Player foundation

- [MNT-242: Skald player](pages/2026-10-28-skald-player.md)