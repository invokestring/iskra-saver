pub mod banner;
mod codec;
mod emoji;
mod ffmpeg;
mod frames;
mod lottie;
mod masks;
pub mod media;
pub mod pool;
mod typography;

pub use codec::decode as decode_image;
pub use ffmpeg::Ffmpeg;

fn round_half_up(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}
