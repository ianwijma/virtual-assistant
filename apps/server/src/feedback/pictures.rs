//! The pictures of a report. Each is decoded and written anew, so that nothing
//! but what is seen in it is kept: a photo can carry its place, device and time.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use heem_core::ports::PortError;
use heem_protocol::feedback::{REPORT_PICTURE_BYTES_MAX, REPORT_PICTURES_MAX};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage};

use crate::files::{create_private_dir, write_private_atomic};
use crate::identity::secrets::new_id;

/// The most pixels of one side of a picture that comes in.
const SIDE_IN_MAX: u32 = 10_000;

/// The most memory one picture may take while it is read.
const DECODE_BYTES_MAX: u64 = 200 * 1024 * 1024;

/// The most pixels of one side of a picture that is kept.
const SIDE_KEPT_MAX: u32 = 2_000;

const JPEG_QUALITY: u8 = 85;

/// Why the pictures of a report are not taken. The report is not kept then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureProblem {
    TooMany,
    TooLarge,
    NotAPicture,
}

/// A picture made anew.
pub struct CleanPicture {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Every picture of a report made anew, or why one is not taken. It takes a
/// while: not for an async thread.
pub fn clean_pictures(pictures_base64: &[String]) -> Result<Vec<CleanPicture>, PictureProblem> {
    if pictures_base64.len() > REPORT_PICTURES_MAX {
        return Err(PictureProblem::TooMany);
    }
    pictures_base64
        .iter()
        .map(|picture| {
            if picture.len() > REPORT_PICTURE_BYTES_MAX.div_ceil(3) * 4 {
                return Err(PictureProblem::TooLarge);
            }
            let file = STANDARD
                .decode(picture)
                .map_err(|_| PictureProblem::NotAPicture)?;
            clean(&file).ok_or(PictureProblem::NotAPicture)
        })
        .collect()
}

fn clean(file: &[u8]) -> Option<CleanPicture> {
    let format = image::guess_format(file)
        .ok()
        .filter(|format| matches!(format, ImageFormat::Jpeg | ImageFormat::Png))?;
    let mut reader = ImageReader::with_format(Cursor::new(file), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(SIDE_IN_MAX);
    limits.max_image_height = Some(SIDE_IN_MAX);
    limits.max_alloc = Some(DECODE_BYTES_MAX);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    // How the camera was held is one of the facts that go, so it is done first.
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > SIDE_KEPT_MAX {
        picture = picture.thumbnail(SIDE_KEPT_MAX, SIDE_KEPT_MAX);
    }
    let seen = on_white(&picture);
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&seen)
        .ok()?;
    Some(CleanPicture {
        jpeg,
        width: seen.width(),
        height: seen.height(),
    })
}

/// A JPEG has no see-through parts: they become white, and what was hidden
/// under them is gone.
fn on_white(picture: &DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.to_rgb8();
    }
    let with_alpha = picture.to_rgba8();
    RgbImage::from_fn(with_alpha.width(), with_alpha.height(), |x, y| {
        let [red, green, blue, alpha] = with_alpha.get_pixel(x, y).0;
        let over = |part: u8| {
            let (part, alpha) = (u32::from(part), u32::from(alpha));
            ((part * alpha + 255 * (255 - alpha)) / 255) as u8
        };
        Rgb([over(red), over(green), over(blue)])
    })
}

/// The folder with the picture files.
pub struct PictureFolder {
    folder: PathBuf,
}

impl PictureFolder {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            folder: data_dir.join("feedback-pictures"),
        }
    }

    /// Write a file, and give its name.
    pub fn write(&self, jpeg: &[u8]) -> Result<String, PortError> {
        let name = format!("{}.jpg", new_id());
        create_private_dir(&self.folder)
            .and_then(|()| write_private_atomic(&self.folder.join(&name), jpeg))
            .map_err(|error| PortError::other(format!("a picture was not written: {error}")))?;
        Ok(name)
    }

    /// The file of this name, which the server gave it itself.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, PortError> {
        std::fs::read(self.folder.join(name))
            .map_err(|error| PortError::other(format!("a picture was not read: {error}")))
    }

    pub fn delete(&self, name: &str) {
        if let Err(error) = std::fs::remove_file(self.folder.join(name)) {
            tracing::warn!("a picture of a report was not deleted: {error}");
        }
    }
}

/// A small JPEG that says it was turned, and where it was taken.
#[cfg(test)]
pub(super) fn photo_with_hidden_facts() -> Vec<u8> {
    let mut jpeg = Vec::new();
    let pixels = RgbImage::from_pixel(8, 4, Rgb([200, 30, 30]));
    JpegEncoder::new(&mut jpeg).encode_image(&pixels).unwrap();
    // TIFF, little endian: the orientation 6 (a quarter turn), and a text.
    let mut exif =
        b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    exif.extend_from_slice(b"SECRET PLACE");
    let mut photo = jpeg[..2].to_vec();
    photo.extend_from_slice(&[0xff, 0xe1]);
    photo.extend_from_slice(&(exif.len() as u16 + 2).to_be_bytes());
    photo.extend_from_slice(&exif);
    photo.extend_from_slice(&jpeg[2..]);
    photo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_facts_go_and_the_picture_stands_upright() {
        let photo = photo_with_hidden_facts();
        let holds = |file: &[u8], text: &[u8]| file.windows(text.len()).any(|part| part == text);
        assert!(holds(&photo, b"SECRET PLACE"));
        let cleaned = clean_pictures(&[STANDARD.encode(&photo)]).ok().unwrap();
        assert!(!holds(&cleaned[0].jpeg, b"SECRET"));
        assert!(!holds(&cleaned[0].jpeg, b"Exif"));
        assert_eq!((cleaned[0].width, cleaned[0].height), (4, 8));
    }

    #[test]
    fn what_is_too_much_or_no_picture_is_refused() {
        let photo = STANDARD.encode(photo_with_hidden_facts());
        let problem = |pictures: Vec<String>| clean_pictures(&pictures).err();
        assert_eq!(
            problem(vec![photo.clone(); REPORT_PICTURES_MAX + 1]),
            Some(PictureProblem::TooMany)
        );
        assert_eq!(
            problem(vec!["A".repeat(REPORT_PICTURE_BYTES_MAX * 2)]),
            Some(PictureProblem::TooLarge)
        );
        for file in [&b"<svg></svg>"[..], b"GIF89a", b"\xff\xd8\xff broken"] {
            assert_eq!(
                problem(vec![photo.clone(), STANDARD.encode(file)]),
                Some(PictureProblem::NotAPicture)
            );
        }
        // A wide picture is made smaller.
        let mut wide = Vec::new();
        RgbImage::new(4_000, 10)
            .write_to(&mut Cursor::new(&mut wide), ImageFormat::Png)
            .unwrap();
        let cleaned = clean_pictures(&[STANDARD.encode(wide)]).ok().unwrap();
        assert_eq!(cleaned[0].width, SIDE_KEPT_MAX);
    }
}
