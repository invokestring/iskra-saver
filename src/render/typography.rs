use std::path::Path;

use ab_glyph::{Font, FontArc, OutlinedGlyph, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InkBox {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl InkBox {
    pub fn bottom(self) -> i32 {
        self.top + self.height
    }
}

pub struct Typeface {
    font: FontArc,
}

impl Typeface {
    pub fn load(path: &Path) -> Result<Self> {
        let data = std::fs::read(path)?;
        let font = FontArc::try_from_vec(data)
            .map_err(|error| Error::invalid(format!("banner font: {error}")))?;
        Ok(Self { font })
    }

    fn scale(&self, size: f32) -> PxScale {
        let em = self.font.units_per_em().unwrap_or(1.0);
        PxScale::from(size * self.font.height_unscaled() / em)
    }

    fn outlines(&self, text: &str, size: f32) -> Vec<OutlinedGlyph> {
        let scaled = self.font.as_scaled(self.scale(size));
        let mut pen = 0.0;
        let mut previous = None;
        let mut outlines = Vec::new();
        for character in text.chars() {
            let id = scaled.glyph_id(character);
            if let Some(previous) = previous {
                pen += scaled.kern(previous, id);
            }
            let glyph = id.with_scale_and_position(scaled.scale(), point(pen, 0.0));
            pen += scaled.h_advance(id);
            previous = Some(id);
            outlines.extend(self.font.outline_glyph(glyph));
        }
        outlines
    }

    pub fn ink_box(&self, text: &str, size: f32) -> InkBox {
        let outlines = self.outlines(text, size);
        let Some(first) = outlines.first() else {
            return InkBox::default();
        };
        let mut bounds = first.px_bounds();
        for outline in &outlines[1..] {
            let next = outline.px_bounds();
            bounds.min.x = bounds.min.x.min(next.min.x);
            bounds.min.y = bounds.min.y.min(next.min.y);
            bounds.max.x = bounds.max.x.max(next.max.x);
            bounds.max.y = bounds.max.y.max(next.max.y);
        }
        let (left, top) = (bounds.min.x.floor() as i32, bounds.min.y.floor() as i32);
        InkBox {
            left,
            top,
            width: bounds.max.x.ceil() as i32 - left,
            height: bounds.max.y.ceil() as i32 - top,
        }
    }

    pub fn draw(
        &self,
        canvas: &mut RgbaImage,
        text: &str,
        size: f32,
        color: [u8; 3],
        ink_left: i32,
        baseline: i32,
    ) {
        let origin_x = ink_left - self.ink_box(text, size).left;
        for outline in self.outlines(text, size) {
            let bounds = outline.px_bounds();
            let (base_x, base_y) = (
                origin_x + bounds.min.x as i32,
                baseline + bounds.min.y as i32,
            );
            outline.draw(|x, y, coverage| {
                let (px, py) = (base_x + x as i32, base_y + y as i32);
                if let (Ok(px), Ok(py)) = (u32::try_from(px), u32::try_from(py))
                    && px < canvas.width()
                    && py < canvas.height()
                {
                    blend(canvas.get_pixel_mut(px, py), color, coverage);
                }
            });
        }
    }

    pub fn wrap_lines(&self, text: &str, size: f32, max_width: i32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if current.is_empty() || self.ink_box(&candidate, size).width <= max_width {
                current = candidate;
            } else {
                lines.push(std::mem::replace(&mut current, word.to_owned()));
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        lines
    }
}

fn blend(pixel: &mut Rgba<u8>, color: [u8; 3], coverage: f32) {
    let alpha = coverage.clamp(0.0, 1.0);
    for (channel, target) in pixel.0.iter_mut().take(3).zip(color) {
        *channel = (f32::from(*channel) * (1.0 - alpha) + f32::from(target) * alpha).round() as u8;
    }
    pixel[3] = pixel[3].max((alpha * 255.0).round() as u8);
}
