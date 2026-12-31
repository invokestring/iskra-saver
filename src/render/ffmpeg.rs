use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::Semaphore;

const BINARY_NAME: &str = if cfg!(windows) {
    "ffmpeg.exe"
} else {
    "ffmpeg"
};
const MAX_CONCURRENT_JOBS: usize = 2;
const JOB_TIMEOUT: Duration = Duration::from_secs(75);
const SLOT_WAIT: Duration = Duration::from_secs(20);
pub(super) const ENCODER_THREADS: &str = "2";
const STDERR_TAIL_CHARS: usize = 500;

pub struct Ffmpeg {
    binary: Option<PathBuf>,
    slots: Semaphore,
}

impl Ffmpeg {
    pub fn locate(tools_dir: &Path) -> Self {
        let bundled = tools_dir.join("ffmpeg").join(BINARY_NAME);
        let binary = if bundled.is_file() {
            Some(bundled)
        } else {
            search_path()
        };
        Self {
            binary,
            slots: Semaphore::new(MAX_CONCURRENT_JOBS),
        }
    }

    pub fn is_available(&self) -> bool {
        self.binary.is_some()
    }

    pub async fn run(&self, arguments: &[String], work_dir: &Path) -> bool {
        let Some(binary) = &self.binary else {
            return false;
        };
        let Ok(Ok(_slot)) = tokio::time::timeout(SLOT_WAIT, self.slots.acquire()).await else {
            tracing::debug!("ffmpeg is saturated, skipping banner render");
            return false;
        };
        let child = Command::new(binary)
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-threads",
                ENCODER_THREADS,
            ])
            .args([
                "-filter_threads",
                ENCODER_THREADS,
                "-filter_complex_threads",
                ENCODER_THREADS,
                "-y",
            ])
            .args(local_inputs_only(arguments))
            .current_dir(work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let child = match child {
            Ok(child) => child,
            Err(error) => {
                tracing::warn!("ffmpeg could not be started: {error}");
                return false;
            }
        };
        match tokio::time::timeout(JOB_TIMEOUT, child.wait_with_output()).await {
            Err(_) => {
                tracing::warn!("ffmpeg exceeded {}s and was killed", JOB_TIMEOUT.as_secs());
                false
            }
            Ok(Err(error)) => {
                tracing::warn!("ffmpeg could not be awaited: {error}");
                false
            }
            Ok(Ok(output)) if output.status.success() => true,
            Ok(Ok(output)) => {
                tracing::warn!(
                    "ffmpeg failed with {}: {}",
                    output.status,
                    stderr_tail(&output.stderr)
                );
                false
            }
        }
    }
}

fn search_path() -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|directory| directory.join(BINARY_NAME))
        .find(|candidate| candidate.is_file())
}

fn local_inputs_only(arguments: &[String]) -> Vec<String> {
    let mut restricted = Vec::with_capacity(arguments.len() + 4);
    for argument in arguments {
        if argument == "-i" {
            restricted.extend(["-protocol_whitelist".to_owned(), "file".to_owned()]);
        }
        restricted.push(argument.clone());
    }
    restricted
}

fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let trimmed = text.trim();
    let skip = trimmed.chars().count().saturating_sub(STDERR_TAIL_CHARS);
    trimmed.chars().skip(skip).collect()
}
