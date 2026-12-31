use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use super::codec;
use super::lottie::LottieClip;
use super::round_half_up;
use crate::error::{Error, Result};

pub const FRAME_PATTERN: &str = "f%04d.png";

pub struct FramePlan {
    pub max_seconds: f64,
    pub fps: u32,
    pub max_frames: usize,
}

pub fn plan(frame_count: usize, frame_rate: f64, limits: &FramePlan) -> (Vec<usize>, f64) {
    let span = (frame_count as f64).min(limits.max_seconds * frame_rate);
    let seconds = (span / frame_rate).min(limits.max_seconds);
    let count = (round_half_up(seconds * f64::from(limits.fps)) as usize)
        .min(limits.max_frames)
        .min(span.ceil() as usize);
    if count <= 1 {
        return (vec![0], f64::from(limits.fps));
    }
    let frames = (0..count)
        .map(|slot| (slot as f64 * span / count as f64).floor() as usize)
        .collect();
    (frames, count as f64 / seconds)
}

fn frame_file(directory: &Path, slot: usize) -> PathBuf {
    directory.join(format!("f{slot:04}.png"))
}

fn draw_frame(clip: &LottieClip, frame: usize, size: u32, target: &Path) -> Result<()> {
    let image = clip
        .render(frame, size)
        .map_err(|error| Error::invalid(error.to_string()))?;
    std::fs::write(target, codec::encode_png_fast(&image)?)?;
    Ok(())
}

pub struct FrameJob<'a> {
    pub clip: &'a LottieClip,
    pub frames: &'a [usize],
    pub directory: &'a Path,
    pub size: u32,
    pub deadline: Instant,
    pub workers: usize,
}

pub fn draw(job: &FrameJob<'_>) -> usize {
    let drawn: Vec<AtomicBool> = job.frames.iter().map(|_| AtomicBool::new(false)).collect();
    let next = AtomicUsize::new(0);
    let broken = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..job.workers.max(1) {
            scope.spawn(|| {
                while !broken.load(Ordering::Relaxed) {
                    let slot = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&frame) = job.frames.get(slot) else {
                        break;
                    };
                    if Instant::now() > job.deadline {
                        broken.store(true, Ordering::Relaxed);
                        break;
                    }
                    match draw_frame(job.clip, frame, job.size, &frame_file(job.directory, slot)) {
                        Ok(()) => drawn[slot].store(true, Ordering::Relaxed),
                        Err(error) => {
                            tracing::warn!("Frame {slot} could not be drawn: {error}");
                            broken.store(true, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    let written = drawn
        .iter()
        .take_while(|flag| flag.load(Ordering::Relaxed))
        .count();
    if written < job.frames.len() {
        tracing::warn!(
            "Animated sticker stopped after {written} of {} frames",
            job.frames.len()
        );
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: FramePlan = FramePlan {
        max_seconds: 12.0,
        fps: 60,
        max_frames: 360,
    };

    #[test]
    fn renders_each_source_frame_once_and_keeps_duration() {
        let (frames, fps) = plan(90, 30.0, &LIMITS);
        assert!(frames.into_iter().eq(0..90));
        assert_eq!(fps, 30.0);
        let (frames, fps) = plan(600, 60.0, &LIMITS);
        assert_eq!(frames.len(), 360);
        assert_eq!(frames.len() as f64 / fps, 10.0);
    }

    #[test]
    fn clips_instead_of_speeding_up_a_long_animation() {
        let (frames, fps) = plan(1_200, 60.0, &LIMITS);
        assert_eq!(frames.len() as f64 / fps, 12.0);
        assert!(frames.into_iter().eq((0..720).step_by(2)));
    }
}
