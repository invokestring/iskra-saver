use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use image::RgbaImage;
use image::imageops::{self, FilterType};

use super::codec;

const INVISIBLE_CODE_POINTS: [u32; 2] = [0xFE0F, 0x200D];

pub fn emoji_file_name(emoji: &str) -> String {
    let code_points: Vec<String> = emoji
        .chars()
        .map(u32::from)
        .filter(|code| !INVISIBLE_CODE_POINTS.contains(code))
        .map(|code| format!("{code:x}"))
        .collect();
    format!("{}.png", code_points.join("-"))
}

pub struct EmojiRasterizer {
    directory: PathBuf,
    cache: Mutex<HashMap<(String, u32), Arc<RgbaImage>>>,
}

impl EmojiRasterizer {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            cache: Mutex::default(),
        }
    }

    pub fn raster(&self, emoji: &str, size: u32) -> Option<Arc<RgbaImage>> {
        if emoji.is_empty() || size == 0 {
            return None;
        }
        let key = (emoji_file_name(emoji), size);
        if let Some(cached) = self
            .cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return Some(Arc::clone(cached));
        }
        let file = self.directory.join(&key.0);
        if !file.is_file() {
            return None;
        }
        let Some(source) = codec::decode_file(&file) else {
            tracing::warn!("Failed to read emoji raster {}", file.display());
            return None;
        };
        let scaled = Arc::new(imageops::resize(
            &source,
            size,
            size,
            FilterType::CatmullRom,
        ));
        self.cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Arc::clone(&scaled));
        Some(scaled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_skips_variation_selectors() {
        assert_eq!(emoji_file_name("⌨️"), "2328.png");
        assert_eq!(emoji_file_name("👋"), "1f44b.png");
    }
}
