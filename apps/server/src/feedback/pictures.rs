//! The pictures of a report. Each is decoded and written anew, so that nothing
//! but what is seen in it is kept: a photo can carry its place, device and time.

use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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

/// The most bytes one picture may unpack to. A small file can hold a very large
/// picture, so this is looked at before it is unpacked. The page makes a picture
/// at most 1,600 pixels a side, which is 10 MB.
const DECODE_BYTES_MAX: u64 = 32 * 1024 * 1024;

/// Held while a picture is unpacked: one at a time, of all reports together.
static UNPACKING: Mutex<()> = Mutex::new(());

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
    if decoder.total_bytes() > DECODE_BYTES_MAX {
        return None;
    }
    // How the camera was held is one of the facts that go, so it is done here.
    let orientation = decoder.orientation().ok()?;
    let one_at_a_time = UNPACKING.lock().unwrap_or_else(|held| held.into_inner());
    let picture = DynamicImage::from_decoder(decoder).ok()?;
    // Before it is made smaller, which mixes a pixel with the ones beside it.
    let mut picture = DynamicImage::ImageRgb8(on_white(picture));
    if picture.width().max(picture.height()) > SIDE_KEPT_MAX {
        picture = picture.thumbnail(SIDE_KEPT_MAX, SIDE_KEPT_MAX);
    }
    drop(one_at_a_time);
    picture.apply_orientation(orientation);
    let seen = picture.into_rgb8();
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
fn on_white(picture: DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.into_rgb8();
    }
    let with_alpha = picture.into_rgba8();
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

    /// Delete every file that is not one of these: a server that stopped while
    /// it stored a report leaves files that no report names.
    pub fn delete_all_but(&self, kept: &HashSet<String>) {
        // There is no folder before the first picture.
        let Ok(files) = std::fs::read_dir(&self.folder) else {
            return;
        };
        for file in files.flatten() {
            let is_file = file.file_type().is_ok_and(|kind| kind.is_file());
            if let Some(name) = file.file_name().to_str()
                && is_file
                && !kept.contains(name)
            {
                self.delete(name);
            }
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
        // A small file that unpacks to far more is refused before it does.
        let mut huge = Vec::new();
        image::GrayImage::new(9_000, 9_000)
            .write_to(&mut Cursor::new(&mut huge), ImageFormat::Png)
            .unwrap();
        assert!(huge.len() < REPORT_PICTURE_BYTES_MAX);
        assert_eq!(
            problem(vec![STANDARD.encode(huge)]),
            Some(PictureProblem::NotAPicture)
        );
    }

    #[test]
    fn what_is_hidden_under_see_through_parts_never_shows() {
        // Red that cannot be seen, beside white that can, in a picture that is
        // made smaller.
        let drawn = image::RgbaImage::from_fn(4_000, 8, |x, _| {
            image::Rgba(if x % 2 == 0 {
                [255, 0, 0, 0]
            } else {
                [255, 255, 255, 255]
            })
        });
        let mut png = Vec::new();
        drawn
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let cleaned = clean_pictures(&[STANDARD.encode(png)]).ok().unwrap();
        let seen = image::load_from_memory(&cleaned[0].jpeg)
            .unwrap()
            .into_rgb8();
        assert!(
            seen.pixels()
                .all(|pixel| pixel.0.iter().all(|&part| part > 250))
        );
    }
}
