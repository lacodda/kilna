//! A picture of the space's kept as WebP (v0.260, ADR 0155): the bytes of
//! one picture written again, smaller, with everything it carried that a
//! WebP can carry.
//!
//! A photograph - a JPEG, or a PNG of a generator's render - is written
//! lossy at a quality the eye does not tell from the original; a picture
//! with transparency, and graphics of flat colours, without loss. Its
//! colour profile, its camera's notes (EXIF) and its XMP go along, so a
//! wide-gamut photograph keeps its colours and a viewer still reads the day
//! it was taken. It is turned the way its camera said, and says so no more.
//!
//! What a WebP cannot carry whole is kept as it is: a PNG of sixteen bits a
//! channel, an animated one, one with words written into it (a generator's
//! prompt, a workflow), a picture in a colour space other than RGB. So is a
//! picture the WebP would not make a tenth smaller.
//!
//! This module makes the bytes and judges them; which pictures are written
//! again, and what follows a file to its new name, is the [`sweep`]'s; the
//! originals wait in kilna's trash, [`held`], until a person lets them go.

pub mod held;
pub mod sweep;

use std::path::Path;

use crate::error::Result;

/// The quality a photograph is written at: past 90 the bytes grow fast for
/// nothing the eye sees; under it, the fine grain of a generated picture
/// begins to smear.
const QUALITY: f32 = 90.0;

/// The effort of the lossy encoder: the slowest and smallest. A picture is
/// written once.
const LOSSY_METHOD: i32 = 6;

/// The effort of the lossless encoder: past 4 a large picture takes many
/// seconds for a few percent.
const LOSSLESS_METHOD: i32 = 4;

/// At most this many colours in a picture without transparency make it
/// graphics - a logo, a screenshot, lettering - kept without loss. A
/// photograph or a render has tens of thousands.
const GRAPHICS_COLOURS: usize = 4096;

/// How many of a picture's pixels are looked at to count its colours.
const SAMPLED: usize = 1 << 18;

/// A WebP worth keeping is at most this share of the original's size.
const WORTH: f64 = 0.9;

/// What a picture is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A photograph: smaller, with a loss the eye does not see.
    Lossy,
    /// Transparency or graphics: every pixel as it was.
    Lossless,
}

/// Why a picture is kept as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Kept {
    /// Not a picture written again here: a WebP already, an animation, a
    /// vector, a format of its own (GIF, AVIF, HEIC, SVG, TIFF).
    NotConverted,
    /// An animated PNG: a WebP of it would be its first frame.
    Animated,
    /// Sixteen bits a channel: a WebP has eight.
    Deep,
    /// Words written into a PNG - a generator's prompt, a workflow - which a
    /// WebP has nowhere to keep.
    Words,
    /// A colour profile of another space than RGB - a print's CMYK, a grey.
    Colours,
    /// Not read whole by the decoder here.
    Unreadable,
    /// A WebP of it would not be a tenth smaller.
    NoGain,
    /// Brought back from the trash by a person: written as WebP once, and
    /// wanted as it was.
    Restored,
}

impl Kept {
    /// The word it is kept under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotConverted => "notConverted",
            Self::Animated => "animated",
            Self::Deep => "deep",
            Self::Words => "words",
            Self::Colours => "colours",
            Self::Unreadable => "unreadable",
            Self::NoGain => "noGain",
            Self::Restored => "restored",
        }
    }
}

/// A picture written as WebP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub bytes: Vec<u8>,
    pub kind: Kind,
}

/// The endings a picture is written again from.
const ENDINGS: [&str; 4] = ["jpg", "jpeg", "png", "bmp"];

/// Whether a file of this ending is one a WebP is made of.
pub fn converts(path: &Path) -> bool {
    path.extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .is_some_and(|ending| ENDINGS.contains(&ending.as_str()))
}

/// The picture at `path` as WebP, or why it is kept as it is.
pub fn webp_of(path: &Path) -> Result<std::result::Result<Made, Kept>> {
    if !converts(path) {
        return Ok(Err(Kept::NotConverted));
    }
    let original = std::fs::read(path)?;
    Ok(webp_of_bytes(&original))
}

/// [`webp_of`], of bytes already read.
pub fn webp_of_bytes(original: &[u8]) -> std::result::Result<Made, Kept> {
    use image::ImageDecoder;

    if let Some(kept) = png_kept(original) {
        return Err(kept);
    }
    let format = image::guess_format(original).map_err(|_| Kept::Unreadable)?;
    let mut decoder = image::ImageReader::with_format(std::io::Cursor::new(original), format)
        .into_decoder()
        .map_err(|_| Kept::Unreadable)?;
    let icc = decoder.icc_profile().map_err(|_| Kept::Unreadable)?;
    let mut exif = decoder.exif_metadata().map_err(|_| Kept::Unreadable)?;
    let xmp = decoder.xmp_metadata().map_err(|_| Kept::Unreadable)?;
    let orientation = decoder.orientation().map_err(|_| Kept::Unreadable)?;
    if let Some(icc) = &icc
        && icc.get(16..20) != Some(b"RGB ".as_slice())
    {
        return Err(Kept::Colours);
    }
    let mut picture = image::DynamicImage::from_decoder(decoder).map_err(|_| Kept::Unreadable)?;
    if matches!(
        picture.color(),
        image::ColorType::L16
            | image::ColorType::La16
            | image::ColorType::Rgb16
            | image::ColorType::Rgba16
            | image::ColorType::Rgb32F
            | image::ColorType::Rgba32F
    ) {
        return Err(Kept::Deep);
    }
    picture.apply_orientation(orientation);
    // The pixels are turned now: a viewer that read the old word would
    // turn them once more.
    if let Some(exif) = exif.as_mut() {
        let _ = image::metadata::Orientation::remove_from_exif_chunk(exif);
    }

    let alpha = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|p| p.0[3] < 255);
    let kind = if format == image::ImageFormat::Jpeg {
        Kind::Lossy
    } else if alpha || colours_at_most(&picture, GRAPHICS_COLOURS) {
        Kind::Lossless
    } else {
        Kind::Lossy
    };
    let encoded = encoded(&picture, alpha, kind).ok_or(Kept::Unreadable)?;
    let bytes = with_metadata(
        &encoded,
        (picture.width(), picture.height()),
        alpha,
        Metadata {
            icc: icc.as_deref(),
            exif: exif.as_deref(),
            xmp: xmp.as_deref(),
        },
    )
    .ok_or(Kept::Unreadable)?;

    // Read back before it is trusted: the same size, and without loss
    // every pixel the same.
    let back = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
        .map_err(|_| Kept::Unreadable)?;
    if (back.width(), back.height()) != (picture.width(), picture.height()) {
        return Err(Kept::Unreadable);
    }
    if kind == Kind::Lossless && back.to_rgba8() != picture.to_rgba8() {
        return Err(Kept::Unreadable);
    }
    if bytes.len() as f64 > original.len() as f64 * WORTH {
        return Err(Kept::NoGain);
    }
    Ok(Made { bytes, kind })
}

/// Why a PNG is kept as it is, read off its chunks: sixteen bits, frames,
/// words.
fn png_kept(bytes: &[u8]) -> Option<Kept> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !bytes.starts_with(SIGNATURE) {
        return None;
    }
    let mut at = SIGNATURE.len();
    while at + 8 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let name = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at + 8 + length)?;
        match name {
            b"IHDR" if data.get(8) == Some(&16) => return Some(Kept::Deep),
            b"acTL" => return Some(Kept::Animated),
            // XMP rides in an iTXt of its own, and goes along as XMP.
            b"iTXt" if data.starts_with(b"XML:com.adobe.xmp\0") => {}
            b"tEXt" | b"zTXt" | b"iTXt" => return Some(Kept::Words),
            b"IDAT" | b"IEND" => return None,
            _ => {}
        }
        at += 12 + length;
    }
    None
}

/// Whether `picture` has at most `most` colours, counted on a sample of
/// its pixels.
fn colours_at_most(picture: &image::DynamicImage, most: usize) -> bool {
    let pixels = picture.to_rgb8();
    let (all, _) = pixels.as_raw().as_chunks::<3>();
    let count = all.len().max(1);
    let step = count.div_ceil(SAMPLED).max(1);
    let mut seen = std::collections::HashSet::new();
    for pixel in all.iter().step_by(step) {
        seen.insert(*pixel);
        if seen.len() > most {
            return false;
        }
    }
    true
}

/// `picture` encoded as `kind`: its bytes as libwebp writes them.
fn encoded(picture: &image::DynamicImage, alpha: bool, kind: Kind) -> Option<Vec<u8>> {
    let mut config = webp::WebPConfig::new().ok()?;
    match kind {
        Kind::Lossy => {
            config.lossless = 0;
            config.quality = QUALITY;
            config.method = LOSSY_METHOD;
            // Colour edges as sharp as the eye sees them: the default
            // halves the colour's resolution in a blur.
            config.use_sharp_yuv = 1;
        }
        Kind::Lossless => {
            config.lossless = 1;
            config.quality = 75.0;
            config.method = LOSSLESS_METHOD;
            // The colour under a pixel nobody sees stays: an editor that
            // takes the transparency away finds the picture it was.
            config.exact = 1;
        }
    }
    let written = if alpha {
        let pixels = picture.to_rgba8();
        webp::Encoder::from_rgba(&pixels, pixels.width(), pixels.height())
            .encode_advanced(&config)
            .ok()?
            .to_vec()
    } else {
        let pixels = picture.to_rgb8();
        webp::Encoder::from_rgb(&pixels, pixels.width(), pixels.height())
            .encode_advanced(&config)
            .ok()?
            .to_vec()
    };
    Some(written)
}

/// What goes along with a picture.
struct Metadata<'a> {
    icc: Option<&'a [u8]>,
    exif: Option<&'a [u8]>,
    xmp: Option<&'a [u8]>,
}

/// The WebP `encoded` with `metadata` put in: the extended form, its chunks
/// in the order the format asks - the header, the colour profile, the
/// picture, then EXIF and XMP. `encoded` as it was when there is nothing to
/// add. None for bytes that are not a WebP.
fn with_metadata(
    encoded: &[u8],
    (width, height): (u32, u32),
    alpha: bool,
    metadata: Metadata<'_>,
) -> Option<Vec<u8>> {
    let Metadata { icc, exif, xmp } = metadata;
    if icc.is_none() && exif.is_none() && xmp.is_none() {
        return Some(encoded.to_vec());
    }
    if encoded.get(..4) != Some(b"RIFF".as_slice())
        || encoded.get(8..12) != Some(b"WEBP".as_slice())
    {
        return None;
    }
    // The picture's own chunks, without a header of the encoder's.
    let mut picture = Vec::new();
    let mut at = 12;
    while at + 8 <= encoded.len() {
        let name = &encoded[at..at + 4];
        let length = u32::from_le_bytes(encoded[at + 4..at + 8].try_into().ok()?) as usize;
        let padded = length + (length & 1);
        let chunk = encoded.get(at..at + 8 + padded)?;
        if name != b"VP8X" {
            picture.extend_from_slice(chunk);
        }
        at += 8 + padded;
    }

    let mut flags = 0_u8;
    if icc.is_some() {
        flags |= 0x20;
    }
    if alpha {
        flags |= 0x10;
    }
    if exif.is_some() {
        flags |= 0x08;
    }
    if xmp.is_some() {
        flags |= 0x04;
    }
    let mut header = vec![flags, 0, 0, 0];
    header.extend_from_slice(&(width.checked_sub(1)?).to_le_bytes()[..3]);
    header.extend_from_slice(&(height.checked_sub(1)?).to_le_bytes()[..3]);

    let mut body = b"WEBP".to_vec();
    push_chunk(&mut body, b"VP8X", &header)?;
    if let Some(icc) = icc {
        push_chunk(&mut body, b"ICCP", icc)?;
    }
    body.extend_from_slice(&picture);
    if let Some(exif) = exif {
        push_chunk(&mut body, b"EXIF", exif)?;
    }
    if let Some(xmp) = xmp {
        push_chunk(&mut body, b"XMP ", xmp)?;
    }
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&u32::try_from(body.len()).ok()?.to_le_bytes());
    file.extend_from_slice(&body);
    Some(file)
}

/// A chunk of a RIFF file: its name, its length, its data, and a byte to
/// make it even.
fn push_chunk(into: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) -> Option<()> {
    into.extend_from_slice(name);
    into.extend_from_slice(&u32::try_from(data.len()).ok()?.to_le_bytes());
    into.extend_from_slice(data);
    if data.len() % 2 == 1 {
        into.push(0);
    }
    Some(())
}

/// The endings every platform takes a picture in.
const PLATFORM_ENDINGS: [&str; 3] = ["jpg", "jpeg", "png"];

/// The quality a platform's copy of a picture is written at: a thumbnail's
/// own limit, two megabytes on a video platform, is met by a picture of
/// the size it asks for.
const PLATFORM_QUALITY: u8 = 92;

/// The picture at `path` as a platform takes it (v0.260): itself when it is
/// a JPEG or a PNG already, else a copy written at `dir/name` - a PNG when it
/// has transparency, a JPEG otherwise - turned the way it was meant to be
/// seen and carrying its colour profile. A space's pictures may be WebP; what
/// goes out is what every platform reads.
pub fn platform_copy(path: &Path, dir: &Path, name: &str) -> Result<std::path::PathBuf> {
    use image::{ImageDecoder, ImageEncoder};

    let ending = path
        .extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if PLATFORM_ENDINGS.contains(&ending.as_str()) {
        return Ok(path.to_path_buf());
    }
    // Named apart from `Error::refused`, so the gate that reads every
    // refusal by its literal code sees the one below and no other.
    let not_written = |cause: String| {
        crate::error::Error::refused("pictures.platformCopy")
            .param("path", path.to_string_lossy().into_owned())
            .param("cause", cause)
    };
    let mut decoder = image::ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(|cause| not_written(cause.to_string()))?;
    let icc = decoder.icc_profile().ok().flatten();
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture = image::DynamicImage::from_decoder(decoder)
        .map_err(|cause| not_written(cause.to_string()))?;
    picture.apply_orientation(orientation);
    std::fs::create_dir_all(dir)?;
    let transparent = picture.color().has_alpha() && has_transparency(&picture.to_rgba8());
    let out = dir.join(format!(
        "{name}.{}",
        if transparent { "png" } else { "jpg" }
    ));
    let mut bytes = Vec::new();
    if transparent {
        let rgba = picture.to_rgba8();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        encoder
            .write_image(
                &rgba,
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|cause| not_written(cause.to_string()))?;
    } else {
        let rgb = picture.to_rgb8();
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, PLATFORM_QUALITY);
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        encoder
            .write_image(
                &rgb,
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|cause| not_written(cause.to_string()))?;
    }
    std::fs::write(&out, bytes)?;
    Ok(out)
}

/// Whether any pixel lets what is behind it through.
fn has_transparency(rgba: &image::RgbaImage) -> bool {
    rgba.pixels().any(|pixel| pixel.0[3] < u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageDecoder;

    /// A photograph-like picture: grain everywhere, as a render has.
    fn grain(width: u32, height: u32) -> image::RgbImage {
        let mut seed = 11_u32;
        image::RgbImage::from_fn(width, height, |x, y| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let noise = (seed >> 24) as u8 / 8;
            image::Rgb([
                ((x * 255) / width) as u8 / 2 + noise,
                ((y * 255) / height) as u8 / 2 + noise,
                128 + noise,
            ])
        })
    }

    fn png_of(picture: &image::DynamicImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        picture
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    fn jpeg_of(picture: &image::RgbImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 97)
            .encode_image(picture)
            .unwrap();
        bytes
    }

    /// A JPEG with an APP1 segment of EXIF saying `orientation`, and one of
    /// an sRGB-like colour profile, put after its start.
    fn with_exif_and_icc(jpeg: &[u8], orientation: u8, icc: &[u8]) -> Vec<u8> {
        let tiff: Vec<u8> = [
            &b"MM\x00\x2a\x00\x00\x00\x08"[..],
            &[0x00, 0x01],
            &[0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01],
            &[0x00, orientation, 0x00, 0x00],
            &[0x00, 0x00, 0x00, 0x00],
        ]
        .concat();
        let exif: Vec<u8> = [&b"Exif\x00\x00"[..], &tiff].concat();
        let app1 = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
        let profile: Vec<u8> = [&b"ICC_PROFILE\x00\x01\x01"[..], icc].concat();
        let app2 = u16::try_from(profile.len() + 2).unwrap().to_be_bytes();
        [
            &jpeg[..2],
            &[0xFF, 0xE1],
            &app1,
            &exif,
            &[0xFF, 0xE2],
            &app2,
            &profile,
            &jpeg[2..],
        ]
        .concat()
    }

    /// A colour profile's header, of the colour space `space`, and a body.
    fn profile(space: &[u8; 4]) -> Vec<u8> {
        let mut icc = vec![0_u8; 132];
        icc[..4].copy_from_slice(&132_u32.to_be_bytes());
        icc[12..16].copy_from_slice(b"mntr");
        icc[16..20].copy_from_slice(space);
        icc[20..24].copy_from_slice(b"XYZ ");
        icc[36..40].copy_from_slice(b"acsp");
        icc
    }

    /// A photograph is written lossy and much smaller, turned as its camera
    /// said, with its colour profile and its camera's notes along - the
    /// orientation in them now saying "as it is".
    #[test]
    fn a_photograph_is_written_lossy_with_what_it_carried() {
        let jpeg = with_exif_and_icc(&jpeg_of(&grain(900, 600)), 6, &profile(b"RGB "));
        let made = webp_of_bytes(&jpeg).unwrap();
        assert_eq!(made.kind, Kind::Lossy);
        assert!(made.bytes.len() < jpeg.len() * 9 / 10);

        let mut back = image::ImageReader::with_format(
            std::io::Cursor::new(&made.bytes),
            image::ImageFormat::WebP,
        )
        .into_decoder()
        .unwrap();
        assert_eq!(back.dimensions(), (600, 900), "turned upright");
        assert_eq!(back.icc_profile().unwrap(), Some(profile(b"RGB ")));
        let exif = back.exif_metadata().unwrap().expect("the camera's notes");
        assert_eq!(
            image::metadata::Orientation::from_exif_chunk(&exif),
            Some(image::metadata::Orientation::NoTransforms)
        );
    }

    /// Graphics and transparency are written without loss: every pixel
    /// comes back as it was.
    #[test]
    fn graphics_and_transparency_lose_nothing() {
        let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(800, 500, |x, y| {
            if (x / 40 + y / 40) % 2 == 0 {
                image::Rgb([230, 40, 90])
            } else {
                image::Rgb([20, 20, 30])
            }
        }));
        let made = webp_of_bytes(&png_of(&flat)).unwrap();
        assert_eq!(made.kind, Kind::Lossless);
        let back = image::load_from_memory(&made.bytes).unwrap();
        assert_eq!(back.to_rgb8(), flat.to_rgb8());

        let mark = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(600, 400, |x, y| {
            if x < 300 {
                image::Rgba([(x % 256) as u8, (y % 256) as u8, 200, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            }
        }));
        let made = webp_of_bytes(&png_of(&mark)).unwrap();
        assert_eq!(made.kind, Kind::Lossless);
        let back = image::load_from_memory(&made.bytes).unwrap();
        assert_eq!(back.to_rgba8(), mark.to_rgba8());
    }

    /// A render saved as PNG, with no transparency, is a photograph.
    #[test]
    fn a_render_saved_as_png_is_a_photograph() {
        let render = image::DynamicImage::ImageRgb8(grain(900, 600));
        let png = png_of(&render);
        let made = webp_of_bytes(&png).unwrap();
        assert_eq!(made.kind, Kind::Lossy);
        assert!(made.bytes.len() < png.len() / 3);
    }

    /// What a WebP cannot carry whole is kept as it is.
    #[test]
    fn what_a_webp_cannot_carry_is_kept() {
        let render = image::DynamicImage::ImageRgb8(grain(300, 200));
        let png = png_of(&render);
        // A chunk put before the picture's data, as an encoder writes it.
        let with_chunk = |name: &[u8; 4], data: &[u8]| {
            let first = 8 + 12 + 13;
            let mut chunk = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
            chunk.extend_from_slice(name);
            chunk.extend_from_slice(data);
            chunk.extend_from_slice(&[0, 0, 0, 0]);
            [&png[..first], &chunk, &png[first..]].concat()
        };
        assert_eq!(
            webp_of_bytes(&with_chunk(b"tEXt", b"parameters\x00a castle, night")),
            Err(Kept::Words)
        );
        assert_eq!(
            webp_of_bytes(&with_chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0])),
            Err(Kept::Animated)
        );
        let deep = image::DynamicImage::ImageRgb16(render.to_rgb16());
        assert_eq!(webp_of_bytes(&png_of(&deep)), Err(Kept::Deep));

        let print = with_exif_and_icc(&jpeg_of(&grain(300, 200)), 1, &profile(b"CMYK"));
        assert_eq!(webp_of_bytes(&print), Err(Kept::Colours));

        assert_eq!(webp_of_bytes(b"not a picture"), Err(Kept::Unreadable));
        assert!(!converts(Path::new("moving.gif")));
        assert!(!converts(Path::new("already.webp")));
        assert!(converts(Path::new("Cover.JPG")));
    }

    /// A picture already as small as a WebP would make it is kept.
    #[test]
    fn a_picture_a_webp_would_not_shrink_is_kept() {
        // Squeezed hard already: a WebP at the quality kept here is larger.
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 15)
            .encode_image(&grain(400, 300))
            .unwrap();
        assert_eq!(webp_of_bytes(&jpeg), Err(Kept::NoGain));
    }

    #[test]
    fn a_platform_is_handed_a_jpeg_or_a_png() {
        let dir = tempfile::tempdir().unwrap();
        let photograph = dir.path().join("cover.webp");
        std::fs::write(
            &photograph,
            webp_of_bytes(&jpeg_of(&grain(300, 200))).unwrap().bytes,
        )
        .unwrap();
        let mut clear = image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 30, 255]));
        clear.put_pixel(3, 3, image::Rgba([0, 0, 0, 0]));
        let mark = dir.path().join("mark.webp");
        std::fs::write(
            &mark,
            webp_of_bytes(&png_of(&image::DynamicImage::ImageRgba8(clear)))
                .unwrap()
                .bytes,
        )
        .unwrap();
        let png = dir.path().join("still.png");
        std::fs::write(&png, png_of(&image::DynamicImage::ImageRgb8(grain(32, 32)))).unwrap();
        let out = dir.path().join("out");

        let copy = platform_copy(&photograph, &out, "r1").unwrap();
        assert_eq!(copy, out.join("r1.jpg"));
        assert_eq!(
            image::ImageReader::open(&copy)
                .unwrap()
                .with_guessed_format()
                .unwrap()
                .format(),
            Some(image::ImageFormat::Jpeg)
        );
        assert_eq!(image::image_dimensions(&copy).unwrap(), (300, 200));
        assert_eq!(
            platform_copy(&mark, &out, "r2").unwrap(),
            out.join("r2.png")
        );
        assert_eq!(
            platform_copy(&png, &out, "r3").unwrap(),
            png,
            "a PNG goes as it is"
        );
    }
}
