//! Headers built byte by byte, as the containers lay them out: what each
//! says is what the viewer is told, and a file that says nothing sensible
//! is told as nothing.

use super::*;

/// A box: its size, its four letters, its body.
fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(body.len() + 8)
        .unwrap()
        .to_be_bytes()
        .to_vec();
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(body);
    bytes
}

/// A track of `kind` whose first sample description is `entry`.
fn track(kind: &[u8; 4], entry: Vec<u8>) -> Vec<u8> {
    let mut handler = vec![0u8; 8];
    handler.extend_from_slice(kind);
    handler.extend_from_slice(&[0u8; 12]);
    let mut descriptions = vec![0, 0, 0, 0, 0, 0, 0, 1];
    descriptions.extend(entry);
    let table = boxed(b"stbl", &boxed(b"stsd", &descriptions));
    let media = [boxed(b"hdlr", &handler), boxed(b"minf", &table)].concat();
    boxed(b"trak", &boxed(b"mdia", &media))
}

fn picture(code: &[u8; 4], width: u16, height: u16) -> Vec<u8> {
    let mut body = vec![0u8; 24];
    body.extend_from_slice(&width.to_be_bytes());
    body.extend_from_slice(&height.to_be_bytes());
    body.extend_from_slice(&[0u8; 50]);
    boxed(code, &body)
}

fn sound(code: &[u8; 4], channels: u16, bits: u16, rate: u32) -> Vec<u8> {
    let mut body = vec![0u8; 16];
    body.extend_from_slice(&channels.to_be_bytes());
    body.extend_from_slice(&bits.to_be_bytes());
    body.extend_from_slice(&[0u8; 4]);
    body.extend_from_slice(&(rate << 16).to_be_bytes());
    boxed(code, &body)
}

/// A movie header of `length` units at `scale` a second.
fn header(scale: u32, length: u32) -> Vec<u8> {
    let mut body = vec![0u8; 12];
    body.extend_from_slice(&scale.to_be_bytes());
    body.extend_from_slice(&length.to_be_bytes());
    body.extend_from_slice(&[0u8; 80]);
    boxed(b"mvhd", &body)
}

fn written(name: &str, bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
}

/// A clip with its index after its data, as a camera writes it: found at
/// the end, its length, its picture and its sound read from it.
#[test]
fn a_clip_says_its_length_its_picture_and_its_sound() {
    let index = [
        header(600, 600 * 125),
        track(b"vide", picture(b"avc1", 1920, 1080)),
        track(b"soun", sound(b"mp4a", 2, 16, 48_000)),
    ]
    .concat();
    let bytes = [
        boxed(b"ftyp", b"isom\0\0\0\0isomavc1"),
        boxed(b"mdat", &[7u8; 4096]),
        boxed(b"moov", &index),
    ]
    .concat();
    let (_dir, path) = written("take.mp4", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(
        facts,
        MediaFacts {
            duration_ms: Some(125_000),
            video: Some("H.264".into()),
            audio: Some("AAC".into()),
            width: Some(1920),
            height: Some(1080),
            sample_rate: Some(48_000),
            channels: Some(2),
            // AAC keeps no fixed number of bits a sample.
            bits: None,
        }
    );
}

/// A QuickTime master in ProRes, with its sound as plain samples.
#[test]
fn a_master_is_named_by_its_prores_and_its_pcm() {
    let index = [
        header(24_000, 24_000 * 3),
        track(b"vide", picture(b"apch", 3840, 2160)),
        track(b"soun", sound(b"sowt", 2, 24, 48_000)),
    ]
    .concat();
    let bytes = [boxed(b"ftyp", b"qt  \0\0\0\0qt  "), boxed(b"moov", &index)].concat();
    let (_dir, path) = written("master.mov", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(facts.video.as_deref(), Some("ProRes HQ"));
    assert_eq!(facts.audio.as_deref(), Some("PCM"));
    assert_eq!(facts.bits, Some(24));
    assert_eq!(facts.duration_ms, Some(3000));
}

/// A WAV says its rate, its channels, its bits, and - from how much sound
/// there is - how long it runs, past a chunk it does not read.
#[test]
fn a_wav_says_its_sound_and_its_length() {
    let mut format = Vec::new();
    format.extend_from_slice(&1u16.to_le_bytes());
    format.extend_from_slice(&2u16.to_le_bytes());
    format.extend_from_slice(&44_100u32.to_le_bytes());
    format.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
    format.extend_from_slice(&4u16.to_le_bytes());
    format.extend_from_slice(&16u16.to_le_bytes());
    let sound = vec![0u8; 44_100 * 4 * 2];
    let mut body = b"WAVE".to_vec();
    for (kind, chunk) in [
        (b"fmt ", &format),
        (b"LIST", &vec![0u8; 5]),
        (b"data", &sound),
    ] {
        body.extend_from_slice(kind);
        body.extend_from_slice(&u32::try_from(chunk.len()).unwrap().to_le_bytes());
        body.extend_from_slice(chunk);
        if chunk.len() % 2 == 1 {
            body.push(0);
        }
    }
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend(body);
    let (_dir, path) = written("mix.wav", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(facts.audio.as_deref(), Some("PCM"));
    assert_eq!(facts.sample_rate, Some(44_100));
    assert_eq!(facts.channels, Some(2));
    assert_eq!(facts.bits, Some(16));
    assert_eq!(facts.duration_ms, Some(2000));
}

/// A FLAC says it all in its first block.
#[test]
fn a_flac_says_its_sound_and_its_length() {
    let rate = 96_000u64;
    let samples = rate * 90;
    let packed = (rate << 44) | (1u64 << 41) | (23u64 << 36) | samples;
    let mut info = vec![0u8; 10];
    info.extend_from_slice(&packed.to_be_bytes());
    info.extend_from_slice(&[0u8; 16]);
    let mut bytes = b"fLaC".to_vec();
    bytes.extend_from_slice(&[0, 0, 0, 34]);
    bytes.extend(info);
    let (_dir, path) = written("stem.flac", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(facts.audio.as_deref(), Some("FLAC"));
    assert_eq!(facts.sample_rate, Some(96_000));
    assert_eq!(facts.channels, Some(2));
    assert_eq!(facts.bits, Some(24));
    assert_eq!(facts.duration_ms, Some(90_000));
}

/// A file of another kind, a header cut short, and boxes whose sizes lie say
/// nothing - and never more than nothing.
#[test]
fn what_cannot_be_read_says_nothing() {
    for (name, bytes) in [
        ("notes.md", b"# Notes\nnothing here".to_vec()),
        ("cut.mp4", boxed(b"ftyp", b"isom")[..10].to_vec()),
        (
            "lying.mp4",
            [&[0xFF, 0xFF, 0xFF, 0xF0][..], b"moov", &[0u8; 16]].concat(),
        ),
        ("short.flac", b"fLaC\0\0\0\x22".to_vec()),
        ("empty.wav", b"RIFF\0\0\0\0WAVE".to_vec()),
    ] {
        let (_dir, path) = written(name, &bytes);
        let facts = read(&path).unwrap();
        assert_eq!(facts.duration_ms, None, "{name}");
        assert_eq!(facts.video, None, "{name}");
    }
}

/// An MP3 frame header: MPEG-1 layer III at 44.1 kHz, `bitrate` its index.
fn frame(bitrate: u8, mono: bool) -> Vec<u8> {
    let mut frame = vec![0xFF, 0xFB, bitrate << 4, if mono { 0xC0 } else { 0x00 }];
    frame.resize(417, 0);
    frame
}

/// An MP3 with a tag before it and a Xing header in its first frame says
/// how long it runs by its frames, not by its bytes.
#[test]
fn an_mp3_counts_its_frames_past_its_tag() {
    let mut bytes = b"ID3\x04\0\0\0\0\x01\x00".to_vec();
    bytes.extend(vec![0u8; 128]);
    let mut first = frame(9, false);
    first[4 + 32..4 + 36].copy_from_slice(b"Xing");
    first[4 + 36..4 + 40].copy_from_slice(&1u32.to_be_bytes());
    // Three minutes of 1152-sample frames at 44.1 kHz.
    first[4 + 40..4 + 44].copy_from_slice(&6891u32.to_be_bytes());
    bytes.extend(first);
    bytes.extend(frame(9, false));
    let (_dir, path) = written("song.mp3", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(facts.audio.as_deref(), Some("MP3"));
    assert_eq!(facts.sample_rate, Some(44_100));
    assert_eq!(facts.channels, Some(2));
    assert_eq!(facts.duration_ms, Some(180_009));
}

/// Without a Xing header an MP3 is as long as its bytes at its bitrate.
#[test]
fn a_constant_mp3_is_as_long_as_its_bytes() {
    // 128 kbit/s: 16 000 bytes a second, four seconds of them.
    let mut bytes = frame(9, true);
    bytes.resize(64_000, 0);
    let (_dir, path) = written("demo.mp3", &bytes);

    let facts = read(&path).unwrap();
    assert_eq!(facts.channels, Some(1));
    assert_eq!(facts.duration_ms, Some(4000));
}
