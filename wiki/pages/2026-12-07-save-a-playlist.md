# CH-20: Saving the playlist

Date: 2026-12-07
Ticket: CH-20

## Context

Skald kept its playlist to itself: `state.json` remembers the paths, but there
was no way to hand the list to another player or to take the audio somewhere
else. The ticket asked for two File menu entries — one writing an M3U playlist
where the user chooses, one copying the playlist's files into a chosen folder —
and left the M3U location open. The answers on the ticket settled it: a
save-file dialog prefilled with `playlist.m3u`, and a portable M3U whose entry
lines are file names only.

## What changed

- `src/library/export.rs` (new) — `m3u` renders an extended M3U document with
  bare file names, `#EXTINF:<seconds>,<artist> - <title>` per row and `-1` for
  an unknown duration. `write_m3u` writes it through a temp file plus rename,
  adds `.m3u` when the chosen name has no playlist extension, and returns the
  path written. `copy_files` copies each track into the destination in playlist
  order, never overwriting, and reports a `CopyReport` of copied and skipped
  files; the private `claim` opens each destination with `create_new`, so the
  filesystem itself rejects a name already in use — including one that differs
  only by case on APFS — and the copy moves on to `stem (2).ext`.
- `src/library/mod.rs` — declares `pub mod export`.
- `src/actions.rs` — `ExportPlaylist` and `CopyPlaylistFiles`, with no key
  bindings, because the ticket asked for menu entries only.
- `src/main.rs` — `File → Export Playlist as M3U…` and
  `File → Copy Playlist Files to Folder…`, below the two Add entries.
- `src/app.rs` — `export_playlist` opens a save dialog prefilled with
  `playlist.m3u`; `copy_playlist_files` opens a directory dialog. Both clone
  the playlist, run the filesystem work on the background executor like
  `import_paths`, and report failures through `rfd::AsyncMessageDialog`. An
  empty playlist and a copy that skipped files get a notice too.
- `wiki/docs/MORE.md`, `README.md`, `AGENTS.md` — the two commands, the M3U
  shape and the never-overwrite rule, documented once.

`cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are clean
and the five new tests in `export.rs` pass. They use `std::env::temp_dir` and
no window, audio device or network.

## Decisions

- **Portable M3U, file names only.** Entries carry no directory, so the
  playlist plays when its audio sits beside it — the folder the copy command
  fills. Absolute paths were rejected: they break as soon as the audio moves
  and make the two commands useless together.
- **Save dialog for the M3U, directory dialog for the copy.** The ticket's
  parenthetical said "open directory dialog" for both entries; the resolved
  answer was a save-file dialog prefilled with `playlist.m3u`, which keeps the
  user in charge of the name.
- **Never overwrite.** The copy claims each destination name with an exclusive
  `create_new` open, so the filesystem decides what is taken — a name that
  differs only by case on APFS still collides — and the copy cannot destroy a
  file the user did not name. `copy_files` mirrors `library::scan` in skipping
  broken sources instead of aborting.
- **Whole playlist, playlist order.** "The default playlist" is Skald's one
  flat list; the selection plays no part in either command.
- **Failures reach the user.** Every failure logs a warning and shows a native
  dialog; success stays silent because the chosen file or folder is its own
  confirmation.

## Follow-ups

- A long copy has no progress indicator; it runs on the background executor so
  the window stays responsive.
- Copying the same playlist into the same folder twice writes ` (3)`, ` (4)`
  copies. Comparing content before writing would make a re-export idempotent.
- When two sources share a file name, the copy renames the second while the M3U
  still lists the plain name twice. Recording the copied names and writing the
  M3U from them would keep the pair in step.
- Neither command has a shortcut; the File menu is the only entry point.
