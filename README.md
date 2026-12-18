# Skald

Skald is a small desktop music player in the spirit of Foobar2000: a blurred
album-art backdrop, one flat track list, and playlist tabs. It plays FLAC, WAV
and MP3, reads embedded or folder cover art, draws a live spectrogram, and
keeps its state in `~/.config/skald` (`$XDG_CONFIG_HOME/skald` on Linux when
that is set).

Built with Rust and [GPUI](https://gpui.rs), and runs on macOS and Ubuntu 24.04.

![Skald, dark theme](wiki/images/skald-dark.png)

## Features

- Album art sidebar with a live, scrolling spectrogram beneath it.
- Playlist tabs above the track list: add an empty playlist, close one, rename
  it or drag it to reorder. Imports and window drops land in the active tab.
- One track list with index, artist, title, album, duration and bitrate.
- Double-click or Enter plays; Space pauses; playback advances to the next track.
- Drag files or folders onto the window to add them (folders are scanned
  recursively), and drag rows — or a whole selection — to reorder the list;
  `Alt+Up` / `Alt+Down` moves the selected rows too.
- Multi-select rows (`Shift`-click for a range, `Cmd`-click on macOS /
  `Ctrl`-click on Linux to toggle one), select-every-row with `Cmd+A` /
  `Ctrl+A`, and `Delete` / `Backspace` removes the selection from the playlist
  without touching the files on disk.
- Export the playlist as a portable M3U, or copy its files into a folder, from
  the File menu.
- Five-band equalizer (±6 dB) with a smooth response curve.
- Seek and volume bars with a hover value chip, keyboard control (`Tab` to
  focus, arrow / `PageUp` / `PageDown` / `Home` / `End` to nudge) and values
  you can click and type exactly.
- Theme follows the current cover: dark covers get the dark palette, light
  covers get the light one.
- Custom window controls: close, minimize and maximize in the top strip, which
  also drags the window.
- Window position, volume, EQ gains, playlists (saved on every edit, each with
  its own order and last track) and playback position survive a restart.

## Installation

The quickest route is the install script. It downloads the newest release for
your machine, verifies its SHA-256 and drops the binary into `~/.local/bin`:

```console
$ curl -LsSf https://raw.githubusercontent.com/manti-by/skald/master/install.sh | sh
```

For building from source and the other installation options, see
[INSTALL.md](wiki/docs/INSTALL.md).

## Usage

Add a folder with `Cmd+O` / `Ctrl+O` (**File → Add Folder…**) or individual
files with `Cmd+Shift+O` / `Ctrl+Shift+O` (**File → Add Files…**), or drag
files and folders straight onto the window. Double-click a row or press `Enter`
to play it, `Space` to pause, and `Delete` / `Backspace` to take the selection
out of the playlist. The equalizer lives under **View → Equalizer…**
(`Cmd+E` / `Ctrl+E`).

The complete shortcut table, supported formats and the on-disk state format are
in [MORE.md](wiki/docs/MORE.md).
