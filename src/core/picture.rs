//! Pictures on a map: which files they are, and how they are read and written.
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::metadata::Orientation;
use image::{DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader};
use std::io::Cursor;

/// The kinds of files that can be shown.
pub const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "bmp"];

/// A picture with more points than this is refused. No camera takes one, but a small file can claim
/// any size, and making room for it would end the program.
const MOST_POINTS: u64 = 100_000_000;
/// A file with more bytes than this is not even read.
pub const MOST_BYTES: u64 = 100_000_000;

/// Four bytes per point: red, green, blue, opacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Whether the name is that of a picture. What is inside is only known after reading it.
pub fn is_picture(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    KINDS.iter().any(|kind| ext.eq_ignore_ascii_case(kind))
}

fn decoder(bytes: &[u8]) -> Option<(impl ImageDecoder + '_, Orientation)> {
    // The content decides, not the name: screenshots saved as `.jpg` are often PNG.
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut decoder = reader.into_decoder().ok()?;
    // Phones save every photo lying on its side and note how it was held.
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (w, h) = decoder.dimensions();
    let points = u64::from(w) * u64::from(h);
    (1..=MOST_POINTS).contains(&points).then_some((decoder, turned))
}

/// Width and height as the picture is seen, without reading all of it. `None`: not a picture this
/// program can read.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    let (decoder, turned) = decoder(bytes)?;
    let (w, h) = decoder.dimensions();
    let lying = matches!(
        turned,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    Some(if lying { (h, w) } else { (w, h) })
}

/// Reads a picture the right way up. One that is longer than `longest` on a side is made smaller:
/// more points than a screen has only take memory.
pub fn decode(bytes: &[u8], longest: u32) -> Option<Pixels> {
    let (decoder, turned) = decoder(bytes)?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if picture.width().max(picture.height()) > longest {
        picture = picture.thumbnail(longest, longest);
    }
    picture.apply_orientation(turned);
    let rgba = picture.into_rgba8();
    let (width, height) = (rgba.width() as usize, rgba.height() as usize);
    Some(Pixels { width, height, rgba: rgba.into_raw() })
}

/// The picture as a PNG file. Speed counts more than the last bytes: the user is waiting for the
/// picture to appear.
pub fn encode(picture: &Pixels) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive);
    let (w, h) = (u32::try_from(picture.width).ok()?, u32::try_from(picture.height).ok()?);
    if picture.rgba.len() != picture.width * picture.height * 4 || w == 0 || h == 0 {
        return None;
    }
    encoder.write_image(&picture.rgba, w, h, ExtendedColorType::Rgba8).ok()?;
    Some(out)
}
