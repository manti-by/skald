//! Exporting the playlist: a portable M3U file and a copy of the audio files.
//!
//! The M3U lists file names only, never paths, so it plays when the audio sits
//! in the same folder as the playlist. Pair it with [`copy_files`] for a
//! portable bundle.

use super::Track;
use anyhow::{Context as _, Result};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What a copy did: files written, and files skipped because the source was
/// missing or unreadable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CopyReport {
    pub copied: usize,
    pub skipped: usize,
}

/// Renders the playlist as an extended M3U document. Entry lines are bare file
/// names, so the playlist is only playable beside its audio.
pub fn m3u(tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for track in tracks {
        let seconds = if track.duration.is_finite() && track.duration > 0.0 {
            track.duration.round() as i64
        } else {
            -1
        };
        out.push_str(&format!(
            "#EXTINF:{seconds},{} - {}\n",
            track.display_artist(),
            track.title
        ));
        out.push_str(&entry_name(&track.path));
        out.push('\n');
    }
    out
}

/// Writes the playlist to `path`, adding `.m3u` when the chosen name has no
/// playlist extension. The file is written through a temp file plus rename, so
/// an interrupted export cannot truncate an existing playlist. Returns the path
/// that was written.
pub fn write_m3u(tracks: &[Track], path: &Path) -> Result<PathBuf> {
    let path = with_m3u_extension(path);
    let tmp = path.with_extension("m3u.tmp");
    {
        let mut file = File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        file.write_all(m3u(tracks).as_bytes())
            .with_context(|| format!("writing {}", tmp.display()))?;
        file.sync_all()?;
    }

    fs::rename(&tmp, &path)
        .with_context(|| format!("replacing {} with {}", path.display(), tmp.display()))?;
    Ok(path)
}

/// Copies every track into `destination`, in playlist order. Files already in
/// the destination are never overwritten: a name in use becomes
/// `stem (2).ext`. Missing or unreadable sources are skipped and counted
/// instead of aborting the copy.
pub fn copy_files(tracks: &[Track], destination: &Path) -> Result<CopyReport> {
    fs::create_dir_all(destination)
        .with_context(|| format!("creating {}", destination.display()))?;

    let mut report = CopyReport::default();
    for track in tracks {
        if !track.path.is_file() {
            log::warn!("skipping missing {}", track.path.display());
            report.skipped += 1;
            continue;
        }
        let Some(file_name) = track.path.file_name() else {
            log::warn!(
                "skipping {}: the path has no file name",
                track.path.display()
            );
            report.skipped += 1;
            continue;
        };

        match copy_one(&track.path, destination, file_name) {
            Ok(()) => report.copied += 1,
            Err(error) => {
                log::warn!("could not copy {}: {error:#}", track.path.display());
                report.skipped += 1;
            }
        }
    }

    Ok(report)
}

/// Copies one file into a name claimed exclusively in `destination`.
fn copy_one(source: &Path, destination: &Path, file_name: &OsStr) -> Result<()> {
    let mut source_file =
        File::open(source).with_context(|| format!("opening {}", source.display()))?;
    let (name, mut target) = claim(destination, file_name)?;

    if let Err(error) = io::copy(&mut source_file, &mut target) {
        // Leave no empty file behind under a name that looked like a copy.
        drop(target);
        let _ = fs::remove_file(destination.join(&name));
        return Err(error)
            .with_context(|| format!("writing {}", destination.join(&name).display()));
    }
    Ok(())
}

/// The M3U entry for a track: its file name, never a path.
fn entry_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => path.to_string_lossy().to_string(),
    }
}

/// Appends `.m3u` unless the name already ends in a playlist extension.
fn with_m3u_extension(path: &Path) -> PathBuf {
    let named = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("m3u") || extension.eq_ignore_ascii_case("m3u8")
        });
    if named {
        return path.to_path_buf();
    }

    let Some(name) = path.file_name() else {
        return path.to_path_buf();
    };
    let mut name = name.to_os_string();
    name.push(".m3u");
    path.with_file_name(name)
}

/// Creates a file in `destination` under a name that cannot collide. The
/// exclusive `create_new` open makes the claim atomic, so a name that is
/// already there — including one that differs only by case on a
/// case-insensitive filesystem such as APFS — is passed over instead of
/// reused. Returns the claimed name and the open, empty file.
fn claim(destination: &Path, name: &OsStr) -> Result<(OsString, File)> {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_else(|| name.to_os_string());
    let extension = path.extension().map(|extension| extension.to_os_string());

    let mut candidate = name.to_os_string();
    let mut suffix = 2u32;
    loop {
        let target = destination.join(&candidate);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(error).with_context(|| format!("creating {}", target.display()));
            }
        }

        candidate = stem.clone();
        candidate.push(format!(" ({suffix})"));
        if let Some(extension) = &extension {
            candidate.push(".");
            candidate.push(extension);
        }
        suffix += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("skald-export-{name}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn track(path: impl AsRef<Path>, title: &str, duration: f64) -> Track {
        Track {
            path: path.as_ref().to_path_buf(),
            artist: "Artist".to_string(),
            title: title.to_string(),
            album: "Album".to_string(),
            duration,
            sample_rate: 44_100,
            channels: 2,
            codec: "FLAC".to_string(),
            bitrate_kbps: 900,
        }
    }

    #[test]
    fn m3u_lists_bare_file_names_with_extinf() {
        let tracks = vec![
            track("/music/a/01 - Song.flac", "Song", 183.4),
            track("/other/b/02 - Tune.mp3", "Tune", 60.0),
        ];

        let document = m3u(&tracks);
        let lines: Vec<_> = document.lines().collect();
        assert_eq!(
            lines,
            [
                "#EXTM3U",
                "#EXTINF:183,Artist - Song",
                "01 - Song.flac",
                "#EXTINF:60,Artist - Tune",
                "02 - Tune.mp3",
            ]
        );
        assert!(document.ends_with('\n'));
    }

    #[test]
    fn m3u_marks_an_unknown_duration_as_minus_one() {
        let document = m3u(&[track("/music/a.flac", "Song", 0.0)]);
        assert!(document.contains("#EXTINF:-1,Artist - Song\n"));
    }

    #[test]
    fn write_m3u_appends_the_extension_and_leaves_no_temp_file() {
        let dir = temp_dir("write");
        let tracks = vec![track("/music/a.flac", "Song", 60.0)];

        let written = write_m3u(&tracks, &dir.join("playlist")).unwrap();
        assert_eq!(written, dir.join("playlist.m3u"));
        assert_eq!(fs::read_to_string(&written).unwrap(), m3u(&tracks));

        // A named playlist keeps its extension and is replaced in place.
        let rewritten = write_m3u(&tracks, &written).unwrap();
        assert_eq!(rewritten, written);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_files_renames_collisions_and_never_overwrites() {
        let dir = temp_dir("copy");
        let first = dir.join("one");
        let second = dir.join("two");
        let destination = dir.join("out");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("01 - Song.flac"), b"one").unwrap();
        fs::write(second.join("01 - Song.flac"), b"two").unwrap();
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("01 - Song.flac"), b"keep").unwrap();

        // `claim` asks the filesystem for a free name, so a file that is
        // already there — even one whose name differs only by case — survives.
        let tracks = vec![
            track(first.join("01 - Song.flac"), "Song", 10.0),
            track(second.join("01 - Song.flac"), "Song", 10.0),
        ];
        let report = copy_files(&tracks, &destination).unwrap();
        assert_eq!(
            report,
            CopyReport {
                copied: 2,
                skipped: 0
            }
        );
        assert_eq!(
            fs::read(destination.join("01 - Song.flac")).unwrap(),
            b"keep"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (2).flac")).unwrap(),
            b"one"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (3).flac")).unwrap(),
            b"two"
        );

        // Copying again keeps every file and takes the next free names.
        let report = copy_files(&tracks, &destination).unwrap();
        assert_eq!(report.copied, 2);
        assert_eq!(
            fs::read(destination.join("01 - Song.flac")).unwrap(),
            b"keep"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (2).flac")).unwrap(),
            b"one"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (3).flac")).unwrap(),
            b"two"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (4).flac")).unwrap(),
            b"one"
        );
        assert_eq!(
            fs::read(destination.join("01 - Song (5).flac")).unwrap(),
            b"two"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_files_skips_missing_sources() {
        let dir = temp_dir("missing");
        let destination = dir.join("out");

        let report = copy_files(
            &[track("/music/not-there.flac", "Gone", 10.0)],
            &destination,
        )
        .unwrap();
        assert_eq!(
            report,
            CopyReport {
                copied: 0,
                skipped: 1
            }
        );
        assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
