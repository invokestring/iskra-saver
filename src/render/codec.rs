use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageFormat, ImageReader, Limits, RgbaImage};

use crate::error::Result;

const MAX_DECODED_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const READABLE_FORMATS: [ImageFormat; 5] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::WebP,
    ImageFormat::Bmp,
    ImageFormat::Gif,
];

fn decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits
}

pub fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    if !reader
        .format()
        .is_some_and(|format| READABLE_FORMATS.contains(&format))
    {
        return None;
    }
    reader.limits(decode_limits());
    match reader.decode() {
        Ok(image) => Some(image.into_rgba8()),
        Err(error) => {
            tracing::debug!("Image could not be decoded: {error}");
            None
        }
    }
}

pub fn decode_file(path: &Path) -> Option<RgbaImage> {
    match std::fs::read(path) {
        Ok(bytes) => decode(&bytes),
        Err(error) => {
            tracing::debug!("Image {} could not be read: {error}", path.display());
            None
        }
    }
}

pub fn encode_png(image: &RgbaImage) -> Result<Vec<u8>> {
    encode_png_with(image, CompressionType::Default)
}

pub fn encode_png_fast(image: &RgbaImage) -> Result<Vec<u8>> {
    encode_png_with(image, CompressionType::Fast)
}

fn encode_png_with(image: &RgbaImage, compression: CompressionType) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    image.write_with_encoder(PngEncoder::new_with_quality(
        &mut buffer,
        compression,
        FilterType::Adaptive,
    ))?;
    Ok(buffer)
}

pub fn encode_jpeg(image: &RgbaImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = DynamicImage::ImageRgba8(image.clone()).into_rgb8();
    let mut buffer = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut buffer, quality))?;
    Ok(buffer)
}
