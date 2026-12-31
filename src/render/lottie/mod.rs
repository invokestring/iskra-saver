mod document;
mod native;

use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use image::RgbaImage;

pub use document::LottieRejected;

static NEXT_CLIP_ID: AtomicU64 = AtomicU64::new(1);

pub struct LottieClip {
    pub frame_rate: f64,
    pub frame_count: usize,
    document: CString,
    cache_key: CString,
    idle: Mutex<Vec<native::Animation>>,
}

impl LottieClip {
    pub fn load(compressed: &[u8]) -> Result<Self, LottieRejected> {
        let document = document::read(compressed)?;
        let text = CString::new(document.text)
            .map_err(|_| LottieRejected("document contains NUL".to_owned()))?;
        let id = NEXT_CLIP_ID.fetch_add(1, Ordering::Relaxed);
        let clip = Self {
            frame_rate: document.frame_rate,
            frame_count: document.frame_count,
            document: text,
            cache_key: CString::new(id.to_string()).expect("numeric clip id"),
            idle: Mutex::default(),
        };
        let probe = clip.borrow()?;
        clip.give_back(probe);
        Ok(clip)
    }

    pub fn render(&self, frame: usize, size: u32) -> Result<RgbaImage, LottieRejected> {
        let mut animation = self.borrow()?;
        let image = animation.render(self.clamp(frame), size);
        self.give_back(animation);
        Ok(image)
    }

    fn clamp(&self, frame: usize) -> usize {
        frame.min(self.frame_count.saturating_sub(1))
    }

    fn borrow(&self) -> Result<native::Animation, LottieRejected> {
        if let Some(idle) = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop()
        {
            return Ok(idle);
        }
        native::Animation::parse(&self.document, &self.cache_key)
            .ok_or_else(|| LottieRejected("rlottie could not parse the document".to_owned()))
    }

    fn give_back(&self, animation: native::Animation) {
        self.idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(animation);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    const SQUARE: &str = r#"{"v":"5.5.2","fr":30,"ip":0,"op":30,"w":64,"h":64,"layers":[{"ty":4,"ind":1,"ip":0,"op":30,"st":0,"ks":{"o":{"a":0,"k":100},"r":{"a":0,"k":0},"p":{"a":0,"k":[32,32]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]}},"shapes":[{"ty":"rc","p":{"a":0,"k":[0,0]},"s":{"a":0,"k":[40,40]},"r":{"a":0,"k":0}},{"ty":"fl","c":{"a":0,"k":[1,0,0,1]},"o":{"a":0,"k":100}}]}]}"#;

    fn square(color: &str) -> LottieClip {
        let json = SQUARE.replace("[1,0,0,1]", color);
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(json.as_bytes()).expect("in-memory write");
        LottieClip::load(&encoder.finish().expect("in-memory gzip")).expect("valid clip")
    }

    #[test]
    fn separate_clips_keep_their_own_colors() {
        let red = square("[1,0,0,1]");
        let green = square("[0,1,0,1]");
        for (clip, expected) in [
            (&red, [255, 0, 0, 255]),
            (&green, [0, 255, 0, 255]),
            (&red, [255, 0, 0, 255]),
        ] {
            let frame = clip.render(0, 64).expect("rendered frame");
            assert_eq!(frame.get_pixel(32, 32).0, expected);
            assert_eq!(frame.get_pixel(1, 1)[3], 0);
        }
    }
}
