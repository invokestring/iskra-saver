use std::ffi::{CStr, c_char};
use std::ptr::NonNull;
use std::sync::Mutex;

use image::RgbaImage;
#[repr(C)]
struct LottieAnimation {
    _opaque: [u8; 0],
}

unsafe extern "C" {
    fn lottie_animation_from_data(
        data: *const c_char,
        key: *const c_char,
        resource_path: *const c_char,
    ) -> *mut LottieAnimation;
    fn lottie_animation_destroy(animation: *mut LottieAnimation);
    fn lottie_animation_render(
        animation: *mut LottieAnimation,
        frame_num: usize,
        buffer: *mut u32,
        width: usize,
        height: usize,
        bytes_per_line: usize,
    );
}

static PARSE_LOCK: Mutex<()> = Mutex::new(());

pub struct Animation(NonNull<LottieAnimation>);

unsafe impl Send for Animation {}

impl Animation {
    pub fn parse(document: &CStr, cache_key: &CStr) -> Option<Self> {
        let _guard = PARSE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pointer = unsafe {
            lottie_animation_from_data(document.as_ptr(), cache_key.as_ptr(), c"".as_ptr())
        };
        NonNull::new(pointer).map(Self)
    }

    pub fn render(&mut self, frame: usize, size: u32) -> RgbaImage {
        let side = size as usize;
        let mut buffer = vec![0_u32; side * side];
        unsafe {
            lottie_animation_render(
                self.0.as_ptr(),
                frame,
                buffer.as_mut_ptr(),
                side,
                side,
                side * 4,
            );
        }
        let pixels = buffer
            .into_iter()
            .flat_map(|pixel| unpremultiply(pixel.to_le_bytes()))
            .collect();
        RgbaImage::from_raw(size, size, pixels).unwrap_or_else(|| RgbaImage::new(size, size))
    }
}

impl Drop for Animation {
    fn drop(&mut self) {
        unsafe { lottie_animation_destroy(self.0.as_ptr()) };
    }
}

fn unpremultiply([blue, green, red, alpha]: [u8; 4]) -> [u8; 4] {
    match alpha {
        0 => return [0, 0, 0, 0],
        255 => return [red, green, blue, alpha],
        _ => {}
    }
    let restore = |channel: u8| {
        ((u16::from(channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha)).min(255) as u8
    };
    [restore(red), restore(green), restore(blue), alpha]
}
