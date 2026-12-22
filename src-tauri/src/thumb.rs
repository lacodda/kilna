//! Small pictures of the pictures the window shows (v0.259, ADR 0154).
//!
//! A tile, a chip and a calendar's day drew the original file - a cover of
//! four thousand pixels in a square of sixty - and the webview kept every one
//! of them decoded. Each is now drawn from a small picture: the original
//! scaled down until its shorter side is one of [`SIDES`], written as lossy
//! WebP, and served to the window by the `thumb` scheme. The viewer still
//! opens the original.
//!
//! The small pictures are a cache, nothing more: kept in the machine's cache
//! folder - never in a space, never under a media folder - and named by what
//! they were made from, so a file changed on the disk is made again, and a
//! cache thrown away is made again as the window asks.

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};
use tauri::http::{Response, StatusCode, header};

use crate::error::{Error, Result};

/// The scheme the window asks for a small picture by:
/// `thumb://localhost/<path>?side=<pixels>`, `http://thumb.localhost/...`
/// on Windows.
pub const SCHEME: &str = "thumb";

/// The shorter sides the small pictures are made at. A side asked for
/// between them takes the next one up; past the last, the last.
pub const SIDES: [u32; 5] = [128, 256, 384, 576, 768];

/// The sides a picture is made at as it arrives: a calendar's chip and a
/// gallery's tile, the two places a new cover is seen first.
const WARM_SIDES: [u32; 2] = [128, 384];

/// How good the lossy WebP is: past 80 the bytes grow faster than the eye
/// sees a difference at a tile's size.
const QUALITY: f32 = 80.0;

/// A small picture nobody asked for in this long goes.
const KEEP: Duration = Duration::from_secs(60 * 24 * 60 * 60);

/// A small picture read is marked as read again no more often than this:
/// marking is a write.
const MARK_EVERY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How many pictures are decoded at once. A window asking for a hundred
/// tiles does not get a hundred decoders, each holding a whole picture.
const AT_ONCE: usize = 3;

/// The endings a small picture is made of. An animated GIF stays itself, and
/// AVIF, HEIC and SVG are drawn as they are.
const ENDINGS: [&str; 7] = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff"];

static CACHE: OnceLock<PathBuf> = OnceLock::new();
static WARMER: OnceLock<Mutex<Sender<PathBuf>>> = OnceLock::new();
static DECODING: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// Keep the small pictures under `dir`, make the new ones in the background,
/// and sweep away the ones long unused. Called once, at start.
pub fn start(dir: PathBuf) {
    if CACHE.set(dir.clone()).is_err() {
        return;
    }
    let (send, receive) = channel::<PathBuf>();
    let _ = WARMER.set(Mutex::new(send));
    let _ = std::thread::Builder::new()
        .name("thumbs".into())
        .spawn(move || {
            sweep(&dir, SystemTime::now());
            for path in receive {
                if let Err(cause) = make(&dir, &path, &WARM_SIDES) {
                    crate::log::warn(
                        "thumbs",
                        &format!(
                            "could not make a small picture of {}: {cause}",
                            path.display()
                        ),
                    );
                }
            }
        });
}

/// Where the small pictures are kept, once [`start`] said.
pub fn cache() -> Option<&'static Path> {
    CACHE.get().map(PathBuf::as_path)
}

/// Make the small pictures of a picture that just arrived, in the
/// background: the first chip or tile that draws it finds them made.
/// Nothing when nothing started the cache - a test, the command line.
pub fn warm(path: &Path) {
    if !makes(path) {
        return;
    }
    if let Some(warmer) = WARMER.get()
        && let Ok(send) = warmer.lock()
    {
        let _ = send.send(path.to_path_buf());
    }
}

/// Whether a small picture is made of a file of this ending.
pub fn makes(path: &Path) -> bool {
    path.extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .is_some_and(|ending| ENDINGS.contains(&ending.as_str()))
}

/// The side a small picture is made at for one asked at `asked`.
pub fn side_for(asked: u32) -> u32 {
    SIDES
        .iter()
        .copied()
        .find(|side| *side >= asked)
        .unwrap_or(SIDES[SIDES.len() - 1])
}

/// What a file is drawn from at a side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawn {
    /// The small picture, made or found, and what names it.
    Small { path: PathBuf, tag: String },
    /// The file itself: already as small, or not a picture a small one is
    /// made of.
    Original { tag: String },
}

/// What names a file as it stands now at a side: its place, its size and
/// when it was written - a file changed on the disk is another file to the
/// cache.
fn tag_of(path: &Path, meta: &std::fs::Metadata, side: u32) -> String {
    let written = meta
        .modified()
        .ok()
        .and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    let mut hash = Sha256::new();
    hash.update(path.to_string_lossy().as_bytes());
    hash.update([0]);
    hash.update(meta.len().to_le_bytes());
    hash.update(written.to_le_bytes());
    hash.update(side.to_le_bytes());
    hash.finalize()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Where the small picture of this tag is kept in `cache`.
fn kept_at(cache: &Path, tag: &str) -> PathBuf {
    cache.join(&tag[..2]).join(format!("{tag}.webp"))
}

/// What `path` is drawn from at `side`, the small picture made now when it
/// has not been: in `cache`.
pub fn made(cache: &Path, path: &Path, side: u32) -> Result<Drawn> {
    let meta = std::fs::metadata(path)?;
    let tag = tag_of(path, &meta, side);
    if !makes(path) {
        return Ok(Drawn::Original { tag });
    }
    let at = kept_at(cache, &tag);
    if let Ok(kept) = std::fs::metadata(&at) {
        mark_read(&at, &kept);
        return Ok(Drawn::Small { path: at, tag });
    }
    make(cache, path, &[side])?;
    Ok(if at.is_file() {
        Drawn::Small { path: at, tag }
    } else {
        Drawn::Original { tag }
    })
}

/// Make the small pictures of `path` at `sides` not made yet, the picture
/// decoded once for all of them. A side the picture is no larger than gets
/// none: a copy of it would be bigger, not smaller.
fn make(cache: &Path, path: &Path, sides: &[u32]) -> Result<()> {
    let meta = std::fs::metadata(path)?;
    let wanted: Vec<(u32, PathBuf)> = sides
        .iter()
        .map(|side| (*side, kept_at(cache, &tag_of(path, &meta, *side))))
        .filter(|(_, at)| !at.is_file())
        .collect();
    if wanted.is_empty() {
        return Ok(());
    }
    if let Ok((width, height)) = image::image_dimensions(path)
        && wanted.iter().all(|(side, _)| width.min(height) <= *side)
    {
        return Ok(());
    }

    let _turn = Turn::wait();
    let picture = decoded(path)?;
    for (side, at) in wanted {
        if picture.width().min(picture.height()) <= side {
            continue;
        }
        let bytes = encoded(&scaled(&picture, side))
            .map_err(|cause| Error::Internal(format!("{}: {cause}", path.display())))?;
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Written beside and then named: a picture cut short is never read
        // as a whole one.
        let part = at.with_extension("part");
        {
            let mut file = std::fs::File::create(&part)?;
            file.write_all(&bytes)?;
        }
        std::fs::rename(&part, &at)?;
    }
    Ok(())
}

/// A file read a while ago is marked as read now, so that the sweep keeps it.
fn mark_read(at: &Path, kept: &std::fs::Metadata) {
    let now = SystemTime::now();
    let stale = kept
        .modified()
        .ok()
        .and_then(|written| now.duration_since(written).ok())
        .is_some_and(|age| age > MARK_EVERY);
    if stale && let Ok(file) = std::fs::File::options().write(true).open(at) {
        let _ = file.set_modified(now);
    }
}

/// One of the few decoders at work at once, until dropped.
struct Turn;

impl Turn {
    fn wait() -> Self {
        let (count, freed) = &DECODING;
        let mut busy = count
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *busy >= AT_ONCE {
            busy = freed
                .wait(busy)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *busy += 1;
        Self
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let (count, freed) = &DECODING;
        let mut busy = count
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *busy = busy.saturating_sub(1);
        freed.notify_one();
    }
}

/// A picture in a message the system shows (v1.15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessagePicture {
    pub path: PathBuf,
    /// Wide enough to lie across the message rather than stand beside it.
    pub wide: bool,
}

/// The shorter side a message's picture is made at: twice what Windows draws, for
/// a dense screen.
const MESSAGE_SIDE: u32 = 360;

/// The picture at `path` as a message shows it, kept among the small ones; none
/// when it cannot be read. JPEG: the systems' messages do not draw WebP.
pub fn for_message(path: &Path) -> Option<MessagePicture> {
    let cache = cache()?;
    match message_in(cache, path) {
        Ok(made) => made,
        Err(cause) => {
            crate::log::warn(
                "thumbs",
                &format!("no picture for a message of {}: {cause}", path.display()),
            );
            None
        }
    }
}

fn message_in(cache: &Path, path: &Path) -> Result<Option<MessagePicture>> {
    // One that lives in the cloud alone is not worth a download.
    let Ok(meta) = std::fs::metadata(path) else {
        return Ok(None);
    };
    if !makes(path) {
        return Ok(None);
    }
    let picture = decoded(path)?;
    let small = scaled(
        &picture,
        MESSAGE_SIDE.min(picture.width().min(picture.height())),
    );
    let wide = small.width() * 2 >= small.height() * 3;
    let at = kept_at(cache, &tag_of(path, &meta, MESSAGE_SIDE)).with_extension("jpg");
    if let Some(dir) = at.parent() {
        std::fs::create_dir_all(dir)?;
    }
    small
        .to_rgb8()
        .save_with_format(&at, image::ImageFormat::Jpeg)
        .map_err(|cause| Error::Internal(cause.to_string()))?;
    Ok(Some(MessagePicture { path: at, wide }))
}

/// The picture at `path`, turned as its camera says.
fn decoded(path: &Path) -> Result<image::DynamicImage> {
    use image::ImageDecoder;
    let unreadable =
        |cause: image::ImageError| Error::Internal(format!("{}: {cause}", path.display()));
    let mut decoder = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(unreadable)?;
    let orientation = decoder.orientation().map_err(unreadable)?;
    let mut picture = image::DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// `picture` scaled down until its shorter side is `side`.
fn scaled(picture: &image::DynamicImage, side: u32) -> image::DynamicImage {
    let (width, height) = (picture.width(), picture.height());
    let scale = f64::from(side) / f64::from(width.min(height).max(1));
    let across = |length: u32| {
        let scaled = (f64::from(length) * scale)
            .round()
            .clamp(1.0, f64::from(length));
        // Within a u32 by the clamp: no longer than the picture's own side.
        scaled as u32
    };
    picture.thumbnail_exact(across(width), across(height))
}

/// `picture` as lossy WebP, with its transparency when it has any.
fn encoded(picture: &image::DynamicImage) -> std::result::Result<Vec<u8>, String> {
    let result = if picture.color().has_alpha() {
        let pixels = picture.to_rgba8();
        webp::Encoder::from_rgba(&pixels, pixels.width(), pixels.height())
            .encode_simple(false, QUALITY)
            .map(|memory| memory.to_vec())
    } else {
        let pixels = picture.to_rgb8();
        webp::Encoder::from_rgb(&pixels, pixels.width(), pixels.height())
            .encode_simple(false, QUALITY)
            .map(|memory| memory.to_vec())
    };
    result.map_err(|cause| format!("{cause:?}"))
}

/// Take away the small pictures not read for [`KEEP`], and the folders they
/// leave empty.
fn sweep(cache: &Path, now: SystemTime) {
    let Ok(dirs) = std::fs::read_dir(cache) else {
        return;
    };
    for dir in dirs.filter_map(std::result::Result::ok) {
        let Ok(files) = std::fs::read_dir(dir.path()) else {
            continue;
        };
        for file in files.filter_map(std::result::Result::ok) {
            let old = file
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|written| now.duration_since(written).ok())
                .is_some_and(|age| age > KEEP);
            if old {
                let _ = std::fs::remove_file(file.path());
            }
        }
        // Removes only an empty one.
        let _ = std::fs::remove_dir(dir.path());
    }
}

/// The type a picture's ending says it is.
fn kind_of(path: &Path) -> &'static str {
    let ending = path
        .extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ending.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

/// The answer to the window's `thumb` request for `path` (as its URL carries
/// it, percent-encoded) with `query`. The window gets only a file
/// `allowed` lets it see - the same files the `asset` scheme would hand it -
/// and is not sent again what it says it holds (`known`, its ETag).
pub fn answer(
    cache: &Path,
    path: &str,
    query: Option<&str>,
    known: Option<&str>,
    allowed: impl Fn(&Path) -> bool,
) -> Response<Vec<u8>> {
    let empty = |status: StatusCode| {
        let mut response = Response::new(Vec::new());
        *response.status_mut() = status;
        response
    };
    let decoded = percent_encoding::percent_decode_str(path.trim_start_matches('/'))
        .decode_utf8_lossy()
        .into_owned();
    let file = PathBuf::from(decoded);
    let climbs = file
        .components()
        .any(|part| matches!(part, Component::ParentDir));
    if !file.is_absolute() || climbs || !allowed(&file) {
        return empty(StatusCode::FORBIDDEN);
    }
    let asked = query
        .unwrap_or_default()
        .split('&')
        .find_map(|pair| pair.strip_prefix("side="))
        .and_then(|side| side.parse::<u32>().ok())
        .unwrap_or(SIDES[0]);

    let drawn = match made(cache, &file, side_for(asked)) {
        Ok(drawn) => drawn,
        Err(Error::Io(cause)) if cause.kind() == std::io::ErrorKind::NotFound => {
            return empty(StatusCode::NOT_FOUND);
        }
        Err(cause) => {
            // A picture no decoder here reads may still be one the webview
            // does: it is handed the file, as it was before.
            crate::log::warn(
                "thumbs",
                &format!("drawing {} as it is: {cause}", file.display()),
            );
            match std::fs::metadata(&file) {
                Ok(meta) => Drawn::Original {
                    tag: tag_of(&file, &meta, 0),
                },
                Err(_) => return empty(StatusCode::NOT_FOUND),
            }
        }
    };
    let (from, kind, tag) = match &drawn {
        Drawn::Small { path, tag } => (path.as_path(), "image/webp", tag),
        Drawn::Original { tag } => (file.as_path(), kind_of(&file), tag),
    };
    let etag = format!("\"{tag}\"");
    let builder = Response::builder()
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::ETAG, &etag);
    if known == Some(etag.as_str()) {
        return builder
            .status(StatusCode::NOT_MODIFIED)
            .body(Vec::new())
            .unwrap_or_else(|_| empty(StatusCode::NOT_MODIFIED));
    }
    match std::fs::read(from) {
        Ok(bytes) => builder
            .header(header::CONTENT_TYPE, kind)
            .body(bytes)
            .unwrap_or_else(|_| empty(StatusCode::INTERNAL_SERVER_ERROR)),
        Err(_) => empty(StatusCode::NOT_FOUND),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_picture(dir: &Path, name: &str, width: u32, height: u32, alpha: bool) -> PathBuf {
        let path = dir.join(name);
        if alpha {
            image::RgbaImage::from_fn(width, height, |x, y| {
                image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, 128])
            })
            .save(&path)
            .unwrap();
        } else {
            image::RgbImage::from_fn(width, height, |x, y| {
                image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
            })
            .save(&path)
            .unwrap();
        }
        path
    }

    #[test]
    fn a_message_is_given_a_small_jpeg_and_told_how_it_lies() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let wide = a_picture(dir.path(), "video.png", 1280, 720, false);
        let square = a_picture(dir.path(), "cover.png", 200, 200, true);

        let made = message_in(&cache, &wide).unwrap().unwrap();
        assert!(made.wide);
        let kept = image::open(&made.path).unwrap();
        assert_eq!((kept.width(), kept.height()), (640, 360));
        assert_eq!(made.path.extension().unwrap(), "jpg");

        let made = message_in(&cache, &square).unwrap().unwrap();
        assert!(!made.wide);
        assert_eq!(
            image::open(&made.path).unwrap().width(),
            200,
            "not blown up"
        );

        assert_eq!(
            message_in(&cache, &dir.path().join("gone.png")).unwrap(),
            None
        );
    }

    fn small(drawn: Drawn) -> PathBuf {
        match drawn {
            Drawn::Small { path, .. } => path,
            Drawn::Original { .. } => panic!("drawn as it is, not small"),
        }
    }

    /// A large picture is drawn from a small one, its shorter side the side
    /// asked for, kept in the cache and found there the next time.
    #[test]
    fn a_large_picture_is_drawn_small_and_made_once() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        // Grain, as a photograph has, not a gradient a PNG packs to nothing.
        let wide = pictures.path().join("wide.png");
        let mut seed = 7_u32;
        image::RgbImage::from_fn(1600, 900, |_, _| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let [a, b, c, _] = seed.to_le_bytes();
            image::Rgb([a, b, c])
        })
        .save(&wide)
        .unwrap();

        let path = small(made(cache.path(), &wide, 384).unwrap());
        assert!(path.starts_with(cache.path()));
        assert_eq!(image::image_dimensions(&path).unwrap(), (683, 384));
        assert!(
            std::fs::metadata(&path).unwrap().len() < std::fs::metadata(&wide).unwrap().len() / 10
        );
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(small(made(cache.path(), &wide, 384).unwrap()), path);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            written,
            "found, not made again"
        );
    }

    /// A picture changed on the disk is another picture to the cache.
    #[test]
    fn a_picture_changed_is_made_again() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let cover = a_picture(pictures.path(), "cover.png", 1000, 1000, false);
        let before = small(made(cache.path(), &cover, 128).unwrap());
        a_picture(pictures.path(), "cover.png", 1200, 800, false);
        let after = small(made(cache.path(), &cover, 128).unwrap());
        assert_ne!(before, after);
        assert_eq!(image::image_dimensions(&after).unwrap(), (192, 128));
    }

    /// The sides a new picture is warmed at come of one decoding, and a side
    /// the picture is no larger than gets none.
    #[test]
    fn warming_makes_every_side_the_picture_is_larger_than() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let cover = a_picture(pictures.path(), "cover.png", 300, 600, false);
        make(cache.path(), &cover, &WARM_SIDES).unwrap();
        let meta = std::fs::metadata(&cover).unwrap();
        assert!(kept_at(cache.path(), &tag_of(&cover, &meta, 128)).is_file());
        assert!(!kept_at(cache.path(), &tag_of(&cover, &meta, 384)).exists());
        assert!(matches!(
            made(cache.path(), &cover, 384).unwrap(),
            Drawn::Original { .. }
        ));
    }

    /// A picture already as small, a picture with transparency, and a file a
    /// small picture is not made of.
    #[test]
    fn what_is_small_already_or_no_picture_is_drawn_as_it_is() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let chip = a_picture(pictures.path(), "chip.png", 300, 100, false);
        assert!(matches!(
            made(cache.path(), &chip, 128).unwrap(),
            Drawn::Original { .. }
        ));

        let mark = a_picture(pictures.path(), "mark.png", 900, 900, true);
        let path = small(made(cache.path(), &mark, 384).unwrap());
        assert!(
            image::open(&path).unwrap().color().has_alpha(),
            "its transparency stays"
        );

        let gif = pictures.path().join("moving.gif");
        std::fs::write(&gif, b"GIF89a").unwrap();
        assert!(matches!(
            made(cache.path(), &gif, 384).unwrap(),
            Drawn::Original { .. }
        ));
        assert!(made(cache.path(), &pictures.path().join("gone.png"), 384).is_err());
    }

    /// A photograph's camera says which way up it is: the small picture is
    /// turned as the original is shown.
    #[test]
    fn a_photograph_is_turned_as_its_camera_says() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let path = pictures.path().join("turned.jpg");
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(800, 400, image::Rgb([200, 40, 40]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        std::fs::write(&path, with_orientation(&jpeg, 6)).unwrap();

        let turned = small(made(cache.path(), &path, 128).unwrap());
        assert_eq!(
            image::image_dimensions(&turned).unwrap(),
            (128, 256),
            "a landscape the camera held upright is drawn upright"
        );
    }

    /// A JPEG with an EXIF block saying `orientation`, put after its start.
    fn with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let tiff: Vec<u8> = [
            &b"MM\x00\x2a\x00\x00\x00\x08"[..],
            &[0x00, 0x01],
            &[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01],
            &[0x00, orientation, 0x00, 0x00],
            &[0x00, 0x00, 0x00, 0x00],
        ]
        .concat();
        let body: Vec<u8> = [&b"Exif\x00\x00"[..], &tiff].concat();
        let length = u16::try_from(body.len() + 2).unwrap().to_be_bytes();
        [&jpeg[..2], &[0xFF, 0xE1], &length, &body, &jpeg[2..]].concat()
    }

    #[test]
    fn a_side_asked_for_takes_the_next_one_up() {
        assert_eq!(side_for(40), 128);
        assert_eq!(side_for(128), 128);
        assert_eq!(side_for(200), 256);
        assert_eq!(side_for(500), 576);
        assert_eq!(side_for(5000), 768);
    }

    /// The window is answered with the small picture, with the file itself
    /// when no decoder here reads it, with nothing for a file it may not see,
    /// and with "you have it" when it has.
    #[test]
    fn the_window_is_answered_only_with_what_it_may_see() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let cover = a_picture(pictures.path(), "Обложка #1.png", 1200, 1200, false);
        let encoded = |path: &Path| {
            percent_encoding::utf8_percent_encode(
                &path.to_string_lossy(),
                percent_encoding::NON_ALPHANUMERIC,
            )
            .to_string()
        };
        let within = |path: &Path| path.starts_with(pictures.path());

        let got = answer(
            cache.path(),
            &format!("/{}", encoded(&cover)),
            Some("side=200"),
            None,
            within,
        );
        assert_eq!(got.status(), StatusCode::OK);
        assert_eq!(got.headers()[header::CONTENT_TYPE], "image/webp");
        let shown = image::load_from_memory(got.body()).unwrap();
        assert_eq!((shown.width(), shown.height()), (256, 256));

        let etag = got.headers()[header::ETAG].to_str().unwrap().to_owned();
        let again = answer(
            cache.path(),
            &format!("/{}", encoded(&cover)),
            Some("side=200"),
            Some(&etag),
            within,
        );
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert!(again.body().is_empty());

        let broken = pictures.path().join("broken.jpg");
        std::fs::write(&broken, b"not a picture").unwrap();
        let got = answer(cache.path(), &encoded(&broken), None, None, within);
        assert_eq!(got.status(), StatusCode::OK);
        assert_eq!(got.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(got.body(), b"not a picture");

        let elsewhere = tempfile::tempdir().unwrap();
        let other = a_picture(elsewhere.path(), "other.png", 600, 600, false);
        let refused = answer(cache.path(), &encoded(&other), None, None, within);
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        let climbing = pictures.path().join("..").join("other.png");
        let refused = answer(cache.path(), &encoded(&climbing), None, None, |_| true);
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        let gone = answer(
            cache.path(),
            &encoded(&pictures.path().join("gone.png")),
            None,
            None,
            within,
        );
        assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    }

    /// The sweep takes what nobody read for long, and leaves the rest.
    #[test]
    fn the_sweep_takes_only_what_went_unread() {
        let pictures = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let cover = a_picture(pictures.path(), "cover.png", 1000, 1000, false);
        let path = small(made(cache.path(), &cover, 128).unwrap());
        sweep(cache.path(), SystemTime::now());
        assert!(path.is_file());
        sweep(
            cache.path(),
            SystemTime::now() + KEEP + Duration::from_secs(60),
        );
        assert!(!path.exists());
        assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 0);
    }
}
