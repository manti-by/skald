//! Tests for the metadata editor's read/write surface (MNT-347), plus the
//! CH-25 playlist restore path.
//!
//! The metadata public symbols are `library::tags::{Metadata, Snapshot,
//! CoverEdit, read, write}`. The plan's "add" and "replace" cover actions map
//! to `CoverEdit::Set`, "delete" to `CoverEdit::Remove`, and "keep" to
//! `CoverEdit::Keep`.
//!
//! For CH-25 the plan's expected `library::restore_tracks(paths: &[PathBuf])`
//! is implemented as `library::read_tracks(paths: &[PathBuf]) -> Vec<Track>`;
//! the tests below bind to that real symbol and keep the plan's assertions.

use super::{
    collect_audio_paths, load_cover, read_track, read_tracks, scan,
    tags::{self, CoverEdit, Metadata},
};
use image::{ImageBuffer, ImageFormat, Rgba, RgbaImage};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("skald-tags-{name}-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

fn metadata(artist: &str, title: &str, album: &str) -> Metadata {
    Metadata {
        artist: artist.to_string(),
        title: title.to_string(),
        album: album.to_string(),
        year: "1999".to_string(),
        track: "3".to_string(),
        comment: "a comment".to_string(),
        genre: "Rock".to_string(),
    }
}

fn full_metadata() -> Metadata {
    Metadata {
        artist: "The Artist".to_string(),
        title: "The Title".to_string(),
        album: "The Album".to_string(),
        year: "1999-05-01".to_string(),
        track: "3/12".to_string(),
        comment: "The Comment".to_string(),
        genre: "Electronic".to_string(),
    }
}

fn png_bytes(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
    let image: RgbaImage = ImageBuffer::from_pixel(width, height, Rgba(colour));
    encode_image(&image, ImageFormat::Png)
}

fn jpeg_bytes(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
    let image: RgbaImage = ImageBuffer::from_pixel(width, height, Rgba(colour));
    encode_image(&image, ImageFormat::Jpeg)
}

fn encode_image(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut cursor, format)
        .unwrap();
    cursor.into_inner()
}

fn decode(bytes: &[u8]) -> RgbaImage {
    image::load_from_memory(bytes).unwrap().into_rgba8()
}

/// The same hand-built mono 8-bit PCM WAV as `library`'s own tests.
fn write_wav(path: &Path, seconds: u32) {
    let sample_rate = 44_100u32;
    let frames = sample_rate * seconds;
    let data_len = frames * 2;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.resize(44 + data_len as usize, 0);
    fs::write(path, bytes).unwrap();
}

// ---------------------------------------------------------------- FLAC fixture

fn stream_info(total_samples: u64) -> Vec<u8> {
    let mut info = Vec::with_capacity(34);
    info.extend_from_slice(&4096u16.to_be_bytes());
    info.extend_from_slice(&4096u16.to_be_bytes());
    info.extend_from_slice(&[0, 0, 0]);
    info.extend_from_slice(&[0, 0, 0]);
    // Mono (channels - 1 = 0), 16-bit (bits_per_sample - 1 = 15).
    let packed: u64 = (44_100u64 << 44) | (15u64 << 36) | (total_samples & 0x0f_ffff_ffff);
    info.extend_from_slice(&packed.to_be_bytes());
    info.extend_from_slice(&[0u8; 16]);
    info
}

fn metadata_block(kind: u8, is_last: bool, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + payload.len());
    out.push((u8::from(is_last) << 7) | (kind & 0x7f));
    let len = payload.len() as u32;
    out.push((len >> 16) as u8);
    out.push((len >> 8) as u8);
    out.push(len as u8);
    out.extend_from_slice(payload);
    out
}

fn vorbis_comment(comments: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    let vendor = b"skald-tests";
    out.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    out.extend_from_slice(vendor);
    out.extend_from_slice(&(comments.len() as u32).to_le_bytes());
    for (key, value) in comments {
        let entry = format!("{key}={value}");
        out.extend_from_slice(&(entry.len() as u32).to_le_bytes());
        out.extend_from_slice(entry.as_bytes());
    }
    out
}

fn flac_picture(mime: &str, image: &[u8]) -> Vec<u8> {
    let decoded = image::load_from_memory(image).unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&3u32.to_be_bytes());
    out.extend_from_slice(&(mime.len() as u32).to_be_bytes());
    out.extend_from_slice(mime.as_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&decoded.width().to_be_bytes());
    out.extend_from_slice(&decoded.height().to_be_bytes());
    out.extend_from_slice(&32u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&(image.len() as u32).to_be_bytes());
    out.extend_from_slice(image);
    out
}

fn crc8_ccitt(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            if crc & 0x80 != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn crc16_ansi(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// One 4096-sample mono constant-silence FLAC frame at 44.1 kHz/16-bit.
fn flac_frame(number: u8) -> Vec<u8> {
    let mut frame = vec![0xff, 0xf8, 0xc9, 0x08, number];
    frame.push(crc8_ccitt(&frame));
    // Constant subframe, no wasted bits, one 16-bit zero sample.
    frame.extend_from_slice(&[0x00, 0x00, 0x00]);
    let crc = crc16_ansi(&frame);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame
}

fn flac_bytes(comments: &[(&str, &str)], cover: Option<(&str, &[u8])>, frames: u8) -> Vec<u8> {
    let total_samples = u64::from(frames) * 4096;
    let mut blocks: Vec<(u8, Vec<u8>)> = vec![(0, stream_info(total_samples))];
    if !comments.is_empty() {
        blocks.push((4, vorbis_comment(comments)));
    }
    if let Some((mime, image)) = cover {
        blocks.push((6, flac_picture(mime, image)));
    }
    blocks.push((1, vec![0u8; 128]));

    let mut out = b"fLaC".to_vec();
    let last = blocks.len() - 1;
    for (index, (kind, payload)) in blocks.iter().enumerate() {
        out.extend_from_slice(&metadata_block(*kind, index == last, payload));
    }
    for number in 0..frames {
        out.extend_from_slice(&flac_frame(number));
    }
    out
}

fn write_flac(path: &Path, comments: &[(&str, &str)], cover: Option<(&str, &[u8])>) {
    fs::write(path, flac_bytes(comments, cover, 11)).unwrap();
}

fn untagged_flac(path: &Path) {
    write_flac(path, &[], None);
}

fn flac_blocks(path: &Path) -> Vec<(u8, Vec<u8>)> {
    let bytes = fs::read(path).unwrap();
    assert_eq!(&bytes[..4], b"fLaC");
    let mut offset = 4;
    let mut blocks = Vec::new();
    loop {
        let header = bytes[offset];
        let kind = header & 0x7f;
        let len = u32::from_be_bytes([0, bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
            as usize;
        let start = offset + 4;
        blocks.push((kind, bytes[start..start + len].to_vec()));
        offset = start + len;
        if header & 0x80 != 0 {
            break;
        }
    }
    blocks
}

fn flac_picture_types(path: &Path) -> Vec<u32> {
    flac_blocks(path)
        .into_iter()
        .filter(|(kind, _)| *kind == 6)
        .map(|(_, payload)| u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]))
        .collect()
}

fn flac_picture_mimes(path: &Path) -> Vec<String> {
    flac_blocks(path)
        .into_iter()
        .filter(|(kind, _)| *kind == 6)
        .map(|(_, payload)| {
            let len = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            String::from_utf8(payload[8..8 + len].to_vec()).unwrap()
        })
        .collect()
}

fn flac_comments(path: &Path) -> Vec<(String, String)> {
    let mut comments = Vec::new();
    for (kind, payload) in flac_blocks(path) {
        if kind != 4 {
            continue;
        }
        let mut offset = 0;
        let vendor_len =
            u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4 + vendor_len;
        let count = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        for _ in 0..count {
            let len = u32::from_le_bytes(payload[offset..offset + 4].try_into().unwrap()) as usize;
            offset += 4;
            let entry = String::from_utf8(payload[offset..offset + len].to_vec()).unwrap();
            offset += len;
            if let Some((key, value)) = entry.split_once('=') {
                comments.push((key.to_ascii_uppercase(), value.to_string()));
            }
        }
    }
    comments
}

fn comment_count(path: &Path, key: &str) -> usize {
    let key = key.to_ascii_uppercase();
    flac_comments(path)
        .into_iter()
        .filter(|(name, _)| *name == key)
        .count()
}

// ----------------------------------------------------------------- MP3 fixture

fn syncsafe(value: usize) -> [u8; 4] {
    let value = value as u32;
    [
        ((value >> 21) & 0x7f) as u8,
        ((value >> 14) & 0x7f) as u8,
        ((value >> 7) & 0x7f) as u8,
        (value & 0x7f) as u8,
    ]
}

fn id3_frame(id: &str, body: &[u8]) -> (String, Vec<u8>) {
    (id.to_string(), body.to_vec())
}

fn text_body(value: &str) -> Vec<u8> {
    if value.is_ascii() {
        let mut out = vec![0u8];
        out.extend_from_slice(value.as_bytes());
        out.push(0);
        out
    } else {
        let mut out = vec![1u8];
        out.extend_from_slice(&[0xff, 0xfe]);
        for unit in value.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
        out
    }
}

fn id3_text(id: &str, value: &str) -> (String, Vec<u8>) {
    id3_frame(id, &text_body(value))
}

fn id3_comment(value: &str) -> (String, Vec<u8>) {
    let body = if value.is_ascii() {
        let mut body = vec![0u8];
        body.extend_from_slice(b"eng");
        body.push(0);
        body.extend_from_slice(value.as_bytes());
        body.push(0);
        body
    } else {
        let mut body = vec![1u8];
        body.extend_from_slice(b"eng");
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&[0xff, 0xfe]);
        for unit in value.encode_utf16() {
            body.extend_from_slice(&unit.to_le_bytes());
        }
        body.extend_from_slice(&[0, 0]);
        body
    };
    id3_frame("COMM", &body)
}

fn id3_apic(mime: &str, image: &[u8]) -> (String, Vec<u8>) {
    let mut body = vec![0u8];
    body.extend_from_slice(mime.as_bytes());
    body.push(0);
    body.push(3);
    body.push(0);
    body.extend_from_slice(image);
    id3_frame("APIC", &body)
}

fn id3_txxx(description: &str, value: &str) -> (String, Vec<u8>) {
    let mut body = vec![0u8];
    body.extend_from_slice(description.as_bytes());
    body.push(0);
    body.extend_from_slice(value.as_bytes());
    body.push(0);
    id3_frame("TXXX", &body)
}

fn id3_tag(frames: &[(String, Vec<u8>)]) -> Vec<u8> {
    let body_len: usize = frames.iter().map(|(_, body)| 10 + body.len()).sum();
    let mut out = Vec::with_capacity(10 + body_len);
    out.extend_from_slice(b"ID3");
    out.push(3);
    out.push(0);
    out.push(0);
    out.extend_from_slice(&syncsafe(body_len));
    for (id, body) in frames {
        assert_eq!(id.len(), 4);
        out.extend_from_slice(id.as_bytes());
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(body);
    }
    out
}

fn mp3_frame() -> [u8; 417] {
    let mut frame = [0u8; 417];
    frame[0] = 0xff;
    frame[1] = 0xfb;
    frame[2] = 0x90;
    frame[3] = 0x00;
    frame
}

fn mp3_bytes(frames: &[(String, Vec<u8>)], audio_frames: usize) -> Vec<u8> {
    let mut out = if frames.is_empty() {
        Vec::new()
    } else {
        id3_tag(frames)
    };
    for _ in 0..audio_frames {
        out.extend_from_slice(&mp3_frame());
    }
    out
}

fn standard_mp3_frames(metadata: &Metadata) -> Vec<(String, Vec<u8>)> {
    vec![
        id3_text("TPE1", &metadata.artist),
        id3_text("TIT2", &metadata.title),
        id3_text("TALB", metadata.album.as_str()),
        id3_text("TYER", metadata.year.as_str()),
        id3_text("TRCK", metadata.track.as_str()),
        id3_comment(&metadata.comment),
        id3_text("TCON", metadata.genre.as_str()),
    ]
}

fn write_mp3(path: &Path, frames: &[(String, Vec<u8>)]) {
    fs::write(path, mp3_bytes(frames, 100)).unwrap();
}

fn untagged_mp3(path: &Path) {
    write_mp3(path, &[]);
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn count_subslice(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

/// Whether an ID3 frame body carries `text` in any of the text encodings a
/// frame can use. Framing bytes around it do not matter.
fn body_contains_text(body: &[u8], text: &str) -> bool {
    if contains_subslice(body, text.as_bytes()) {
        return true;
    }
    let utf16_le: Vec<u8> = text
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    let utf16_be: Vec<u8> = text
        .encode_utf16()
        .flat_map(|unit| unit.to_be_bytes())
        .collect();
    contains_subslice(body, &utf16_le) || contains_subslice(body, &utf16_be)
}

fn id3_frames(path: &Path) -> Vec<(String, Vec<u8>)> {
    let bytes = fs::read(path).unwrap();
    if !bytes.starts_with(b"ID3") || bytes.len() < 10 {
        return Vec::new();
    }
    let major = bytes[3];
    let size = (usize::from(bytes[6]) << 21)
        | (usize::from(bytes[7]) << 14)
        | (usize::from(bytes[8]) << 7)
        | usize::from(bytes[9]);
    let body_end = (10 + size).min(bytes.len());
    let body = &bytes[10..body_end];
    let mut offset = 0;
    let mut frames = Vec::new();
    while offset + 10 <= body.len() {
        let id = &body[offset..offset + 4];
        if !id.iter().all(|byte| byte.is_ascii_alphanumeric()) {
            break;
        }
        let frame_size = if major >= 4 {
            (usize::from(body[offset + 4]) << 21)
                | (usize::from(body[offset + 5]) << 14)
                | (usize::from(body[offset + 6]) << 7)
                | usize::from(body[offset + 7])
        } else {
            u32::from_be_bytes([
                body[offset + 4],
                body[offset + 5],
                body[offset + 6],
                body[offset + 7],
            ]) as usize
        };
        let start = offset + 10;
        let end = start + frame_size;
        if end > body.len() {
            break;
        }
        frames.push((
            String::from_utf8_lossy(id).to_string(),
            body[start..end].to_vec(),
        ));
        offset = end;
    }
    frames
}

fn id3_frame_ids(path: &Path) -> Vec<String> {
    id3_frames(path).into_iter().map(|(id, _)| id).collect()
}

/// The MIME type and picture type of each APIC frame, in file order.
fn id3_apic_details(path: &Path) -> Vec<(String, u8)> {
    id3_frames(path)
        .into_iter()
        .filter(|(id, _)| id == "APIC")
        .filter_map(|(_, body)| {
            let mime_end = body.iter().skip(1).position(|byte| *byte == 0)? + 1;
            let mime = String::from_utf8(body[1..mime_end].to_vec()).ok()?;
            let kind = *body.get(mime_end + 1)?;
            Some((mime, kind))
        })
        .collect()
}

fn gif_bytes() -> Vec<u8> {
    b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;"
        .to_vec()
}

fn bmp_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&58u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&1i32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

fn webp_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(b"VP8L");
    out.extend_from_slice(&10u32.to_le_bytes());
    out.extend_from_slice(&[0x2f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    out
}

// ---------------------------------------------------------------------- tests

#[test]
fn read_flac_populates_all_seven_fields_from_vorbis_comments() {
    let dir = temp_dir("read-flac");
    let path = dir.join("track.flac");
    let expected = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", expected.artist.as_str()),
            ("TITLE", expected.title.as_str()),
            ("ALBUM", expected.album.as_str()),
            ("DATE", expected.year.as_str()),
            ("TRACKNUMBER", expected.track.as_str()),
            ("COMMENT", expected.comment.as_str()),
            ("GENRE", expected.genre.as_str()),
        ],
        None,
    );

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, expected);
    assert!(snapshot.cover.is_none());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_mp3_populates_all_seven_fields_from_id3_frames() {
    let dir = temp_dir("read-mp3");
    let path = dir.join("track.mp3");
    let expected = full_metadata();
    write_mp3(&path, &standard_mp3_frames(&expected));

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, expected);
    assert!(snapshot.cover.is_none());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_untagged_file_leaves_fields_empty_and_has_no_phantom_title() {
    let dir = temp_dir("untagged");
    let path = dir.join("03 - Something.flac");
    untagged_flac(&path);

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(
        snapshot.metadata,
        Metadata {
            artist: String::new(),
            title: String::new(),
            album: String::new(),
            year: String::new(),
            track: String::new(),
            comment: String::new(),
            genre: String::new(),
        }
    );
    assert!(snapshot.cover.is_none());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_reads_the_file_instead_of_cached_playlist_rows() {
    let dir = temp_dir("disk-not-cache");
    let path = dir.join("song.flac");
    let before = metadata("Old Artist", "Old Title", "Old Album");
    write_flac(
        &path,
        &[
            ("ARTIST", before.artist.as_str()),
            ("TITLE", before.title.as_str()),
            ("ALBUM", before.album.as_str()),
            ("GENRE", before.genre.as_str()),
        ],
        None,
    );
    let _ = read_track(&path).unwrap();

    let after = metadata("New Artist", "New Title", "New Album");
    tags::write(&path, &after, CoverEdit::Keep).unwrap();

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, after);
    let track = read_track(&path).unwrap();
    assert_eq!(track.artist, after.artist);
    assert_eq!(track.title, after.title);
    assert_eq!(track.album, after.album);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn opening_the_editor_never_writes_to_the_file() {
    let dir = temp_dir("read-only");
    let path = dir.join("song.flac");
    let image = png_bytes(8, 8, [10, 20, 30, 255]);
    write_flac(
        &path,
        &[("ARTIST", "Artist"), ("TITLE", "Title")],
        Some(("image/png", image.as_slice())),
    );
    let before = fs::read(&path).unwrap();
    let names = listing(&dir);

    let _ = tags::read(&path).unwrap();
    let _ = load_cover(&path);

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(listing(&dir), names);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_missing_path_is_an_error_without_panicking() {
    let dir = temp_dir("missing");
    let missing = dir.join("not-there.flac");
    assert!(tags::read(&missing).is_err());

    let healthy = dir.join("healthy.wav");
    write_wav(&healthy, 1);
    let tracks = scan(&[dir.clone(), missing]);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].path, healthy);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_corrupt_file_does_not_panic_and_scan_still_skips_it() {
    let dir = temp_dir("corrupt");
    let broken = dir.join("broken.mp3");
    fs::write(&broken, b"nope").unwrap();
    let healthy = dir.join("healthy.wav");
    write_wav(&healthy, 1);

    if let Ok(snapshot) = tags::read(&broken) {
        assert_eq!(snapshot.metadata, Metadata::default());
        assert!(snapshot.cover.is_none());
    }

    let tracks = scan(std::slice::from_ref(&dir));
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].path, healthy);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_preserves_non_ascii_and_punctuation() {
    let dir = temp_dir("unicode");
    let path = dir.join("track.flac");
    let expected = Metadata {
        artist: "Кино & \"ДДТ\"  test".to_string(),
        title: "日本語のタイトル  'quoted'".to_string(),
        album: "Álbum — 2024".to_string(),
        year: "2024".to_string(),
        track: "7".to_string(),
        comment: "line one  line two & more".to_string(),
        genre: "Рок".to_string(),
    };
    write_flac(
        &path,
        &[
            ("ARTIST", expected.artist.as_str()),
            ("TITLE", expected.title.as_str()),
            ("ALBUM", expected.album.as_str()),
            ("DATE", expected.year.as_str()),
            ("TRACKNUMBER", expected.track.as_str()),
            ("COMMENT", expected.comment.as_str()),
            ("GENRE", expected.genre.as_str()),
        ],
        None,
    );

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, expected);

    let mp3 = dir.join("track.mp3");
    write_mp3(&mp3, &standard_mp3_frames(&expected));
    let snapshot = tags::read(&mp3).unwrap();
    assert_eq!(snapshot.metadata, expected);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_surfaces_year_and_date_variants_verbatim() {
    let dir = temp_dir("dates");

    let year_flac = dir.join("year.flac");
    write_flac(&year_flac, &[("DATE", "1998")], None);
    let snapshot = tags::read(&year_flac).unwrap();
    assert_eq!(snapshot.metadata.year, "1998");

    let full_date_flac = dir.join("date.flac");
    write_flac(&full_date_flac, &[("DATE", "2020-05-17")], None);
    let snapshot = tags::read(&full_date_flac).unwrap();
    assert_eq!(snapshot.metadata.year, "2020-05-17");

    let legacy_mp3 = dir.join("year.mp3");
    write_mp3(&legacy_mp3, &[id3_text("TYER", "1994")]);
    let snapshot = tags::read(&legacy_mp3).unwrap();
    assert_eq!(snapshot.metadata.year, "1994");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_keeps_track_number_and_total() {
    let dir = temp_dir("track-number");

    let plain = dir.join("plain.flac");
    write_flac(&plain, &[("TRACKNUMBER", "3")], None);
    let plain_snapshot = tags::read(&plain).unwrap();
    assert_eq!(plain_snapshot.metadata.track, "3");

    let with_total = dir.join("total.flac");
    write_flac(&with_total, &[("TRACKNUMBER", "3/12")], None);
    let total_snapshot = tags::read(&with_total).unwrap();
    assert_eq!(total_snapshot.metadata.track, "3/12");

    tags::write(&with_total, &total_snapshot.metadata, CoverEdit::Keep).unwrap();
    let saved = tags::read(&with_total).unwrap();
    assert_eq!(saved.metadata.track, "3/12");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_round_trips_all_seven_fields_on_flac_and_is_idempotent() {
    let dir = temp_dir("write-flac");
    let path = dir.join("song.flac");
    untagged_flac(&path);
    let expected = full_metadata();

    tags::write(&path, &expected, CoverEdit::Keep).unwrap();
    let first = tags::read(&path).unwrap().metadata;
    assert_eq!(first, expected);

    tags::write(&path, &expected, CoverEdit::Keep).unwrap();
    let second = tags::read(&path).unwrap().metadata;
    assert_eq!(second, first);

    for key in [
        "ARTIST",
        "TITLE",
        "ALBUM",
        "DATE",
        "TRACKNUMBER",
        "COMMENT",
        "GENRE",
    ] {
        assert!(
            comment_count(&path, key) <= 1,
            "{key} was duplicated after re-saving"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_round_trips_all_seven_fields_on_mp3_and_is_idempotent() {
    let dir = temp_dir("write-mp3");
    let path = dir.join("song.mp3");
    untagged_mp3(&path);
    let expected = full_metadata();

    tags::write(&path, &expected, CoverEdit::Keep).unwrap();
    let first = tags::read(&path).unwrap().metadata;
    assert_eq!(first, expected);

    tags::write(&path, &expected, CoverEdit::Keep).unwrap();
    let second = tags::read(&path).unwrap().metadata;
    assert_eq!(second, first);

    let ids = id3_frame_ids(&path);
    for id in ["TPE1", "TIT2", "TALB", "TRCK", "COMM", "TCON"] {
        assert_eq!(
            ids.iter().filter(|frame| frame.as_str() == id).count(),
            1,
            "{id} was duplicated after re-saving"
        );
    }
    assert!(
        ids.iter()
            .filter(|frame| frame.as_str() == "TYER" || frame.as_str() == "TDRC")
            .count()
            <= 1,
        "the date frame was duplicated after re-saving"
    );
    assert_eq!(
        count_subslice(&fs::read(&path).unwrap(), b"ID3"),
        1,
        "more than one ID3 tag revision is present"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn playlist_row_reflects_saved_tags() {
    let dir = temp_dir("row-refresh");
    let path = dir.join("song.flac");
    let before = metadata("Old", "Old Title", "Old Album");
    write_flac(
        &path,
        &[
            ("ARTIST", before.artist.as_str()),
            ("TITLE", before.title.as_str()),
            ("ALBUM", before.album.as_str()),
        ],
        None,
    );
    let original = read_track(&path).unwrap();

    let changed = Metadata {
        artist: "New Artist".to_string(),
        title: "New Title".to_string(),
        album: "New Album".to_string(),
        year: "2001".to_string(),
        track: "9".to_string(),
        comment: "changed".to_string(),
        genre: "Jazz".to_string(),
    };
    tags::write(&path, &changed, CoverEdit::Keep).unwrap();

    let track = read_track(&path).unwrap();
    assert_eq!(track.artist, changed.artist);
    assert_eq!(track.title, changed.title);
    assert_eq!(track.album, changed.album);
    assert!((track.duration - original.duration).abs() < 0.01);
    assert_eq!(track.sample_rate, original.sample_rate);
    assert_eq!(track.channels, original.channels);
    assert_eq!(track.codec, original.codec);
    assert!(track.bitrate_kbps > 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn saving_tags_and_cover_leaves_audio_stream_intact() {
    let dir = temp_dir("audio-intact");
    let path = dir.join("song.flac");
    let before_meta = metadata("Artist", "Title", "Album");
    write_flac(
        &path,
        &[
            ("ARTIST", before_meta.artist.as_str()),
            ("TITLE", before_meta.title.as_str()),
        ],
        None,
    );
    let before = read_track(&path).unwrap();
    let cover = png_bytes(12, 12, [200, 10, 10, 255]);

    tags::write(&path, &full_metadata(), CoverEdit::Set(cover)).unwrap();

    let tracks = scan(std::slice::from_ref(&dir));
    assert_eq!(tracks.len(), 1);
    let after = &tracks[0];
    assert_eq!(after.path, path);
    assert!((after.duration - before.duration).abs() < 0.01);
    assert_eq!(after.sample_rate, before.sample_rate);
    assert_eq!(after.channels, before.channels);
    assert_eq!(after.codec, before.codec);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn clearing_fields_removes_the_tags() {
    let dir = temp_dir("clear-fields");
    let path = dir.join("03 - Song.flac");
    let seeded = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", seeded.artist.as_str()),
            ("TITLE", seeded.title.as_str()),
            ("ALBUM", seeded.album.as_str()),
            ("DATE", seeded.year.as_str()),
            ("TRACKNUMBER", seeded.track.as_str()),
            ("COMMENT", seeded.comment.as_str()),
            ("GENRE", seeded.genre.as_str()),
        ],
        None,
    );

    let mut cleared = seeded.clone();
    cleared.album.clear();
    cleared.comment.clear();
    tags::write(&path, &cleared, CoverEdit::Keep).unwrap();
    let snapshot = tags::read(&path).unwrap();
    assert!(snapshot.metadata.album.is_empty());
    assert!(snapshot.metadata.comment.is_empty());
    assert_eq!(read_track(&path).unwrap().display_album(), "Unknown Album");

    let mut cleared_title = cleared;
    cleared_title.title.clear();
    tags::write(&path, &cleared_title, CoverEdit::Keep).unwrap();
    let snapshot = tags::read(&path).unwrap();
    assert!(snapshot.metadata.album.is_empty());
    assert!(snapshot.metadata.comment.is_empty());
    assert!(snapshot.metadata.title.is_empty());
    let track = read_track(&path).unwrap();
    assert_eq!(track.title, "03 - Song");
    assert_eq!(track.display_album(), "Unknown Album");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn saving_preserves_tags_the_editor_does_not_show() {
    let dir = temp_dir("extra-tags");
    let path = dir.join("song.flac");
    write_flac(
        &path,
        &[
            ("ARTIST", "Artist"),
            ("TITLE", "Title"),
            ("ALBUM", "Album"),
            ("ALBUMARTIST", "Various Artists"),
            ("DISCNUMBER", "2"),
            ("DISCTOTAL", "3"),
            (
                "MUSICBRAINZ_TRACKID",
                "11111111-2222-3333-4444-555555555555",
            ),
            ("CUSTOMTAG", "keep me"),
        ],
        None,
    );

    tags::write(&path, &full_metadata(), CoverEdit::Keep).unwrap();

    let comments = flac_comments(&path);
    for (key, value) in [
        ("ALBUMARTIST", "Various Artists"),
        ("DISCNUMBER", "2"),
        ("DISCTOTAL", "3"),
        (
            "MUSICBRAINZ_TRACKID",
            "11111111-2222-3333-4444-555555555555",
        ),
        ("CUSTOMTAG", "keep me"),
    ] {
        assert!(
            comments
                .iter()
                .any(|(name, found)| name == key && found == value),
            "{key} was dropped or changed"
        );
    }

    let mp3 = dir.join("song.mp3");
    let mut frames = standard_mp3_frames(&full_metadata());
    frames.push(id3_text("TPE2", "Various Artists"));
    frames.push(id3_text("TPOS", "2/3"));
    frames.push(id3_txxx("CUSTOMTAG", "keep me"));
    write_mp3(&mp3, &frames);
    tags::write(&mp3, &full_metadata(), CoverEdit::Keep).unwrap();
    let frames = id3_frames(&mp3);
    for (id, expected) in [
        ("TPE2", "Various Artists"),
        ("TPOS", "2/3"),
        ("TXXX", "keep me"),
    ] {
        let body = frames
            .iter()
            .find(|(frame_id, _)| frame_id == id)
            .map(|(_, body)| body.as_slice())
            .unwrap_or_else(|| panic!("{id} was dropped from the MP3"));
        assert!(
            body_contains_text(body, expected),
            "{id} was changed from {expected:?}"
        );
    }
    let txxx = frames
        .iter()
        .find(|(frame_id, _)| frame_id == "TXXX")
        .map(|(_, body)| body.as_slice())
        .expect("TXXX frame");
    assert!(
        body_contains_text(txxx, "CUSTOMTAG"),
        "the custom tag key was lost"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_container_is_refused_or_round_trips_without_damage() {
    let dir = temp_dir("wav");
    let path = dir.join("tone.wav");
    write_wav(&path, 1);
    let before = fs::read(&path).unwrap();
    let expected = full_metadata();

    match tags::write(&path, &expected, CoverEdit::Keep) {
        Ok(()) => {
            let snapshot = tags::read(&path).unwrap();
            assert_eq!(snapshot.metadata, expected);
            assert_eq!(listing(&dir), vec!["tone.wav".to_string()]);
            assert!(read_track(&path).is_ok());
        }
        Err(_) => {
            assert_eq!(fs::read(&path).unwrap(), before);
            assert_eq!(listing(&dir), vec!["tone.wav".to_string()]);
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failed_save_leaves_file_intact_and_no_temp_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("failed-save");
    let path = dir.join("song.flac");
    untagged_flac(&path);
    let before = fs::read(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();

    let result = tags::write(&path, &full_metadata(), CoverEdit::Keep);
    assert!(result.is_err(), "saving over a read-only file must fail");
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(listing(&dir), vec!["song.flac".to_string()]);

    let locked = dir.join("locked");
    fs::create_dir_all(&locked).unwrap();
    let locked_path = locked.join("song.flac");
    untagged_flac(&locked_path);
    let locked_before = fs::read(&locked_path).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

    let result = tags::write(&locked_path, &full_metadata(), CoverEdit::Keep);
    assert!(
        result.is_err(),
        "saving into a read-only directory must fail"
    );
    assert_eq!(fs::read(&locked_path).unwrap(), locked_before);
    assert_eq!(listing(&locked), vec!["song.flac".to_string()]);

    let _ = fs::set_permissions(&locked, fs::Permissions::from_mode(0o755));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn saving_never_moves_renames_or_duplicates_the_file() {
    let dir = temp_dir("same-path");
    let path = dir.join("song.flac");
    untagged_flac(&path);
    fs::write(dir.join("notes.txt"), b"sibling").unwrap();
    let names = listing(&dir);

    tags::write(&path, &full_metadata(), CoverEdit::Keep).unwrap();

    assert!(path.is_file());
    assert_eq!(
        path.extension().and_then(|value| value.to_str()),
        Some("flac")
    );
    assert_eq!(listing(&dir), names);
    let paths = collect_audio_paths(std::slice::from_ref(&dir));
    assert_eq!(paths, vec![path]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_succeeds_while_file_is_open_for_reading() {
    let dir = temp_dir("open-handle");
    let path = dir.join("song.flac");
    untagged_flac(&path);
    let mut handle = fs::File::open(&path).unwrap();
    let expected = full_metadata();

    tags::write(&path, &expected, CoverEdit::Keep).unwrap();

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, expected);
    let mut bytes = Vec::new();
    handle.read_to_end(&mut bytes).unwrap();
    assert!(bytes.len() > 4, "open handle was truncated to zero bytes");
    assert_eq!(&bytes[..4], b"fLaC");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dismissing_without_saving_writes_nothing() {
    use crate::ui::metadata_overlay::{apply_text_key, field_value_mut};

    let dir = temp_dir("dismiss");
    let path = dir.join("song.flac");
    let seeded = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", seeded.artist.as_str()),
            ("TITLE", seeded.title.as_str()),
            ("ALBUM", seeded.album.as_str()),
            ("DATE", seeded.year.as_str()),
            ("TRACKNUMBER", seeded.track.as_str()),
            ("COMMENT", seeded.comment.as_str()),
            ("GENRE", seeded.genre.as_str()),
        ],
        None,
    );
    let before = fs::read(&path).unwrap();
    let names = listing(&dir);

    // Editing the in-memory form and closing it without saving leaves the file
    // untouched; Escape is bound to CloseOverlay in the shortcut test.
    let mut snapshot = tags::read(&path).unwrap();
    let title = field_value_mut(&mut snapshot.metadata, 1).unwrap();
    let edited = apply_text_key(title, "x", Some("!")).unwrap();
    *title = edited;
    assert_ne!(snapshot.metadata.title, seeded.title);
    drop(snapshot);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(listing(&dir), names);

    // Opening and closing the form untouched also writes nothing.
    let _ = tags::read(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(listing(&dir), names);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn invalid_field_input_never_corrupts_the_file() {
    let dir = temp_dir("invalid-fields");
    let path = dir.join("song.flac");
    let base = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", base.artist.as_str()),
            ("TITLE", base.title.as_str()),
            ("ALBUM", base.album.as_str()),
            ("DATE", base.year.as_str()),
            ("TRACKNUMBER", base.track.as_str()),
            ("COMMENT", base.comment.as_str()),
            ("GENRE", base.genre.as_str()),
        ],
        None,
    );

    let cases: [(&str, Metadata); 5] = [
        (
            "track abc",
            Metadata {
                track: "abc".to_string(),
                ..base.clone()
            },
        ),
        (
            "track -1",
            Metadata {
                track: "-1".to_string(),
                ..base.clone()
            },
        ),
        (
            "track total",
            Metadata {
                track: "3/12".to_string(),
                ..base.clone()
            },
        ),
        (
            "date junk",
            Metadata {
                year: "not a date".to_string(),
                ..base.clone()
            },
        ),
        (
            "long comment",
            Metadata {
                comment: "x".repeat(10_000),
                ..base.clone()
            },
        ),
    ];

    for (label, candidate) in cases {
        let before = fs::read(&path).unwrap();
        let result = tags::write(&path, &candidate, CoverEdit::Keep);
        if result.is_err() {
            assert_eq!(
                fs::read(&path).unwrap(),
                before,
                "{label}: a failed save changed the file"
            );
            assert!(
                read_track(&path).is_ok(),
                "{label}: the file no longer decodes"
            );
            continue;
        }

        let saved = tags::read(&path).unwrap().metadata;
        if candidate.artist == base.artist {
            assert_eq!(saved.artist, base.artist, "{label}");
        }
        if candidate.title == base.title {
            assert_eq!(saved.title, base.title, "{label}");
        }
        if candidate.album == base.album {
            assert_eq!(saved.album, base.album, "{label}");
        }
        if candidate.year == base.year {
            assert_eq!(saved.year, base.year, "{label}");
        }
        if candidate.track == base.track {
            assert_eq!(saved.track, base.track, "{label}");
        }
        if candidate.comment == base.comment {
            assert_eq!(saved.comment, base.comment, "{label}");
        }
        if candidate.genre == base.genre {
            assert_eq!(saved.genre, base.genre, "{label}");
        }
        assert!(
            read_track(&path).is_ok(),
            "{label}: the file no longer decodes"
        );
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_read_returns_jpeg_and_png_front_cover_data() {
    let dir = temp_dir("cover-read");

    let jpeg_path = dir.join("jpeg.flac");
    let jpeg = jpeg_bytes(17, 11, [250, 20, 20, 255]);
    write_flac(&jpeg_path, &[], Some(("image/jpeg", jpeg.as_slice())));
    let snapshot = tags::read(&jpeg_path).unwrap();
    let bytes = snapshot.cover.expect("embedded JPEG cover");
    assert!(!bytes.is_empty());
    assert_eq!(bytes, jpeg);
    assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Jpeg);
    assert_eq!(flac_picture_types(&jpeg_path), vec![3]);
    assert_eq!(
        flac_picture_mimes(&jpeg_path),
        vec!["image/jpeg".to_string()]
    );
    let cover = load_cover(&jpeg_path).expect("decoded JPEG cover");
    assert_eq!(cover.image.dimensions(), (17, 11));
    assert_eq!(cover.image, decode(&jpeg));

    let png_path = dir.join("png.mp3");
    let png = png_bytes(13, 9, [10, 220, 40, 255]);
    write_mp3(&png_path, &[id3_apic("image/png", png.as_slice())]);
    let snapshot = tags::read(&png_path).unwrap();
    let bytes = snapshot.cover.expect("embedded PNG cover");
    assert!(!bytes.is_empty());
    assert_eq!(bytes, png);
    assert_eq!(image::guess_format(&bytes).unwrap(), ImageFormat::Png);
    assert!(id3_frame_ids(&png_path).iter().any(|frame| frame == "APIC"));
    assert_eq!(
        id3_apic_details(&png_path),
        vec![("image/png".to_string(), 3)]
    );
    let cover = load_cover(&png_path).expect("decoded PNG cover");
    assert_eq!(cover.image.dimensions(), (13, 9));
    assert_eq!(cover.image, decode(&png));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_add_embeds_picture_without_creating_folder_image() {
    let dir = temp_dir("cover-add");
    let path = dir.join("song.flac");
    let seeded = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", seeded.artist.as_str()),
            ("TITLE", seeded.title.as_str()),
            ("ALBUM", seeded.album.as_str()),
            ("DATE", seeded.year.as_str()),
            ("TRACKNUMBER", seeded.track.as_str()),
            ("COMMENT", seeded.comment.as_str()),
            ("GENRE", seeded.genre.as_str()),
        ],
        None,
    );
    let before = read_track(&path).unwrap();
    let png = png_bytes(19, 15, [30, 60, 200, 255]);

    tags::write(&path, &seeded, CoverEdit::Set(png.clone())).unwrap();

    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, seeded);
    assert_eq!(snapshot.cover.as_deref(), Some(png.as_slice()));
    let cover = load_cover(&path).expect("embedded cover");
    assert_eq!(cover.image.dimensions(), (19, 15));
    assert_eq!(cover.image, decode(&png));
    assert_eq!(flac_picture_types(&path), vec![3]);
    assert_eq!(listing(&dir), vec!["song.flac".to_string()]);

    let after = read_track(&path).unwrap();
    assert!((after.duration - before.duration).abs() < 0.01);
    assert_eq!(after.sample_rate, before.sample_rate);
    assert_eq!(after.channels, before.channels);
    assert_eq!(after.codec, before.codec);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_replace_leaves_exactly_one_picture() {
    let dir = temp_dir("cover-replace");
    let path = dir.join("song.flac");
    let old = png_bytes(8, 8, [255, 0, 0, 255]);
    let new = png_bytes(10, 12, [0, 255, 0, 255]);
    let seeded = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", seeded.artist.as_str()),
            ("TITLE", seeded.title.as_str()),
            ("ALBUM", seeded.album.as_str()),
            ("DATE", seeded.year.as_str()),
            ("TRACKNUMBER", seeded.track.as_str()),
            ("COMMENT", seeded.comment.as_str()),
            ("GENRE", seeded.genre.as_str()),
        ],
        Some(("image/png", old.as_slice())),
    );
    let before = read_track(&path).unwrap();

    tags::write(&path, &seeded, CoverEdit::Set(new.clone())).unwrap();

    assert_eq!(flac_picture_types(&path).len(), 1);
    let snapshot = tags::read(&path).unwrap();
    assert_eq!(snapshot.metadata, seeded);
    assert_eq!(snapshot.cover.as_deref(), Some(new.as_slice()));
    assert!(!contains_subslice(&fs::read(&path).unwrap(), &old));
    let after = read_track(&path).unwrap();
    assert!((after.duration - before.duration).abs() < 0.01);
    assert_eq!(after.sample_rate, before.sample_rate);
    assert_eq!(after.channels, before.channels);
    assert_eq!(after.codec, before.codec);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_delete_removes_embedded_picture_and_restores_folder_fallback() {
    let dir = temp_dir("cover-delete");
    let with_folder = dir.join("with-folder");
    let without_folder = dir.join("without-folder");
    fs::create_dir_all(&with_folder).unwrap();
    fs::create_dir_all(&without_folder).unwrap();

    let embedded = png_bytes(6, 6, [10, 10, 10, 255]);
    let folder_image = jpeg_bytes(14, 14, [200, 200, 20, 255]);
    let seeded = full_metadata();
    let comments = [
        ("ARTIST", seeded.artist.as_str()),
        ("TITLE", seeded.title.as_str()),
        ("ALBUM", seeded.album.as_str()),
        ("DATE", seeded.year.as_str()),
        ("TRACKNUMBER", seeded.track.as_str()),
        ("COMMENT", seeded.comment.as_str()),
        ("GENRE", seeded.genre.as_str()),
    ];

    let path = with_folder.join("song.flac");
    write_flac(&path, &comments, Some(("image/png", embedded.as_slice())));
    fs::write(with_folder.join("cover.jpg"), &folder_image).unwrap();
    let before = read_track(&path).unwrap();
    tags::write(&path, &seeded, CoverEdit::Remove).unwrap();
    assert!(tags::read(&path).unwrap().cover.is_none());
    let cover = load_cover(&path).expect("folder cover fallback");
    assert_eq!(cover.image.dimensions(), (14, 14));
    assert_eq!(cover.image, decode(&folder_image));
    let after = read_track(&path).unwrap();
    assert!((after.duration - before.duration).abs() < 0.01);
    assert_eq!(after.sample_rate, before.sample_rate);
    assert_eq!(after.channels, before.channels);
    assert_eq!(after.codec, before.codec);

    let quiet = without_folder.join("song.flac");
    write_flac(&quiet, &comments, Some(("image/png", embedded.as_slice())));
    let quiet_before = read_track(&quiet).unwrap();
    tags::write(&quiet, &seeded, CoverEdit::Remove).unwrap();
    assert!(tags::read(&quiet).unwrap().cover.is_none());
    assert!(load_cover(&quiet).is_none());
    assert_eq!(tags::read(&quiet).unwrap().metadata, seeded);
    let quiet_after = read_track(&quiet).unwrap();
    assert!((quiet_after.duration - quiet_before.duration).abs() < 0.01);
    assert_eq!(quiet_after.sample_rate, quiet_before.sample_rate);
    assert_eq!(quiet_after.channels, quiet_before.channels);
    assert_eq!(quiet_after.codec, quiet_before.codec);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_add_on_existing_picture_never_yields_two() {
    let dir = temp_dir("cover-add-existing");
    let path = dir.join("song.flac");
    let first = png_bytes(8, 8, [255, 80, 80, 255]);
    let second = png_bytes(12, 12, [80, 80, 255, 255]);
    let seeded = full_metadata();
    write_flac(&path, &[], Some(("image/png", first.as_slice())));
    let before = fs::read(&path).unwrap();

    match tags::write(&path, &seeded, CoverEdit::Set(second.clone())) {
        Ok(()) => {
            assert_eq!(flac_picture_types(&path).len(), 1);
            let snapshot = tags::read(&path).unwrap();
            assert_eq!(snapshot.metadata, seeded);
            assert_eq!(snapshot.cover.as_deref(), Some(second.as_slice()));
            assert_eq!(load_cover(&path).unwrap().image, decode(&second));
        }
        Err(_) => {
            assert_eq!(flac_picture_types(&path).len(), 1);
            assert_eq!(fs::read(&path).unwrap(), before);
            let snapshot = tags::read(&path).unwrap();
            assert_eq!(snapshot.cover.as_deref(), Some(first.as_slice()));
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cover_add_refuses_unsupported_or_corrupt_image_without_damage() {
    let dir = temp_dir("cover-refuse");
    let path = dir.join("song.flac");
    let existing = png_bytes(8, 8, [20, 40, 60, 255]);
    let seeded = full_metadata();
    write_flac(
        &path,
        &[
            ("ARTIST", seeded.artist.as_str()),
            ("TITLE", seeded.title.as_str()),
            ("ALBUM", seeded.album.as_str()),
            ("DATE", seeded.year.as_str()),
            ("TRACKNUMBER", seeded.track.as_str()),
            ("COMMENT", seeded.comment.as_str()),
            ("GENRE", seeded.genre.as_str()),
        ],
        Some(("image/png", existing.as_slice())),
    );
    let before_bytes = fs::read(&path).unwrap();
    let before_track = read_track(&path).unwrap();

    for (label, candidate) in [
        ("gif", gif_bytes()),
        ("bmp", bmp_bytes()),
        ("webp", webp_bytes()),
        ("garbage", vec![0xab; 32]),
    ] {
        let result = tags::write(&path, &seeded, CoverEdit::Set(candidate));
        assert!(result.is_err(), "{label} image was accepted as a cover");
        assert_eq!(
            fs::read(&path).unwrap(),
            before_bytes,
            "{label}: a refused cover changed the file"
        );
        assert_eq!(listing(&dir), vec!["song.flac".to_string()], "{label}");
        let snapshot = tags::read(&path).unwrap();
        assert_eq!(snapshot.metadata, seeded, "{label}");
        assert_eq!(
            snapshot.cover.as_deref(),
            Some(existing.as_slice()),
            "{label}"
        );
        let after_track = read_track(&path).unwrap();
        assert!((after_track.duration - before_track.duration).abs() < 0.01);
        assert_eq!(after_track.sample_rate, before_track.sample_rate);
        assert_eq!(after_track.channels, before_track.channels);
        assert_eq!(after_track.codec, before_track.codec);
        assert_eq!(flac_picture_types(&path).len(), 1, "{label}");
    }

    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- CH-25 restore

fn restored_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    read_tracks(paths)
        .into_iter()
        .map(|track| track.path)
        .collect()
}

#[test]
fn ch25_restoring_a_playlist_keeps_the_saved_order_instead_of_sorting_it() {
    let dir = temp_dir("ch25-restore-order");
    let a = dir.join("a.wav");
    let b = dir.join("b.wav");
    let c = dir.join("c.wav");
    write_wav(&a, 1);
    write_wav(&b, 1);
    write_wav(&c, 1);

    let saved = vec![c.clone(), a.clone(), b.clone()];
    let restored = restored_paths(&saved);
    assert_eq!(restored, saved);

    let scanned = collect_audio_paths(std::slice::from_ref(&dir));
    assert_eq!(scanned, vec![a.clone(), b.clone(), c.clone()]);
    assert_ne!(
        restored, scanned,
        "restoring a playlist must not re-sort it through the folder scan"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_restoring_a_playlist_drops_missing_paths_and_keeps_survivors_in_order() {
    let dir = temp_dir("ch25-restore-missing");
    let a = dir.join("a.wav");
    let c = dir.join("c.wav");
    write_wav(&a, 1);
    write_wav(&c, 1);
    let gone = dir.join("gone.wav");
    let folder = dir.join("folder");
    fs::create_dir_all(&folder).unwrap();

    assert_eq!(
        restored_paths(&[c.clone(), gone, a.clone()]),
        vec![c.clone(), a.clone()]
    );
    assert_eq!(
        restored_paths(&[c.clone(), folder, a.clone()]),
        vec![c, a],
        "a directory in the saved list is skipped without emptying the playlist"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_restoring_a_playlist_skips_unreadable_files_without_aborting() {
    let dir = temp_dir("ch25-restore-broken");
    let broken = dir.join("broken.mp3");
    let a = dir.join("a.wav");
    fs::write(&broken, b"garbage bytes").unwrap();
    write_wav(&a, 1);

    assert_eq!(
        restored_paths(&[broken, a.clone()]),
        vec![a],
        "an unreadable file is skipped and the rest of the playlist survives"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_each_playlist_restores_independently_and_can_share_a_path() {
    use crate::settings::{PlayerState, PlaylistState};

    let dir = temp_dir("ch25-restore-per-playlist");
    let shared = dir.join("shared.wav");
    let x = dir.join("x.wav");
    let y = dir.join("y.wav");
    write_wav(&shared, 1);
    write_wav(&x, 1);
    write_wav(&y, 1);

    let first = vec![y.clone(), shared.clone(), x.clone()];
    let second = vec![x.clone(), y.clone(), shared.clone()];
    let state = PlayerState {
        playlists: vec![
            PlaylistState {
                name: "Default".to_string(),
                tracks: first.clone(),
                ..Default::default()
            },
            PlaylistState {
                name: "Road".to_string(),
                tracks: second.clone(),
                ..Default::default()
            },
        ],
        active: 0,
        ..Default::default()
    };
    state.save(&dir).unwrap();
    let loaded = PlayerState::load(&dir);

    let restored_first = restored_paths(&loaded.playlists[0].tracks);
    let restored_second = restored_paths(&loaded.playlists[1].tracks);
    assert_eq!(restored_first, first);
    assert_eq!(restored_second, second);
    assert_ne!(restored_first, restored_second);
    assert!(restored_first.contains(&shared));
    assert!(restored_second.contains(&shared));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_an_empty_saved_playlist_stays_empty() {
    use crate::settings::{PlayerState, PlaylistState};

    let dir = temp_dir("ch25-restore-empty");
    let a = dir.join("a.wav");
    let c = dir.join("c.wav");
    write_wav(&a, 1);
    write_wav(&c, 1);

    let state = PlayerState {
        playlists: vec![
            PlaylistState {
                name: "Default".to_string(),
                tracks: vec![c.clone(), a.clone()],
                ..Default::default()
            },
            PlaylistState {
                name: "Road".to_string(),
                tracks: Vec::new(),
                ..Default::default()
            },
        ],
        active: 0,
        ..Default::default()
    };
    state.save(&dir).unwrap();
    let loaded = PlayerState::load(&dir);

    assert!(loaded.playlists[1].tracks.is_empty());
    assert!(restored_paths(&loaded.playlists[1].tracks).is_empty());
    assert_eq!(restored_paths(&loaded.playlists[0].tracks), vec![c, a]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ch25_scan_skips_a_broken_file_without_aborting_the_import() {
    let dir = temp_dir("ch25-scan-broken");
    let valid = dir.join("valid.wav");
    let broken = dir.join("broken.mp3");
    write_wav(&valid, 1);
    fs::write(&broken, b"not an mp3").unwrap();

    let tracks = scan(std::slice::from_ref(&dir));
    let paths: Vec<_> = tracks.into_iter().map(|track| track.path).collect();
    assert_eq!(paths, vec![valid]);

    let _ = fs::remove_dir_all(&dir);
}
