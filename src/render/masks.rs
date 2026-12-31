use image::imageops::{self, FilterType};
use image::{GrayImage, Luma, RgbaImage};
use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

const KAPPA: f32 = 0.552_284_8;

fn rasterize(size: u32, path: Option<Path>) -> GrayImage {
    let mut mask = GrayImage::new(size, size);
    let (Some(mut pixmap), Some(path)) = (Pixmap::new(size, size), path) else {
        return mask;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    for (x, y, pixel) in mask.enumerate_pixels_mut() {
        let alpha = pixmap.pixel(x, y).map_or(0, |value| value.alpha());
        *pixel = Luma([alpha]);
    }
    mask
}

fn rounded_rect_path(side: f32, radius: f32) -> Option<Path> {
    let radius = radius.min(side / 2.0);
    let handle = radius * (1.0 - KAPPA);
    let mut builder = PathBuilder::new();
    builder.move_to(radius, 0.0);
    builder.line_to(side - radius, 0.0);
    builder.cubic_to(side - handle, 0.0, side, handle, side, radius);
    builder.line_to(side, side - radius);
    builder.cubic_to(
        side,
        side - handle,
        side - handle,
        side,
        side - radius,
        side,
    );
    builder.line_to(radius, side);
    builder.cubic_to(handle, side, 0.0, side - handle, 0.0, side - radius);
    builder.line_to(0.0, radius);
    builder.cubic_to(0.0, handle, handle, 0.0, radius, 0.0);
    builder.close();
    builder.finish()
}

pub fn rounded_square(size: u32, corner_diameter: u32) -> GrayImage {
    rasterize(
        size,
        rounded_rect_path(size as f32, corner_diameter as f32 / 2.0),
    )
}

pub fn circle(size: u32) -> GrayImage {
    let path = Rect::from_xywh(0.0, 0.0, size as f32, size as f32).and_then(PathBuilder::from_oval);
    rasterize(size, path)
}

pub fn center_square(source: &RgbaImage) -> RgbaImage {
    let side = source.width().min(source.height());
    let left = (source.width() - side) / 2;
    let top = (source.height() - side) / 2;
    imageops::crop_imm(source, left, top, side, side).to_image()
}

pub fn multiply_alpha(image: &mut RgbaImage, mask: &GrayImage) {
    for (pixel, level) in image.pixels_mut().zip(mask.pixels()) {
        pixel[3] = scale_channel(pixel[3], level[0]);
    }
}

pub fn scale_channel(value: u8, factor: u8) -> u8 {
    ((u16::from(value) * u16::from(factor) + 127) / 255) as u8
}

pub fn masked_square(source: &RgbaImage, size: u32, mask: &GrayImage) -> RgbaImage {
    let mut square = imageops::resize(&center_square(source), size, size, FilterType::CatmullRom);
    multiply_alpha(&mut square, mask);
    square
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_mask_is_opaque_in_center_and_clear_in_corner() {
        let mask = circle(64);
        assert_eq!(mask.get_pixel(32, 32)[0], 255);
        assert_eq!(mask.get_pixel(0, 0)[0], 0);
    }

    #[test]
    fn rounded_square_keeps_edges_opaque() {
        let mask = rounded_square(100, 20);
        assert_eq!(mask.get_pixel(50, 0)[0], 255);
        assert_eq!(mask.get_pixel(0, 0)[0], 0);
    }
}
