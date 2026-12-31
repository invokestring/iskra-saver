use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use image::imageops::{self, FilterType};
use image::{GrayImage, RgbaImage};

use super::codec;
use super::emoji::EmojiRasterizer;
use super::masks;
use super::round_half_up;
use super::typography::{InkBox, Typeface};
use crate::error::Result;

const TITLE_COLOR: [u8; 3] = [0xF2, 0xF3, 0xF5];
const SUBTITLE_COLOR: [u8; 3] = [0x8A, 0x8F, 0x99];
const NAME_COLOR: [u8; 3] = [0xCE, 0xD4, 0xDD];
const TITLE_SIZE: f32 = 96.0;
const SUBTITLE_SIZE: f32 = 34.0;
const NAME_SIZE: f32 = 34.0;
const TITLE_CENTER_Y: i32 = 450;
const TITLE_TO_SUBTITLE: i32 = 42;
const SUBTITLE_LINE_STEP: i32 = 46;
const SUBTITLE_TO_IDENTITY: i32 = 62;
const TITLE_EMOJI_GAP: i32 = 32;
const SUBTITLE_MAX_WIDTH: i32 = 1180;
const AVATAR_SIZE: u32 = 84;
pub const AVATAR_SOURCE_PIXELS: u32 = 2 * AVATAR_SIZE;
const AVATAR_NAME_GAP: i32 = 26;
const BACKGROUND_FILE: &str = "background.png";
const FONT_FILE: &str = "Onest-Medium.ttf";
const EMOJI_DIRECTORY: &str = "emoji";

pub const WIDE_WIDTH: u32 = 2000;
pub const WIDE_HEIGHT: u32 = 1000;
pub const MEDIA_WIDTH: u32 = 1440;
pub const MEDIA_HEIGHT: u32 = 1080;
pub const MEDIA_SIZE: u32 = 760;
pub const MEDIA_CORNER: u32 = 104;
pub const MEDIA_QUALITY: u8 = 92;
pub const MEDIA_LEFT: u32 = (MEDIA_WIDTH - MEDIA_SIZE) / 2;
pub const MEDIA_TOP: u32 = (MEDIA_HEIGHT - MEDIA_SIZE) / 2;

#[derive(Debug, Clone, Copy)]
pub struct ScreenText<'a> {
    pub title: &'a str,
    pub emoji: &'a str,
    pub subtitle: &'a str,
}

pub struct Identity<'a> {
    pub avatar: Option<&'a RgbaImage>,
    pub name: Option<&'a str>,
}

pub struct BannerRenderer {
    background: RgbaImage,
    typeface: Typeface,
    emoji: EmojiRasterizer,
    slot_mask: GrayImage,
    canvases: Mutex<HashMap<(u32, u32), Arc<RgbaImage>>>,
}

impl BannerRenderer {
    pub fn load(assets: &Path) -> Option<Self> {
        let Some(background) = codec::decode_file(&assets.join(BACKGROUND_FILE)) else {
            tracing::info!("Banner background is missing, banners are disabled");
            return None;
        };
        let typeface = match Typeface::load(&assets.join(FONT_FILE)) {
            Ok(typeface) => typeface,
            Err(error) => {
                tracing::warn!("Banner font could not be loaded, banners are disabled: {error}");
                return None;
            }
        };
        Some(Self {
            background,
            typeface,
            emoji: EmojiRasterizer::new(assets.join(EMOJI_DIRECTORY)),
            slot_mask: masks::rounded_square(MEDIA_SIZE, MEDIA_CORNER),
            canvases: Mutex::default(),
        })
    }

    pub fn render_screen(&self, text: &ScreenText<'_>, identity: &Identity<'_>) -> Result<Vec<u8>> {
        let mut canvas = self.base_canvas(WIDE_WIDTH, WIDE_HEIGHT);
        let title_bottom = self.draw_title(&mut canvas, text.title, text.emoji);
        let subtitle_bottom =
            self.draw_subtitle(&mut canvas, text.subtitle, title_bottom + TITLE_TO_SUBTITLE);
        if identity.avatar.is_some() || identity.name.is_some_and(has_text) {
            self.draw_identity(
                &mut canvas,
                identity,
                subtitle_bottom + SUBTITLE_TO_IDENTITY,
            );
        }
        codec::encode_png(&canvas)
    }

    pub fn render_media(&self, source: &RgbaImage) -> Result<Vec<u8>> {
        codec::encode_jpeg(&self.media_frame(source), MEDIA_QUALITY)
    }

    fn media_frame(&self, source: &RgbaImage) -> RgbaImage {
        let mut canvas = self.base_canvas(MEDIA_WIDTH, MEDIA_HEIGHT);
        let tile = masks::masked_square(source, MEDIA_SIZE, &self.slot_mask);
        imageops::overlay(
            &mut canvas,
            &tile,
            i64::from(MEDIA_LEFT),
            i64::from(MEDIA_TOP),
        );
        canvas
    }

    pub fn media_background_png(&self) -> Result<Vec<u8>> {
        codec::encode_png(&self.base_canvas(MEDIA_WIDTH, MEDIA_HEIGHT))
    }

    pub fn media_cover_png(&self) -> Result<Vec<u8>> {
        let canvas = self.base_canvas(MEDIA_WIDTH, MEDIA_HEIGHT);
        let mut cover =
            imageops::crop_imm(&canvas, MEDIA_LEFT, MEDIA_TOP, MEDIA_SIZE, MEDIA_SIZE).to_image();
        for (pixel, level) in cover.pixels_mut().zip(self.slot_mask.pixels()) {
            pixel[3] = 255 - level[0];
        }
        codec::encode_png(&cover)
    }

    pub fn circle_crop(source: &RgbaImage, size: u32) -> RgbaImage {
        masks::masked_square(source, size, &masks::circle(size))
    }

    fn base_canvas(&self, width: u32, height: u32) -> RgbaImage {
        let mut canvases = self.canvases.lock().unwrap_or_else(PoisonError::into_inner);
        let canvas = canvases
            .entry((width, height))
            .or_insert_with(|| Arc::new(cover(&self.background, width, height)));
        RgbaImage::clone(canvas)
    }

    fn draw_title(&self, canvas: &mut RgbaImage, title: &str, emoji: &str) -> i32 {
        let ink = self.typeface.ink_box(title, TITLE_SIZE);
        let glyph = u32::try_from(ink.height)
            .ok()
            .and_then(|height| self.emoji.raster(emoji, height));
        let glyph_width = glyph
            .as_ref()
            .map_or(0, |glyph| TITLE_EMOJI_GAP + glyph.width() as i32);
        let block_left = (WIDE_WIDTH as i32 - (ink.width + glyph_width)) / 2;
        let baseline = ink_centered_baseline(ink, TITLE_CENTER_Y);
        self.typeface
            .draw(canvas, title, TITLE_SIZE, TITLE_COLOR, block_left, baseline);
        if let Some(glyph) = glyph {
            let left = block_left + ink.width + TITLE_EMOJI_GAP;
            let top = TITLE_CENTER_Y - glyph.height() as i32 / 2;
            imageops::overlay(canvas, glyph.as_ref(), i64::from(left), i64::from(top));
        }
        baseline + ink.bottom()
    }

    fn draw_subtitle(&self, canvas: &mut RgbaImage, subtitle: &str, top: i32) -> i32 {
        let lines = self
            .typeface
            .wrap_lines(subtitle, SUBTITLE_SIZE, SUBTITLE_MAX_WIDTH);
        let mut bottom = top;
        for (index, line) in (0..).zip(&lines) {
            let ink = self.typeface.ink_box(line, SUBTITLE_SIZE);
            let baseline = top - ink.top + index * SUBTITLE_LINE_STEP;
            let left = round_half_up(f64::from(WIDE_WIDTH as i32 - ink.width) / 2.0) as i32;
            self.typeface
                .draw(canvas, line, SUBTITLE_SIZE, SUBTITLE_COLOR, left, baseline);
            bottom = top + index * SUBTITLE_LINE_STEP + ink.height;
        }
        bottom
    }

    fn draw_identity(&self, canvas: &mut RgbaImage, identity: &Identity<'_>, top: i32) {
        let name = identity
            .name
            .filter(|name| has_text(name))
            .unwrap_or_default();
        let name_ink = self.typeface.ink_box(name, NAME_SIZE);
        let avatar_width = if identity.avatar.is_some() {
            AVATAR_SIZE as i32
        } else {
            0
        };
        let gap = if identity.avatar.is_some() && name_ink.width > 0 {
            AVATAR_NAME_GAP
        } else {
            0
        };
        let left = (WIDE_WIDTH as i32 - (avatar_width + gap + name_ink.width)) / 2;
        if let Some(avatar) = identity.avatar {
            let disc = Self::circle_crop(avatar, AVATAR_SIZE);
            imageops::overlay(canvas, &disc, i64::from(left), i64::from(top));
        }
        if name_ink.width > 0 {
            let baseline = ink_centered_baseline(name_ink, top + AVATAR_SIZE as i32 / 2);
            self.typeface.draw(
                canvas,
                name,
                NAME_SIZE,
                NAME_COLOR,
                left + avatar_width + gap,
                baseline,
            );
        }
    }
}

fn has_text(value: &str) -> bool {
    !value.trim().is_empty()
}

fn ink_centered_baseline(ink: InkBox, center_y: i32) -> i32 {
    round_half_up(f64::from(center_y - ink.top) - f64::from(ink.height) / 2.0) as i32
}

fn cover(source: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let scale = (f64::from(width) / f64::from(source.width()))
        .max(f64::from(height) / f64::from(source.height()));
    let scaled_width = (f64::from(source.width()) * scale).ceil() as u32;
    let scaled_height = (f64::from(source.height()) * scale).ceil() as u32;
    let resized = if (scaled_width, scaled_height) == source.dimensions() {
        source.clone()
    } else {
        imageops::resize(source, scaled_width, scaled_height, FilterType::CatmullRom)
    };
    let mut canvas = RgbaImage::from_pixel(width, height, image::Rgba([0, 0, 0, 255]));
    let left = (i64::from(width) - i64::from(scaled_width)) / 2;
    let top = (i64::from(height) - i64::from(scaled_height)) / 2;
    imageops::replace(&mut canvas, &resized, left, top);
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository_assets() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/banner")
    }

    #[test]
    fn renders_screen_and_media_from_repository_assets() {
        let renderer = BannerRenderer::load(&repository_assets())
            .expect("banner assets are in the repository");
        let text = ScreenText {
            title: "Модули",
            emoji: "🖼",
            subtitle: "Короткий подзаголовок для проверки переноса строк",
        };
        let png = renderer
            .render_screen(
                &text,
                &Identity {
                    avatar: None,
                    name: Some("Тест"),
                },
            )
            .expect("screen");
        let screen = image::load_from_memory(&png).expect("valid png");
        assert_eq!((screen.width(), screen.height()), (WIDE_WIDTH, WIDE_HEIGHT));
        let source = RgbaImage::from_pixel(300, 200, image::Rgba([200, 30, 30, 255]));
        let jpeg = renderer.render_media(&source).expect("media");
        let media = image::load_from_memory(&jpeg).expect("valid jpeg");
        assert_eq!((media.width(), media.height()), (MEDIA_WIDTH, MEDIA_HEIGHT));
    }
}
