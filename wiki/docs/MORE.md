# Skald — Reference

Shortcuts, the state format and the supported formats. Installation is in
[INSTALL.md](INSTALL.md); this page owns everything else.

## Shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| Add a folder (recursive) | `Cmd+O` | `Ctrl+O` |
| Add files | `Cmd+Shift+O` | `Ctrl+Shift+O` |
| Equalizer | `Cmd+E` | `Ctrl+E` |
| About | `Cmd+I` | `Ctrl+I` |
| Play / pause | `Space` | `Space` |
| Play the selected row | `Enter` or double-click | `Enter` or double-click |
| Previous / next row | `Up` / `Down` | `Up` / `Down` |
| Move the selected rows up / down | `Alt+Up` / `Alt+Down` | `Alt+Up` / `Alt+Down` |
| Select a range | `Shift`-click | `Shift`-click |
| Add or remove one row from the selection | `Cmd`-click | `Ctrl`-click |
| Select every row | `Cmd+A` | `Ctrl+A` |
| Remove the selection from the playlist | `Delete` / `Backspace` | `Delete` / `Backspace` |
| Seek | click or drag the progress bar | click or drag the progress bar |
| Volume | click or drag the volume bar | click or drag the volume bar |
| Move keyboard focus between the volume and seek bars | `Tab` | `Tab` |
| Nudge a focused bar | `←` / `→` and `PageUp` / `PageDown`, bounds with `Home` / `End` | `←` / `→` and `PageUp` / `PageDown`, bounds with `Home` / `End` |
| Type an exact value | click the percentage or the elapsed time, then `Enter` | click the percentage or the elapsed time, then `Enter` |
| Edit a track's metadata | right-click the row | right-click the row |
| Rename a playlist tab | right-click the tab | right-click the tab |
| Reorder playlist tabs | drag a tab | drag a tab |
| Close the equalizer or About | `Esc` or click outside | `Esc` or click outside |
| Close a row or tab menu, the metadata editor or the rename modal | `Esc` | `Esc` |
| Quit | `Cmd+Q` | `Ctrl+Q` |

Removing a row never deletes the file. Missing files are dropped from the
playlist when Skald starts, so a moved library does not leave dead rows.

## Playlist

Drag files or folders from the file manager anywhere onto the window to add
them: folders are scanned recursively, a file that is already in the list is
skipped, and new tracks always go to the end. Drag a row to reorder: a hairline
shows where it will land, and when the dragged row belongs to a selection the
whole selection moves together, keeping its order.

`Delete` or `Backspace` takes the selection out of the playlist without touching
the files on disk. Every playlist change is saved to `state.json`, so the order
survives a restart. A drag can only move a row within the ten visible rows;
scroll the list first to reach a row further away.

## Playlist tabs

A strip of playlist tabs sits above the track list. A fresh install has one
tab, **Default**, and there is always at least one: closing the last tab leaves
an empty **Default** behind.

- **+** right after the tabs adds an empty playlist and opens it.
- The close button on a tab deletes that tab's playlist. The rows stay on disk;
  only the playlist goes away.
- Right-click a tab and pick **Rename** to open a small modal with the tab's
  name in a field. Type the new name, then `Enter` or **Save**; **Cancel**, the
  close dot or `Esc` closes the modal without changing anything, and an empty
  name keeps the old one.
- Drag a tab along the strip to reorder the tabs: a hairline shows where it
  will land.

Adding files or folders from the File menu or by dragging them onto the window
always fills the active tab, and new tracks go to its end. Each playlist keeps
its own rows, order, selection, last track and last playback position. At
launch every playlist comes back in the order it was left in. Switching tabs
stops playback and restores that tab's last track, paused, where it was left.

Tabs are a fixed width; more tabs than fit across the strip are cut off at the
right edge and cannot be scrolled to yet. Close a tab to reveal the next one.

## Editing metadata

Right-click a row to open a small menu with one entry, **Edit Metadata**. The
editor opens on the track's tags, read from the file itself, and shows seven
standard fields: artist, title, album, year/date, track number, comment and
genre. Click a field to type into it; `Tab` moves to the next field, Backspace
and Delete remove the last character, and `Enter` saves. A field left empty has
its tag removed from the file when you save.

The right-hand column shows the embedded cover art, if the file has any, with
**Add…** when there is none and **Replace…** and **Delete** when there is one.
Only JPEG and PNG images are accepted. Cover art is written into the file's
standard tag: ID3v2 for MP3 and WAV, Vorbis comments for FLAC.

**Save** writes the tags and the cover back to the audio file, and the playlist
row and now-playing line update from what was saved. **Cancel**, the close dot
or `Esc` closes the editor without touching the file. Tags the editor does not
show, such as album artist or disc number, are preserved. The save is applied
to a copy that replaces the track only once it has been written, so a failed
save leaves the track unchanged.

## Exporting the playlist

Two commands in the File menu take the playlist out of Skald:

- **Export Playlist as M3U…** saves the whole playlist, in playlist order, as
  an extended M3U file: an `#EXTM3U` header, then an
  `#EXTINF:<seconds>,<artist> - <title>` line and the track's file name for
  every row. Entry lines are file names only — never directories — so the
  playlist plays when its audio sits in the same folder. A chosen name without
  `.m3u` gets the extension, and an existing playlist is replaced in place.
- **Copy Playlist Files to Folder…** copies every track into a folder you pick.
  Files already in that folder are never overwritten: a name in use becomes
  `name (2).ext`, then `name (3).ext`, and so on. Tracks whose files are
  missing or unreadable are skipped and counted.

Copy the files first, then export the M3U into the same folder, and the two
open as a portable playlist in any player. A failed export, or a copy that had
to skip files, is reported in a dialog.

## Supported formats

| Container | Codecs | Notes |
| --- | --- | --- |
| FLAC | FLAC | 16/24-bit, any sample rate |
| WAV | PCM (integer and float) | Any channel count |
| MP3 | MPEG Layer III | CBR and VBR, ID3v1/ID3v2 tags |

Cover art is read from the audio file's embedded picture tag. If there is none,
Skald looks for `cover.jpg`, `cover.jpeg`, `cover.png`, `folder.jpg`,
`folder.jpeg` or `folder.png` beside the track. JPEG and PNG are supported.

The row shows the file's average bitrate and the now-playing line shows the
decoded format, sample rate and channel layout, for example
`FLAC 2117kbps 44100Hz Stereo`.

## State

Both files are JSON and are written atomically: a temp file in the same
directory is renamed over the old one, so an interrupted write cannot truncate
the state. They are created with defaults on first run.

### `~/.config/skald/settings.json`

```json
{
  "window": {
    "x": 120.0,
    "y": 90.0,
    "width": 1320.0,
    "height": 768.0
  },
  "volume": 0.8,
  "eq": [0.0, 0.0, 0.0, 0.0, 0.0]
}
```

`eq` is five gains in dB, in the order 63 Hz, 250 Hz, 1 kHz, 4 kHz, 16 kHz,
each clamped to ±6 dB. On Linux the config directory honours
`$XDG_CONFIG_HOME`; macOS always uses `~/.config/skald` per the ticket.

### `~/.config/skald/state.json`

```json
{
  "playlists": [
    {
      "name": "Default",
      "tracks": [
        "/Users/me/Music/Album/01 - Track.flac",
        "/Users/me/Music/Album/02 - Track.mp3"
      ],
      "last_track": "/Users/me/Music/Album/01 - Track.flac",
      "last_position_ms": 48250
    }
  ],
  "active": 0
}
```

Only file paths are stored; the tags are read again at startup. Paths that no
longer exist are skipped. The `tracks` array order is the playlist order and is
restored as saved. `active` is the index of the open tab. The last track and
position of each playlist are restored on launch, paused, so the player never
starts making noise by itself.

A `state.json` written before playlist tabs existed — a flat `tracks` list
beside `last_track` and `last_position_ms` — is migrated into a single
**Default** playlist on first load, and those old keys are no longer written.
