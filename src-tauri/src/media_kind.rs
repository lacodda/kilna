//! What a media file is - a track, a picture, a video - read from the file
//! where its name cannot say (v0.177, wish 8223 p.4).
//!
//! A name says enough for most files: an `.mp3` plays, a `.png` is a
//! picture. A video container does not: an `.mp4` a generator saves may hold
//! a picture track and sound, or sound alone - a track handed over in a box
//! made for videos. Such a file is opened and its tracks are read: one with
//! sound and no picture is a track, not a video.
//!
//! The tracks are read from the container's own index - the `hdlr` boxes of
//! an ISO media file (`.mp4`, `.mov`, `.m4v`) and the `TrackType` of a
//! Matroska one (`.mkv`, `.webm`) - by walking box and element headers, a few
//! small reads, never the media itself. A file that does not read that way
//! (an `.avi`, a broken download) is what its name says.
//!
//! One list of extensions for the whole application: the matcher, the
//! catalogue's media chips, the armed receiver and the roles a file is taken
//! as all read them here.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// What a media file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Audio,
    Image,
    Video,
    Other,
}

impl MediaKind {
    /// The word the window and the matcher's table read.
    pub fn word(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Image => "image",
            Self::Video => "video",
            Self::Other => "other",
        }
    }
}

/// The extensions of a track.
pub const AUDIO: [&str; 7] = ["mp3", "wav", "flac", "m4a", "ogg", "aac", "opus"];
/// The extensions of a picture.
pub const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "avif"];
/// The extensions of a video - a container that may turn out to hold sound
/// alone.
pub const VIDEOS: [&str; 5] = ["mp4", "mov", "webm", "mkv", "avi"];

/// The extension of a path or a name, lower case.
pub fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

/// What a file of this name is, by its extension alone.
pub fn by_name(name: &str) -> MediaKind {
    let ext = extension(name);
    if AUDIO.contains(&ext.as_str()) {
        MediaKind::Audio
    } else if PICTURES.contains(&ext.as_str()) {
        MediaKind::Image
    } else if VIDEOS.contains(&ext.as_str()) {
        MediaKind::Video
    } else {
        MediaKind::Other
    }
}

/// What the file at `path` is: by its name, and for a video container by the
/// tracks it holds - sound and no picture make it a track.
pub fn of_file(path: &Path) -> MediaKind {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    match by_name(name) {
        MediaKind::Video => match tracks(path) {
            Some(Tracks {
                picture: false,
                sound: true,
            }) => MediaKind::Audio,
            _ => MediaKind::Video,
        },
        kind => kind,
    }
}

/// What a container holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tracks {
    pub picture: bool,
    pub sound: bool,
}

/// The tracks of an ISO media or a Matroska file; none when it is neither,
/// or does not read.
pub fn tracks(path: &Path) -> Option<Tracks> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut head = [0u8; 4];
    file.read_exact(&mut head).ok()?;
    file.seek(SeekFrom::Start(0)).ok()?;
    if head == EBML_HEADER {
        matroska(&mut file, length)
    } else {
        iso(&mut file, length)
    }
}

/// How many headers a walk reads at most: a file that never ends its boxes
/// is not walked forever.
const MOST_STEPS: usize = 4096;

// ---- ISO base media (mp4, mov, m4v) ----

/// One box's header: its type, where its body begins and where it ends.
fn iso_box(file: &mut File, at: u64, end: u64) -> Option<([u8; 4], u64, u64)> {
    if at + 8 > end {
        return None;
    }
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header).ok()?;
    let size = u64::from(u32::from_be_bytes([
        header[0], header[1], header[2], header[3],
    ]));
    let kind = [header[4], header[5], header[6], header[7]];
    let (body, stop) = match size {
        // The box runs to the end of what holds it.
        0 => (at + 8, end),
        // The size is in the 64 bits that follow.
        1 => {
            let mut large = [0u8; 8];
            file.read_exact(&mut large).ok()?;
            (at + 16, at.checked_add(u64::from_be_bytes(large))?)
        }
        size => (at + 8, at.checked_add(size)?),
    };
    (body..=end).contains(&stop).then_some((kind, body, stop))
}

fn iso(file: &mut File, length: u64) -> Option<Tracks> {
    let mut at = 0;
    let mut steps = 0;
    let mut first = true;
    while let Some((kind, body, stop)) = iso_box(file, at, length) {
        // An ISO file begins with a box of its own kinds; anything else is
        // not one, and its bytes are not read as boxes.
        if first
            && !matches!(
                &kind,
                b"ftyp" | b"moov" | b"free" | b"mdat" | b"wide" | b"skip"
            )
        {
            return None;
        }
        first = false;
        if kind == *b"moov" {
            return iso_movie(file, body, stop);
        }
        at = stop;
        steps += 1;
        if steps > MOST_STEPS {
            break;
        }
    }
    None
}

/// The tracks a `moov` box lists, each by its handler: `vide` a picture,
/// `soun` sound.
fn iso_movie(file: &mut File, start: u64, end: u64) -> Option<Tracks> {
    let mut tracks = Tracks::default();
    let mut found = false;
    for (kind, body, stop) in iso_children(file, start, end) {
        if kind != *b"trak" {
            continue;
        }
        for (kind, body, stop) in iso_children(file, body, stop) {
            if kind != *b"mdia" {
                continue;
            }
            for (kind, body, _) in iso_children(file, body, stop) {
                if kind != *b"hdlr" {
                    continue;
                }
                // Version and flags, then a word that is always zero, then
                // the handler.
                file.seek(SeekFrom::Start(body + 8)).ok()?;
                let mut handler = [0u8; 4];
                file.read_exact(&mut handler).ok()?;
                found = true;
                match &handler {
                    b"vide" => tracks.picture = true,
                    b"soun" => tracks.sound = true,
                    _ => {}
                }
            }
        }
    }
    found.then_some(tracks)
}

fn iso_children(file: &mut File, start: u64, end: u64) -> Vec<([u8; 4], u64, u64)> {
    let mut out = Vec::new();
    let mut at = start;
    while out.len() < MOST_STEPS
        && let Some(found) = iso_box(file, at, end)
    {
        at = found.2;
        out.push(found);
        if at >= end {
            break;
        }
    }
    out
}

// ---- Matroska (mkv, webm) ----

const EBML_HEADER: [u8; 4] = [0x1A, 0x45, 0xDF, 0xA3];
const SEGMENT: u64 = 0x1853_8067;
const TRACKS: u64 = 0x1654_AE6B;
const TRACK_ENTRY: u64 = 0xAE;
const TRACK_TYPE: u64 = 0x83;
const CLUSTER: u64 = 0x1F43_B675;

/// A variable-length number: its value - with the marker bit kept for an
/// element's id, dropped for a size - and how many bytes it took. A size of
/// all ones is unknown: `None` in the value.
fn vint(file: &mut File, keep_marker: bool) -> Option<(Option<u64>, u64)> {
    let mut first = [0u8; 1];
    file.read_exact(&mut first).ok()?;
    let width = first[0].leading_zeros() + 1;
    if width > 8 {
        return None;
    }
    // The bits of the first byte after its marker; none in a number eight
    // bytes wide.
    let mask = 0xFFu8.checked_shr(width).unwrap_or(0);
    let mut value = u64::from(if keep_marker {
        first[0]
    } else {
        first[0] & mask
    });
    let mut all_ones = (first[0] & mask) == mask;
    for _ in 1..width {
        let mut next = [0u8; 1];
        file.read_exact(&mut next).ok()?;
        all_ones &= next[0] == 0xFF;
        value = (value << 8) | u64::from(next[0]);
    }
    let unknown = !keep_marker && all_ones;
    Some(((!unknown).then_some(value), u64::from(width)))
}

/// One element's header: its id, where its body begins and where it ends -
/// the end of what holds it when its size is unknown.
fn element(file: &mut File, at: u64, end: u64) -> Option<(u64, u64, u64)> {
    if at >= end {
        return None;
    }
    file.seek(SeekFrom::Start(at)).ok()?;
    let (id, id_width) = vint(file, true)?;
    let (size, size_width) = vint(file, false)?;
    let body = at + id_width + size_width;
    let stop = match size {
        Some(size) => body.checked_add(size)?.min(end),
        None => end,
    };
    Some((id?, body, stop))
}

fn matroska(file: &mut File, length: u64) -> Option<Tracks> {
    let mut at = 0;
    let mut steps = 0;
    while let Some((id, body, stop)) = element(file, at, length) {
        if id == SEGMENT {
            return matroska_segment(file, body, stop);
        }
        at = stop;
        steps += 1;
        if steps > MOST_STEPS {
            break;
        }
    }
    None
}

fn matroska_segment(file: &mut File, start: u64, end: u64) -> Option<Tracks> {
    let mut at = start;
    let mut steps = 0;
    while let Some((id, body, stop)) = element(file, at, end) {
        match id {
            TRACKS => return matroska_tracks(file, body, stop),
            // The media itself: the tracks are listed before it.
            CLUSTER => return None,
            _ => {}
        }
        if stop <= at {
            break;
        }
        at = stop;
        steps += 1;
        if steps > MOST_STEPS {
            break;
        }
    }
    None
}

fn matroska_tracks(file: &mut File, start: u64, end: u64) -> Option<Tracks> {
    let mut tracks = Tracks::default();
    let mut found = false;
    let mut at = start;
    let mut steps = 0;
    while let Some((id, body, stop)) = element(file, at, end) {
        if id == TRACK_ENTRY {
            let entry_end = stop;
            let mut inner = body;
            while let Some((id, value_at, value_end)) = element(file, inner, entry_end) {
                if id == TRACK_TYPE && value_end > value_at && value_end - value_at <= 8 {
                    file.seek(SeekFrom::Start(value_at)).ok()?;
                    let mut value = 0u64;
                    for _ in value_at..value_end {
                        let mut byte = [0u8; 1];
                        file.read_exact(&mut byte).ok()?;
                        value = (value << 8) | u64::from(byte[0]);
                    }
                    found = true;
                    match value {
                        1 => tracks.picture = true,
                        2 => tracks.sound = true,
                        _ => {}
                    }
                }
                if value_end <= inner {
                    break;
                }
                inner = value_end;
            }
        }
        if stop <= at {
            break;
        }
        at = stop;
        steps += 1;
        if steps > MOST_STEPS {
            break;
        }
    }
    found.then_some(tracks)
}

#[cfg(test)]
mod tests;
