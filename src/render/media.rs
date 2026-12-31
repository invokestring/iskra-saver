use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbaImage;

use super::banner::{self, BannerRenderer};
use super::codec;
use super::ffmpeg::{ENCODER_THREADS, Ffmpeg};
use super::frames::{self, FRAME_PATTERN, FrameJob, FramePlan};
use super::lottie::LottieClip;
use super::pool::RenderPool;
use crate::error::Result;
use crate::models::media::MediaBanner;

const MAX_SECONDS: u32 = 12;
const OUTPUT_FPS: u32 = 60;
const MAX_OUTPUT_BYTES: u64 = 20 * 1024 * 1024;
const MAX_LOTTIE_FRAMES: usize = 360;
const LOTTIE_DEADLINE: Duration = Duration::from_secs(30);
const BACKGROUND_PLATE: &str = "media-background.png";
const COVER_PLATE: &str = "media-cover.png";
const FIRST_FRAME: &str = "frame.png";
const FRAMES_DIRECTORY: &str = "frames";
const STILL_FILE_NAME: &str = "banner.jpg";
const ANIMATED_FILE_NAME: &str = "banner.mp4";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Still,
    Lottie,
    Video(&'static str),
    Unsupported,
}

impl SourceKind {
    pub fn of(extension: &str) -> Self {
        match extension {
            "jpg" | "jpeg" | "png" | "bmp" | "webp" => Self::Still,
            "tgs" => Self::Lottie,
            "mp4" | "m4v" | "mov" => Self::Video("mov"),
            "gif" => Self::Video("gif"),
            "webm" => Self::Video("matroska"),
            _ => Self::Unsupported,
        }
    }
}

pub fn normalize_extension(value: &str) -> String {
    let lowered = value.trim().to_lowercase();
    let file_name = lowered.rsplit(['/', '\\']).next().unwrap_or_default();
    match file_name.rsplit_once('.') {
        Some((_, suffix)) => suffix.to_owned(),
        None if file_name == lowered => lowered.clone(),
        None => String::new(),
    }
}

#[derive(Clone, Copy)]
enum Plate {
    Background,
    Cover,
}

impl Plate {
    fn file_name(self) -> &'static str {
        match self {
            Self::Background => BACKGROUND_PLATE,
            Self::Cover => COVER_PLATE,
        }
    }

    fn render(self, renderer: &BannerRenderer) -> Result<Vec<u8>> {
        match self {
            Self::Background => renderer.media_background_png(),
            Self::Cover => renderer.media_cover_png(),
        }
    }
}

struct Slot {
    base: PathBuf,
    cover: Option<PathBuf>,
    size: u32,
    left: u32,
    top: u32,
    crop: bool,
}

#[derive(Clone, Copy)]
enum AnimationInput<'a> {
    Video(&'a Path, &'static str),
    Frames(&'a Path, f64),
}

impl Slot {
    fn filter_graph(&self, input: AnimationInput<'_>) -> String {
        let crop = if self.crop {
            "crop='min(iw,ih)':'min(iw,ih)',"
        } else {
            ""
        };
        let scale = format!("scale={0}:{0}:flags=lanczos", self.size);
        let prepare = match input {
            AnimationInput::Frames(..) => format!("format=rgba,fps={OUTPUT_FPS}"),
            AnimationInput::Video(_, "gif") => format!(
                "{crop}format=gbrap,premultiply=inplace=1,{scale},format=gbrap,unpremultiply=inplace=1,format=rgba,fps={OUTPUT_FPS}"
            ),
            AnimationInput::Video(..) => format!("fps={OUTPUT_FPS},{crop}{scale},format=rgba"),
        };
        let overlay = format!("overlay={}:{}:format=rgb:shortest=1", self.left, self.top);
        let placed = format!("[1:v]{prepare}[slot];[0:v][slot]{overlay}");
        match self.cover {
            None => format!("{placed},format=yuv420p[banner]"),
            Some(_) => format!("{placed}[filled];[filled][2:v]{overlay},format=yuv420p[banner]"),
        }
    }

    fn encode_arguments(&self, input: AnimationInput<'_>, output: &Path) -> Vec<String> {
        let fps = OUTPUT_FPS.to_string();
        let mut arguments: Vec<String> = ["-loop", "1", "-framerate", &fps, "-i"]
            .map(str::to_owned)
            .into_iter()
            .collect();
        arguments.push(path_text(&self.base));
        arguments.extend(match input {
            AnimationInput::Video(source, demuxer) => clip_input(source, demuxer),
            AnimationInput::Frames(dir, fps) => sequence_input(dir, fps),
        });
        if let Some(cover) = &self.cover {
            arguments.extend(["-loop", "1", "-framerate", &fps, "-i"].map(str::to_owned));
            arguments.push(path_text(cover));
        }
        arguments.extend(["-filter_complex".to_owned(), self.filter_graph(input)]);
        arguments.extend(["-map", "[banner]", "-an", "-frames:v"].map(str::to_owned));
        arguments.push((MAX_SECONDS * OUTPUT_FPS).to_string());
        arguments.extend(
            [
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-threads",
                ENCODER_THREADS,
                "-crf",
                "19",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-fs",
            ]
            .map(str::to_owned),
        );
        arguments.push(MAX_OUTPUT_BYTES.to_string());
        arguments.push(path_text(output));
        arguments
    }
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn still_banner(payload: Vec<u8>) -> MediaBanner {
    MediaBanner {
        payload,
        animated: false,
        file_name: STILL_FILE_NAME.to_owned(),
    }
}

pub struct MediaRenderer {
    banner: Arc<BannerRenderer>,
    ffmpeg: Ffmpeg,
    pool: RenderPool,
    plate_dir: PathBuf,
}

impl MediaRenderer {
    pub fn new(
        banner: Arc<BannerRenderer>,
        ffmpeg: Ffmpeg,
        pool: RenderPool,
        plate_dir: PathBuf,
    ) -> Self {
        Self {
            banner,
            ffmpeg,
            pool,
            plate_dir,
        }
    }

    pub fn supports(&self, extension: &str) -> bool {
        match SourceKind::of(extension) {
            SourceKind::Still | SourceKind::Lottie => true,
            SourceKind::Video(_) => self.ffmpeg.is_available(),
            SourceKind::Unsupported => false,
        }
    }

    pub async fn refresh_plates(&self) -> Result<()> {
        for plate in [Plate::Background, Plate::Cover] {
            self.write_plate(plate).await?;
        }
        Ok(())
    }

    pub async fn render(
        &self,
        source: &Path,
        extension: &str,
        work_dir: &Path,
    ) -> Result<Option<MediaBanner>> {
        match SourceKind::of(extension) {
            SourceKind::Still => self.render_still(source, extension, work_dir).await,
            SourceKind::Lottie => self.render_lottie(source, work_dir).await,
            SourceKind::Video(demuxer) if self.ffmpeg.is_available() => {
                let slot = self.media_slot().await?;
                self.encode(&slot, AnimationInput::Video(source, demuxer), work_dir)
                    .await
            }
            SourceKind::Video(_) | SourceKind::Unsupported => Ok(None),
        }
    }

    async fn render_still(
        &self,
        source: &Path,
        extension: &str,
        work_dir: &Path,
    ) -> Result<Option<MediaBanner>> {
        let Some(image) = self.read_image(source, extension, work_dir).await? else {
            return Ok(None);
        };
        self.media_banner(image).await.map(Some)
    }

    async fn media_banner(&self, image: RgbaImage) -> Result<MediaBanner> {
        let renderer = Arc::clone(&self.banner);
        let payload = self
            .pool
            .run(move || renderer.render_media(&image))
            .await??;
        Ok(still_banner(payload))
    }

    async fn render_lottie(&self, source: &Path, work_dir: &Path) -> Result<Option<MediaBanner>> {
        let Some(clip) = self.load_clip(source).await? else {
            return Ok(None);
        };
        if !self.ffmpeg.is_available() {
            return self.lottie_still(clip).await.map(Some);
        }
        let (written, fps) = self
            .draw_clip(Arc::clone(&clip), banner::MEDIA_SIZE, work_dir)
            .await?;
        match written {
            0 => Ok(None),
            1 => self.lottie_still(clip).await.map(Some),
            _ => {
                let slot = self.media_slot().await?;
                self.encode(&slot, AnimationInput::Frames(work_dir, fps), work_dir)
                    .await
            }
        }
    }

    async fn lottie_still(&self, clip: Arc<LottieClip>) -> Result<MediaBanner> {
        let frame = self
            .pool
            .run(move || clip.render(0, banner::MEDIA_SIZE))
            .await?;
        let frame = frame.map_err(|error| crate::error::Error::invalid(error.to_string()))?;
        self.media_banner(frame).await
    }

    async fn load_clip(&self, source: &Path) -> Result<Option<Arc<LottieClip>>> {
        let compressed = tokio::fs::read(source).await?;
        let loaded = self.pool.run(move || LottieClip::load(&compressed)).await?;
        Ok(match loaded {
            Ok(clip) => Some(Arc::new(clip)),
            Err(error) => {
                tracing::warn!("Animated sticker rejected: {error}");
                None
            }
        })
    }

    async fn read_image(
        &self,
        source: &Path,
        extension: &str,
        work_dir: &Path,
    ) -> Result<Option<RgbaImage>> {
        let bytes = tokio::fs::read(source).await?;
        if let Some(image) = self.pool.run(move || codec::decode(&bytes)).await? {
            return Ok(Some(image));
        }
        self.decode_first_frame(source, extension, work_dir).await
    }

    async fn decode_first_frame(
        &self,
        source: &Path,
        extension: &str,
        work_dir: &Path,
    ) -> Result<Option<RgbaImage>> {
        let SourceKind::Video(demuxer) = SourceKind::of(extension) else {
            return Ok(None);
        };
        let frame = work_dir.join(FIRST_FRAME);
        let mut arguments: Vec<String> = ["-f", demuxer, "-i"]
            .map(str::to_owned)
            .into_iter()
            .collect();
        arguments.push(path_text(source));
        arguments.extend(["-frames:v", "1", "-f", "image2"].map(str::to_owned));
        arguments.push(path_text(&frame));
        if !self.ffmpeg.run(&arguments, work_dir).await || !frame.is_file() {
            return Ok(None);
        }
        let bytes = tokio::fs::read(&frame).await?;
        self.pool.run(move || codec::decode(&bytes)).await
    }

    async fn draw_clip(
        &self,
        clip: Arc<LottieClip>,
        size: u32,
        work_dir: &Path,
    ) -> Result<(usize, f64)> {
        let directory = work_dir.join(FRAMES_DIRECTORY);
        tokio::fs::create_dir_all(&directory).await?;
        let limits = FramePlan {
            max_seconds: f64::from(MAX_SECONDS),
            fps: OUTPUT_FPS,
            max_frames: MAX_LOTTIE_FRAMES,
        };
        let (planned, fps) = frames::plan(clip.frame_count, clip.frame_rate, &limits);
        let workers = self.pool.threads();
        let deadline = Instant::now() + LOTTIE_DEADLINE;
        let written = self
            .pool
            .run_wide(workers as u32, move || {
                frames::draw(&FrameJob {
                    clip: &clip,
                    frames: &planned,
                    directory: &directory,
                    size,
                    deadline,
                    workers,
                })
            })
            .await?;
        Ok((written, fps))
    }

    async fn media_slot(&self) -> Result<Slot> {
        Ok(Slot {
            base: self.plate(Plate::Background).await?,
            cover: Some(self.plate(Plate::Cover).await?),
            size: banner::MEDIA_SIZE,
            left: banner::MEDIA_LEFT,
            top: banner::MEDIA_TOP,
            crop: true,
        })
    }

    async fn plate(&self, plate: Plate) -> Result<PathBuf> {
        let target = self.plate_dir.join(plate.file_name());
        let filled = tokio::fs::metadata(&target)
            .await
            .is_ok_and(|meta| meta.is_file() && meta.len() > 0);
        if !filled {
            self.write_plate(plate).await?;
        }
        Ok(target)
    }

    async fn write_plate(&self, plate: Plate) -> Result<()> {
        let renderer = Arc::clone(&self.banner);
        let payload = self.pool.run(move || plate.render(&renderer)).await??;
        crate::util::fs::write_atomically(&self.plate_dir.join(plate.file_name()), &payload).await
    }

    async fn encode(
        &self,
        slot: &Slot,
        input: AnimationInput<'_>,
        work_dir: &Path,
    ) -> Result<Option<MediaBanner>> {
        let output = work_dir.join(ANIMATED_FILE_NAME);
        if !self
            .ffmpeg
            .run(&slot.encode_arguments(input, &output), work_dir)
            .await
        {
            return Ok(None);
        }
        let Ok(meta) = tokio::fs::metadata(&output).await else {
            return Ok(None);
        };
        if meta.len() == 0 || meta.len() > MAX_OUTPUT_BYTES {
            tracing::warn!(
                "Animated banner is {} bytes, falling back to plain delivery",
                meta.len()
            );
            return Ok(None);
        }
        let payload = tokio::fs::read(&output).await?;
        Ok(Some(MediaBanner {
            payload,
            animated: true,
            file_name: ANIMATED_FILE_NAME.to_owned(),
        }))
    }
}

fn clip_input(source: &Path, demuxer: &str) -> Vec<String> {
    vec![
        "-f".into(),
        demuxer.into(),
        "-t".into(),
        MAX_SECONDS.to_string(),
        "-i".into(),
        path_text(source),
    ]
}

fn sequence_input(work_dir: &Path, fps: f64) -> Vec<String> {
    let pattern = work_dir.join(FRAMES_DIRECTORY).join(FRAME_PATTERN);
    vec![
        "-framerate".into(),
        fps.to_string(),
        "-i".into(),
        path_text(&pattern),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn transparent_gif_has_no_light_fringe_or_trail() {
        use crate::util::fs::WorkDir;
        use image::codecs::gif::GifEncoder;
        use image::{Delay, Frame, Rgba};

        let ffmpeg = Ffmpeg::locate(Path::new("../tools"));
        if !ffmpeg.is_available() {
            return;
        }
        let work = WorkDir::create(&std::env::temp_dir(), "iskra-gif")
            .await
            .unwrap();
        let dir = work.path();
        let base = dir.join(BACKGROUND_PLATE);
        let source = dir.join("model.gif");
        let output = dir.join(ANIMATED_FILE_NAME);
        let plate = RgbaImage::from_pixel(400, 400, Rgba([0, 0, 0, 255]));
        std::fs::write(&base, codec::encode_png_fast(&plate).unwrap()).unwrap();
        let mut gif = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut gif);
            for center in [16, 48] {
                let pixels = RgbaImage::from_fn(64, 64, |x, y| {
                    if x.abs_diff(center) < 10 && y.abs_diff(32) < 14 {
                        Rgba([255, 0, 0, 255])
                    } else {
                        Rgba([255, 255, 255, 0])
                    }
                });
                encoder
                    .encode_frame(Frame::from_parts(
                        pixels,
                        0,
                        0,
                        Delay::from_numer_denom_ms(250, 1),
                    ))
                    .unwrap();
            }
        }
        std::fs::write(&source, gif).unwrap();
        let slot = Slot {
            base,
            cover: None,
            size: 320,
            left: 40,
            top: 40,
            crop: false,
        };
        let args = slot.encode_arguments(AnimationInput::Video(&source, "gif"), &output);
        assert!(ffmpeg.run(&args, dir).await);
        let decode = [
            "-i",
            ANIMATED_FILE_NAME,
            "-vf",
            "fps=4",
            "-frames:v",
            "2",
            "check%d.png",
        ]
        .map(str::to_owned);
        assert!(ffmpeg.run(&decode, dir).await);
        let first = codec::decode_file(&dir.join("check1.png")).unwrap();
        let last = codec::decode_file(&dir.join("check2.png")).unwrap();
        work.remove().await;
        assert!(first.get_pixel(120, 200)[0] > 220);
        assert!(last.get_pixel(120, 200)[0] < 20);
        assert!(last.get_pixel(280, 200)[0] > 220);
        for x in 68..82 {
            let pixel = first.get_pixel(x, 200);
            assert!(pixel[1] < 32 && pixel[2] < 32, "fringe at {x}: {pixel:?}");
        }
    }

    #[test]
    fn normalizes_paths_and_bare_extensions() {
        assert_eq!(normalize_extension("stickers/file_12.WEBP"), "webp");
        assert_eq!(normalize_extension("tgs"), "tgs");
        assert_eq!(normalize_extension("videos/file"), "");
    }
}
