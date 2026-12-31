use paperplane::Bot;

use crate::error::Error;

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("file exceeds {limit} bytes")]
    TooLarge { limit: u64 },
    #[error(transparent)]
    Failed(#[from] Error),
}

impl From<paperplane::Error> for DownloadError {
    fn from(error: paperplane::Error) -> Self {
        Self::Failed(error.into())
    }
}

fn ensure_within(size: Option<u64>, limit: u64) -> Result<(), DownloadError> {
    match size {
        Some(size) if size > limit => Err(DownloadError::TooLarge { limit }),
        _ => Ok(()),
    }
}

pub struct Downloaded {
    pub remote_path: String,
    pub payload: Vec<u8>,
}

pub async fn download(
    bot: &Bot,
    file_id: &str,
    size_hint: Option<i64>,
    limit: u64,
) -> Result<Downloaded, DownloadError> {
    ensure_within(size_hint.and_then(|size| u64::try_from(size).ok()), limit)?;
    let file = bot.get_file(file_id).await?;
    ensure_within(
        file.file_size.and_then(|size| u64::try_from(size).ok()),
        limit,
    )?;
    let mut payload = Vec::new();
    bot.download(&file, &mut payload).await?;
    ensure_within(u64::try_from(payload.len()).ok(), limit)?;
    Ok(Downloaded {
        remote_path: file.file_path.unwrap_or_default(),
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_oversized_hints() {
        assert!(matches!(
            ensure_within(Some(11), 10),
            Err(DownloadError::TooLarge { limit: 10 })
        ));
        assert!(ensure_within(Some(10), 10).is_ok());
        assert!(ensure_within(None, 10).is_ok());
    }
}
