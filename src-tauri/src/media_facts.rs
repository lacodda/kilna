//! What a clip or a sound is, read from its own header (v0.202, task 3213):
//! how long it runs, how it is encoded, the size of its picture, the rate
//! and the channels of its sound - for the viewer's line under a file.
//!
//! Read here rather than asked of ffprobe: the core runs no ffmpeg
//! (decision of 2026-09-11), and the containers a maker's files come in -
//! MP4 and QuickTime, WAV, FLAC, MP3 - say all of this in a few boxes at
//! their start or end, or in their first frame. A container this does not read, or a header it cannot
//! make sense of, says nothing rather than something wrong: every fact is
//! optional, and the window fills what it can from the element itself.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;

/// The most of a movie's index (`moov`) that is read: a feature film's is a
/// few megabytes; past this the file is not one this reads.
const MOST_INDEX: u64 = 32 * 1024 * 1024;

/// What a media file says of itself. Every field is what the header said,
/// or nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct MediaFacts {
    /// How long it runs, in milliseconds.
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    /// How its picture is encoded, in the words a maker uses: `H.264`.
    pub video: Option<String>,
    /// How its sound is encoded: `AAC`, `PCM`.
    pub audio: Option<String>,
    /// The size of its picture, in pixels.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Samples of its sound a second.
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// Bits a sample, where the encoding keeps a fixed number.
    pub bits: Option<u16>,
}

/// Read what the file at `path` says of itself. Nothing for a container this
/// does not read; an error only when the file cannot be opened.
pub fn read(path: &Path) -> std::io::Result<MediaFacts> {
    let mut file = std::fs::File::open(path)?;
    let mut head = [0u8; 12];
    let got = read_up_to(&mut file, &mut head)?;
    let head = &head[..got];
    file.seek(SeekFrom::Start(0))?;
    Ok(
        if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WAVE") {
            wav(&mut file).unwrap_or_default()
        } else if head.starts_with(b"fLaC") {
            flac(&mut file).unwrap_or_default()
        } else if head.starts_with(b"ID3") || is_frame_sync(head) {
            mp3(&mut file).unwrap_or_default()
        } else if head.get(4..8).is_some_and(is_box_type) {
            movie(&mut file).unwrap_or_default()
        } else {
            MediaFacts::default()
        },
    )
}

/// Fill `buffer` as far as the file goes.
fn read_up_to(file: &mut impl Read, buffer: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..])? {
            0 => break,
            read => filled += read,
        }
    }
    Ok(filled)
}

/// Whether four bytes name one of the boxes an MP4 or QuickTime file begins
/// with.
fn is_box_type(name: &[u8]) -> bool {
    matches!(
        name,
        b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip"
    )
}

fn u16_be(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_be(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u64_be(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

fn u16_le(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_le(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Milliseconds of `units` at `per_second` units a second.
fn millis(units: u64, per_second: u64) -> Option<u64> {
    if per_second == 0 {
        return None;
    }
    u64::try_from(u128::from(units) * 1000 / u128::from(per_second)).ok()
}

/// A WAV file: its `fmt ` chunk says the encoding and the sound, its `data`
/// chunk how much of it there is.
fn wav(file: &mut std::fs::File) -> Option<MediaFacts> {
    file.seek(SeekFrom::Start(12)).ok()?;
    let mut facts = MediaFacts::default();
    let mut bytes_a_second = None;
    loop {
        let mut header = [0u8; 8];
        if read_up_to(file, &mut header).ok()? < 8 {
            break;
        }
        let size = u32_le(&header, 4)?;
        match &header[..4] {
            b"fmt " => {
                let mut chunk = vec![0u8; usize::try_from(size.min(64)).ok()?];
                read_up_to(file, &mut chunk).ok()?;
                let tag = u16_le(&chunk, 0)?;
                facts.channels = u16_le(&chunk, 2);
                facts.sample_rate = u32_le(&chunk, 4);
                bytes_a_second = u32_le(&chunk, 8);
                facts.bits = u16_le(&chunk, 14).filter(|bits| *bits > 0);
                // The extensible form names its encoding in a GUID whose
                // first two bytes are the plain form's tag.
                let tag = if tag == 0xFFFE {
                    u16_le(&chunk, 24).unwrap_or(tag)
                } else {
                    tag
                };
                facts.audio = Some(
                    match tag {
                        1 => "PCM",
                        3 => "PCM float",
                        0x55 => "MP3",
                        0x0161 => "WMA",
                        _ => "WAV",
                    }
                    .to_owned(),
                );
                let rest = i64::from(size) - i64::try_from(chunk.len()).ok()? + i64::from(size % 2);
                file.seek(SeekFrom::Current(rest)).ok()?;
            }
            b"data" => {
                facts.duration_ms =
                    bytes_a_second.and_then(|rate| millis(u64::from(size), u64::from(rate)));
                break;
            }
            _ => {
                file.seek(SeekFrom::Current(i64::from(size) + i64::from(size % 2)))
                    .ok()?;
            }
        }
    }
    Some(facts)
}

/// A FLAC file: its first block, STREAMINFO, says the rate, the channels,
/// the bits and how many samples there are.
fn flac(file: &mut std::fs::File) -> Option<MediaFacts> {
    let mut head = [0u8; 4 + 4 + 34];
    if read_up_to(file, &mut head).ok()? < head.len() || head[4] & 0x7F != 0 {
        return None;
    }
    let info = &head[8..];
    // 20 bits of rate, 3 of channels less one, 5 of bits less one, 36 of
    // samples, from the eleventh byte on.
    let packed = u64_be(info, 10)?;
    let rate = u32::try_from(packed >> 44).ok()?;
    let channels = u16::try_from((packed >> 41) & 0x7).ok()? + 1;
    let bits = u16::try_from((packed >> 36) & 0x1F).ok()? + 1;
    let samples = packed & 0xF_FFFF_FFFF;
    Some(MediaFacts {
        duration_ms: (samples > 0)
            .then(|| millis(samples, u64::from(rate)))
            .flatten(),
        audio: Some("FLAC".to_owned()),
        sample_rate: (rate > 0).then_some(rate),
        channels: Some(channels),
        bits: Some(bits),
        ..MediaFacts::default()
    })
}

/// How far past its tags an MP3's first frame is looked for.
const MOST_BEFORE_FRAME: usize = 64 * 1024;

/// Whether the bytes begin with an MPEG audio frame's sync: eleven bits set.
fn is_frame_sync(bytes: &[u8]) -> bool {
    matches!(bytes, [0xFF, second, ..] if second & 0xE0 == 0xE0)
}

/// An MP3: past its ID3 tag, the first frame says the rate, the channels and
/// the bitrate; a Xing or VBRI header in it says how many frames there are,
/// and a file without one is as long as its bytes at that bitrate.
fn mp3(file: &mut std::fs::File) -> Option<MediaFacts> {
    let length = file.metadata().ok()?.len();
    let mut tag = [0u8; 10];
    read_up_to(file, &mut tag).ok()?;
    // A tag's size is four bytes of seven bits each, after its header, and a
    // footer as long again when its flag says so.
    let start = if tag.starts_with(b"ID3") {
        let size = tag[6..10]
            .iter()
            .fold(0u64, |size, byte| (size << 7) | u64::from(byte & 0x7F));
        10 + size + if tag[5] & 0x10 != 0 { 10 } else { 0 }
    } else {
        0
    };
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = vec![0u8; MOST_BEFORE_FRAME];
    let got = read_up_to(file, &mut bytes).ok()?;
    bytes.truncate(got);
    let (at, frame) = (0..bytes.len().saturating_sub(4))
        .find_map(|at| Frame::read(&bytes[at..]).map(|frame| (at, frame)))?;
    let side = match (frame.mpeg1, frame.channels) {
        (true, 1) | (false, 2) => 17,
        (true, _) => 32,
        (false, _) => 9,
    };
    let counted = |from: usize| -> Option<u32> {
        let header = bytes.get(at + from..)?;
        if header.starts_with(b"Xing") || header.starts_with(b"Info") {
            if u32_be(header, 4)? & 1 == 1 {
                u32_be(header, 8)
            } else {
                None
            }
        } else if header.starts_with(b"VBRI") {
            u32_be(header, 14)
        } else {
            None
        }
    };
    let duration_ms = match counted(4 + side).or_else(|| counted(4 + 32)) {
        Some(frames) => millis(
            u64::from(frames) * u64::from(frame.samples),
            u64::from(frame.rate),
        ),
        None => {
            let audio = length.saturating_sub(start + u64::try_from(at).ok()?);
            millis(audio * 8, u64::from(frame.kbps) * 1000)
        }
    };
    Some(MediaFacts {
        duration_ms,
        audio: Some(
            if frame.layer == 3 {
                "MP3"
            } else {
                "MPEG audio"
            }
            .to_owned(),
        ),
        sample_rate: Some(frame.rate),
        channels: Some(frame.channels),
        ..MediaFacts::default()
    })
}

/// The header of one MPEG audio frame.
struct Frame {
    mpeg1: bool,
    layer: u8,
    kbps: u32,
    rate: u32,
    channels: u16,
    /// Samples a frame holds.
    samples: u32,
}

impl Frame {
    /// The frame header at the start of `bytes`, if one is there: a sync,
    /// and none of the values a header may not hold.
    fn read(bytes: &[u8]) -> Option<Frame> {
        if bytes.len() < 4 || !is_frame_sync(bytes) {
            return None;
        }
        let version = (bytes[1] >> 3) & 0x3;
        let layer = match (bytes[1] >> 1) & 0x3 {
            1 => 3,
            2 => 2,
            3 => 1,
            _ => return None,
        };
        let mpeg1 = version == 3;
        let rate_index = usize::from((bytes[2] >> 2) & 0x3);
        let bitrate_index = usize::from(bytes[2] >> 4);
        if version == 1 || rate_index == 3 || bitrate_index == 0 || bitrate_index == 15 {
            return None;
        }
        let shift = match version {
            3 => 0,
            2 => 1,
            _ => 2,
        };
        let rate = [44_100, 48_000, 32_000][rate_index] >> shift;
        let kbps = match (mpeg1, layer) {
            (true, 1) => [
                32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
            ],
            (true, 2) => [
                32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
            ],
            (true, _) => [
                32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ],
            (false, 1) => [
                32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
            ],
            (false, _) => [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
        }[bitrate_index - 1];
        let samples = match (layer, mpeg1) {
            (1, _) => 384,
            (2, _) | (3, true) => 1152,
            _ => 576,
        };
        Some(Frame {
            mpeg1,
            layer,
            kbps,
            rate,
            channels: if bytes[3] >> 6 == 3 { 1 } else { 2 },
            samples,
        })
    }
}

/// An MP4 or QuickTime file: the movie's index, wherever it lies among the
/// top-level boxes, read whole and walked.
fn movie(file: &mut std::fs::File) -> Option<MediaFacts> {
    let length = file.metadata().ok()?.len();
    let mut at = 0u64;
    while at + 8 <= length {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut header = [0u8; 16];
        let got = read_up_to(file, &mut header).ok()?;
        if got < 8 {
            return None;
        }
        let (size, opened) = match u32_be(&header, 0)? {
            1 if got >= 16 => (u64_be(&header, 8)?, 16),
            0 => (length - at, 8),
            size => (u64::from(size), 8),
        };
        if size < opened {
            return None;
        }
        if &header[4..8] == b"moov" {
            let body = size - opened;
            if body > MOST_INDEX {
                return None;
            }
            file.seek(SeekFrom::Start(at + opened)).ok()?;
            let mut index = vec![0u8; usize::try_from(body).ok()?];
            if read_up_to(file, &mut index).ok()? < index.len() {
                return None;
            }
            return Some(from_index(&index));
        }
        at = at.checked_add(size)?;
    }
    None
}

/// The boxes directly inside `bytes`: each one's type and body.
fn boxes(bytes: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut found = Vec::new();
    let mut at = 0usize;
    while at + 8 <= bytes.len() {
        let Some(size) = u32_be(bytes, at) else { break };
        let (size, opened) = match size {
            1 => match u64_be(bytes, at + 8).and_then(|size| usize::try_from(size).ok()) {
                Some(size) => (size, 16),
                None => break,
            },
            0 => (bytes.len() - at, 8),
            size => match usize::try_from(size) {
                Ok(size) => (size, 8),
                Err(_) => break,
            },
        };
        if size < opened || at + size > bytes.len() {
            break;
        }
        found.push((&bytes[at + 4..at + 8], &bytes[at + opened..at + size]));
        at += size;
    }
    found
}

/// The first box of `kind` directly inside `bytes`.
fn child<'a>(bytes: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
    boxes(bytes)
        .into_iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, body)| body)
}

/// What a movie's index says: its length from `mvhd`, and from each track
/// its kind, its encoding, and the size of its picture or its sound.
fn from_index(index: &[u8]) -> MediaFacts {
    let mut facts = MediaFacts::default();
    if let Some(header) = child(index, b"mvhd") {
        let (scale, length) = if header.first() == Some(&1) {
            (u32_be(header, 20), u64_be(header, 24))
        } else {
            (u32_be(header, 12), u32_be(header, 16).map(u64::from))
        };
        if let (Some(scale), Some(length)) = (scale, length) {
            facts.duration_ms = millis(length, u64::from(scale));
        }
    }
    for (name, track) in boxes(index) {
        if name != b"trak" {
            continue;
        }
        let Some(media) = child(track, b"mdia") else {
            continue;
        };
        let kind = child(media, b"hdlr").and_then(|handler| handler.get(8..12));
        let Some(entry) = child(media, b"minf")
            .and_then(|info| child(info, b"stbl"))
            .and_then(|table| child(table, b"stsd"))
            // Version and flags, then how many entries: the first follows.
            .and_then(|descriptions| descriptions.get(8..))
            .and_then(|entries| boxes(entries).into_iter().next())
        else {
            continue;
        };
        let (code, body) = entry;
        match kind {
            Some(b"vide") if facts.video.is_none() => {
                facts.video = Some(video_codec(code));
                // A visual entry: six reserved, a reference, sixteen
                // predefined, then the width and the height.
                facts.width = u16_be(body, 24).map(u32::from).filter(|width| *width > 0);
                facts.height = u16_be(body, 26).map(u32::from).filter(|height| *height > 0);
            }
            Some(b"soun") if facts.audio.is_none() => {
                facts.audio = Some(audio_codec(code));
                // A sound entry: six reserved, a reference, eight of version
                // and vendor, then the channels, the bits and - as 16.16 -
                // the rate.
                facts.channels = u16_be(body, 16).filter(|channels| *channels > 0);
                facts.bits = u16_be(body, 18).filter(|bits| *bits > 0 && code != b"mp4a");
                facts.sample_rate = u32_be(body, 24)
                    .map(|rate| rate >> 16)
                    .filter(|rate| *rate > 0);
            }
            _ => {}
        }
    }
    facts
}

/// A picture's encoding, by its four letters, as a maker calls it.
fn video_codec(code: &[u8]) -> String {
    match code {
        b"avc1" | b"avc3" => "H.264",
        b"hvc1" | b"hev1" => "HEVC",
        b"av01" => "AV1",
        b"vp09" => "VP9",
        b"vp08" => "VP8",
        b"mp4v" => "MPEG-4",
        b"apco" => "ProRes Proxy",
        b"apcs" => "ProRes LT",
        b"apcn" => "ProRes 422",
        b"apch" => "ProRes HQ",
        b"ap4h" => "ProRes 4444",
        b"ap4x" => "ProRes 4444 XQ",
        b"jpeg" | b"mjpa" | b"mjpb" => "Motion JPEG",
        b"dvh1" | b"dvhe" => "Dolby Vision",
        other => return String::from_utf8_lossy(other).trim().to_owned(),
    }
    .to_owned()
}

/// A sound's encoding, by its four letters.
fn audio_codec(code: &[u8]) -> String {
    match code {
        b"mp4a" => "AAC",
        b"ac-3" => "AC-3",
        b"ec-3" => "E-AC-3",
        b"alac" => "ALAC",
        b"Opus" => "Opus",
        b"fLaC" => "FLAC",
        b".mp3" => "MP3",
        b"lpcm" | b"sowt" | b"twos" | b"in24" | b"in32" | b"raw " => "PCM",
        b"fl32" | b"fl64" => "PCM float",
        other => return String::from_utf8_lossy(other).trim().to_owned(),
    }
    .to_owned()
}

#[cfg(test)]
mod tests;
