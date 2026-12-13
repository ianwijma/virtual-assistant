//! Scaling an uploaded picture down to the one copy the server keeps.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};

/// The picture is scaled to fit inside this many pixels on each side.
pub const WALLPAPER_MAX_SIDE_PX: u32 = 2560;

/// The JPEG quality of the stored copy.
const JPEG_QUALITY: u8 = 85;

/// The scaled copy.
#[derive(Debug)]
pub struct ScaledPicture {
    pub jpeg_bytes: Vec<u8>,
    pub width_px: u32,
    pub height_px: u32,
}

/// Why a picture was not accepted.
#[derive(Debug, PartialEq, Eq)]
pub enum ScaleError {
    /// Not a JPEG, PNG or WebP file.
    Unsupported,
    /// The file claims a format but cannot be read.
    Unreadable,
}

/// Read a JPEG, PNG or WebP picture, fit it inside 2560 x 2560 pixels (never larger than
/// it was) and encode it as JPEG.
pub fn scale_picture(bytes: &[u8]) -> Result<ScaledPicture, ScaleError> {
    let format = image::guess_format(bytes).map_err(|_| ScaleError::Unsupported)?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP
    ) {
        return Err(ScaleError::Unsupported);
    }
    let decoded =
        image::load_from_memory_with_format(bytes, format).map_err(|_| ScaleError::Unreadable)?;
    let fitted =
        if decoded.width() > WALLPAPER_MAX_SIDE_PX || decoded.height() > WALLPAPER_MAX_SIDE_PX {
            decoded.resize(
                WALLPAPER_MAX_SIDE_PX,
                WALLPAPER_MAX_SIDE_PX,
                FilterType::Triangle,
            )
        } else {
            decoded
        };
    let rgb = DynamicImage::ImageRgb8(fitted.to_rgb8());
    let mut jpeg_bytes = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(
        Cursor::new(&mut jpeg_bytes),
        JPEG_QUALITY,
    ))
    .map_err(|_| ScaleError::Unreadable)?;
    Ok(ScaledPicture {
        jpeg_bytes,
        width_px: rgb.width(),
        height_px: rgb.height(),
    })
}
