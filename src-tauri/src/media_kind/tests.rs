use super::*;

use crate::fixtures::mp4_with as mp4;

/// An ISO box: its size, its type and its body.
fn iso_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = u32::try_from(body.len() + 8)
        .unwrap()
        .to_be_bytes()
        .to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

/// A Matroska element with a one-byte size.
fn element(id: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.push(0x80 | u8::try_from(body.len()).unwrap());
    out.extend_from_slice(body);
    out
}

/// A `.webm` with tracks of these types (1 a picture, 2 sound), its segment
/// of unknown size as a live recorder writes it.
fn webm(types: &[u8]) -> Vec<u8> {
    let entries: Vec<u8> = types
        .iter()
        .enumerate()
        .flat_map(|(number, kind)| {
            element(
                &[0xAE],
                &[
                    element(&[0xD7], &[u8::try_from(number + 1).unwrap()]),
                    element(&[0x83], &[*kind]),
                ]
                .concat(),
            )
        })
        .collect();
    let mut out = element(&[0x1A, 0x45, 0xDF, 0xA3], &element(&[0x42, 0x82], b"webm"));
    // The segment: its id, then a size of all ones - unknown.
    out.extend_from_slice(&[
        0x18, 0x53, 0x80, 0x67, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    ]);
    out.extend(element(&[0x15, 0x49, 0xA9, 0x66], &[0u8; 6]));
    out.extend(element(&[0x16, 0x54, 0xAE, 0x6B], &entries));
    out.extend_from_slice(&[
        0x1F, 0x43, 0xB6, 0x75, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    ]);
    out.extend_from_slice(&[0xCD; 64]);
    out
}

fn written(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_name_says_what_most_files_are() {
    assert_eq!(by_name("Dawn.MP3"), MediaKind::Audio);
    assert_eq!(by_name("cover.webp"), MediaKind::Image);
    assert_eq!(by_name("clip.mkv"), MediaKind::Video);
    assert_eq!(by_name("take.mp3.crdownload"), MediaKind::Other);
    assert_eq!(by_name("notes"), MediaKind::Other);
}

/// The case of wish 8223 p.4: an `.mp4` that holds sound alone is a track,
/// one with a picture is a video, and one that does not read is what its
/// name says.
#[test]
fn an_mp4_with_sound_alone_is_a_track() {
    let dir = tempfile::tempdir().unwrap();
    let sound = written(dir.path(), "take.mp4", &mp4(&[b"soun"]));
    let clip = written(dir.path(), "clip.mp4", &mp4(&[b"vide", b"soun"]));
    let silent = written(dir.path(), "silent.mov", &mp4(&[b"vide"]));
    let junk = written(dir.path(), "junk.mp4", b"not a movie at all");

    assert_eq!(
        tracks(&sound),
        Some(Tracks {
            picture: false,
            sound: true
        })
    );
    assert_eq!(of_file(&sound), MediaKind::Audio);
    assert_eq!(of_file(&clip), MediaKind::Video);
    assert_eq!(of_file(&silent), MediaKind::Video);
    assert_eq!(tracks(&junk), None);
    assert_eq!(of_file(&junk), MediaKind::Video, "unread, it is its name");
}

#[test]
fn a_webm_is_read_by_its_track_types_even_with_a_segment_of_unknown_size() {
    let dir = tempfile::tempdir().unwrap();
    let sound = written(dir.path(), "voice.webm", &webm(&[2]));
    let clip = written(dir.path(), "clip.mkv", &webm(&[1, 2]));

    assert_eq!(of_file(&sound), MediaKind::Audio);
    assert_eq!(of_file(&clip), MediaKind::Video);
}

/// A box that claims less than its own header, or more than the file holds,
/// ends the walk instead of looping or reading past the end.
#[test]
fn a_broken_box_ends_the_walk() {
    let dir = tempfile::tempdir().unwrap();
    let mut short = iso_box(b"ftyp", b"isom");
    short.extend_from_slice(&[0, 0, 0, 4, b'm', b'o', b'o', b'v']);
    let short = written(dir.path(), "short.mp4", &short);
    let mut long = iso_box(b"ftyp", b"isom");
    long.extend_from_slice(&[0x7F, 0xFF, 0xFF, 0xFF, b'm', b'o', b'o', b'v']);
    let long = written(dir.path(), "long.mp4", &long);

    assert_eq!(tracks(&short), None);
    assert_eq!(tracks(&long), None);
}
