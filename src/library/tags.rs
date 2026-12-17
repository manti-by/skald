//! Reading and writing the standard tags and the embedded cover.
//!
//! Playlist rows are read with symphonia, which is read-only, so the metadata
//! editor goes through `lofty` in both directions: ID3v2 for MP3 and WAV,
//! Vorbis comments for FLAC. An edit is built on a sibling copy of the file and
//! renamed over the track, so an interrupted save cannot truncate the audio and
//! a decoder that already has the file open keeps reading the old inode.

use anyhow::{Context as _, Result, bail};
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{Picture, PictureType};
use lofty::tag::{ItemKey, Tag};
use std::fs;
use std::path::{Path, PathBuf};

/// The seven standard tags the editor shows, one plain string per field.
///
/// `year` keeps free text such as `1999-05-01` and `track` keeps `3` or `3/12`:
/// the tag formats do not agree on a number type for either.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub year: String,
    pub track: String,
    pub comment: String,
    pub genre: String,
}

/// The stored tags plus the embedded cover bytes, if the file has one.
pub struct Snapshot {
    pub metadata: Metadata,
    pub cover: Option<Vec<u8>>,
}

/// The cover change a save carries: leave the picture alone, replace every
/// embedded picture with these bytes, or remove them all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CoverEdit {
    #[default]
    Keep,
    Set(Vec<u8>),
    Remove,
}

/// Reads the tags and the embedded cover from `path`.
///
/// The primary tag wins; a file that only carries a secondary one, such as a
/// WAV with a RIFF INFO list and no ID3v2 tag, still shows its tags.
pub fn read(path: &Path) -> Result<Snapshot> {
    let tagged_file = lofty::read_from_path(path)
        .with_context(|| format!("reading tags of {}", path.display()))?;
    let tag = tagged_file
        .primary_tag()
        .or_else(|| tagged_file.first_tag());
    let text = |key: ItemKey| {
        tag.and_then(|tag| tag.get_string(key))
            .unwrap_or_default()
            .to_string()
    };

    let year = {
        let date = text(ItemKey::RecordingDate);
        if date.is_empty() {
            text(ItemKey::Year)
        } else {
            date
        }
    };
    // ID3v2 splits a `3/12` track into a number and a total item, so the pair
    // is joined back into the single field the editor shows.
    let track = {
        let number = text(ItemKey::TrackNumber);
        let total = text(ItemKey::TrackTotal);
        if number.is_empty() || total.is_empty() || number.contains('/') {
            number
        } else {
            format!("{number}/{total}")
        }
    };
    let metadata = Metadata {
        artist: text(ItemKey::TrackArtist),
        title: text(ItemKey::TrackTitle),
        album: text(ItemKey::AlbumTitle),
        year,
        track,
        comment: text(ItemKey::Comment),
        genre: text(ItemKey::Genre),
    };
    let cover = tag.and_then(embedded_picture);

    Ok(Snapshot { metadata, cover })
}

/// The cover slot's picture: the front cover when the file has one, otherwise
/// whatever picture comes first.
fn embedded_picture(tag: &Tag) -> Option<Vec<u8>> {
    let pictures = tag.pictures();
    let picture = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures.first())?;
    Some(picture.data().to_vec())
}

/// Applies `metadata` and `cover` to `path`.
///
/// The edit lands on a temporary copy in the same directory, which replaces
/// the track only once it has been written: a failed save leaves the original
/// untouched and still cleans the copy up.
pub fn write(path: &Path, metadata: &Metadata, cover: CoverEdit) -> Result<()> {
    let temp = temp_path(path)?;
    fs::copy(path, &temp)
        .with_context(|| format!("copying {} to {}", path.display(), temp.display()))?;
    let result = apply_to_copy(&temp, metadata, cover).and_then(|()| {
        fs::rename(&temp, path)
            .with_context(|| format!("replacing {} with {}", path.display(), temp.display()))
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Where the edit is built before it replaces the track. The original
/// extension stays on the name so lofty probes the copy like the real file.
fn temp_path(path: &Path) -> Result<PathBuf> {
    let stem = path
        .file_stem()
        .context("the track has no file name")?
        .to_string_lossy();
    let name = match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if !extension.is_empty() => format!(".{stem}.skald-tmp.{extension}"),
        _ => format!(".{stem}.skald-tmp"),
    };
    Ok(path.with_file_name(name))
}

fn apply_to_copy(path: &Path, metadata: &Metadata, cover: CoverEdit) -> Result<()> {
    let mut tagged_file = lofty::read_from_path(path)
        .with_context(|| format!("reading tags of {}", path.display()))?;
    if tagged_file.primary_tag().is_none() {
        let tag_type = tagged_file.primary_tag_type();
        let _ = tagged_file.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged_file
        .primary_tag_mut()
        .context("the file has no writable tag")?;

    apply_text(tag, ItemKey::TrackArtist, &metadata.artist);
    apply_text(tag, ItemKey::TrackTitle, &metadata.title);
    apply_text(tag, ItemKey::AlbumTitle, &metadata.album);
    apply_text(tag, ItemKey::RecordingDate, &metadata.year);
    // A leftover YEAR item would shadow the date just written.
    tag.remove_key(ItemKey::Year);
    apply_track(tag, &metadata.track);
    apply_text(tag, ItemKey::Comment, &metadata.comment);
    apply_text(tag, ItemKey::Genre, &metadata.genre);
    apply_cover(tag, cover)?;

    tagged_file
        .save_to_path(path, WriteOptions::default())
        .with_context(|| format!("writing tags of {}", path.display()))
}

/// Writes one item, or removes it when the field was cleared.
fn apply_text(tag: &mut Tag, key: ItemKey, value: &str) {
    let value = value.trim();
    if value.is_empty() {
        tag.remove_key(key);
    } else {
        let _ = tag.insert_text(key, value.to_string());
    }
}

/// Writes the track field. `3/12` becomes a number and a total item because
/// ID3v2 parses each of them as a plain number and would otherwise drop the
/// whole frame; anything else is stored as the number alone.
fn apply_track(tag: &mut Tag, track: &str) {
    let track = track.trim();
    if track.is_empty() {
        tag.remove_key(ItemKey::TrackNumber);
        tag.remove_key(ItemKey::TrackTotal);
        return;
    }
    let pair = track.split_once('/').and_then(|(number, total)| {
        let number = number.trim();
        let total = total.trim();
        let numeric = !number.is_empty()
            && !total.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && total.bytes().all(|byte| byte.is_ascii_digit());
        numeric.then_some((number, total))
    });
    match pair {
        Some((number, total)) => {
            let _ = tag.insert_text(ItemKey::TrackNumber, number.to_string());
            let _ = tag.insert_text(ItemKey::TrackTotal, total.to_string());
        }
        None => {
            let _ = tag.insert_text(ItemKey::TrackNumber, track.to_string());
            tag.remove_key(ItemKey::TrackTotal);
        }
    }
}

fn apply_cover(tag: &mut Tag, cover: CoverEdit) -> Result<()> {
    match cover {
        CoverEdit::Keep => Ok(()),
        CoverEdit::Remove => {
            clear_pictures(tag);
            Ok(())
        }
        CoverEdit::Set(bytes) => {
            if !is_supported_cover(&bytes) {
                bail!("the cover must be a JPEG or PNG image");
            }
            clear_pictures(tag);
            let mut reader = bytes.as_slice();
            let mut picture =
                Picture::from_reader(&mut reader).with_context(|| "reading the cover image")?;
            picture.set_pic_type(PictureType::CoverFront);
            tag.push_picture(picture);
            Ok(())
        }
    }
}

/// Only JPEG and PNG become a cover, matching what the cover reader decodes and
/// what the file picker offers. Anything else is refused before the file is
/// touched with it.
fn is_supported_cover(bytes: &[u8]) -> bool {
    matches!(
        image::guess_format(bytes),
        Ok(image::ImageFormat::Jpeg | image::ImageFormat::Png)
    )
}

fn clear_pictures(tag: &mut Tag) {
    while !tag.pictures().is_empty() {
        let _ = tag.remove_picture(0);
    }
}
