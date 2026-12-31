use std::path::{Path, PathBuf};

use crate::error::Result;

fn temporary_sibling(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!("{name}-{:016x}.tmp", rand::random::<u64>()))
}

pub async fn write_atomically(target: &Path, payload: &[u8]) -> Result<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temporary = temporary_sibling(target);
    let written = async {
        tokio::fs::write(&temporary, payload).await?;
        tokio::fs::rename(&temporary, target).await
    }
    .await;
    if written.is_err()
        && let Err(error) = tokio::fs::remove_file(&temporary).await
    {
        tracing::debug!(
            "Temporary file {} was not removed: {error}",
            temporary.display()
        );
    }
    Ok(written?)
}

pub struct WorkDir {
    path: PathBuf,
}

impl WorkDir {
    pub async fn create(root: &Path, prefix: &str) -> Result<Self> {
        tokio::fs::create_dir_all(root).await?;
        let path = root.join(format!("{prefix}-{:016x}", rand::random::<u64>()));
        let mut builder = tokio::fs::DirBuilder::new();
        #[cfg(unix)]
        builder.mode(0o700);
        builder.create(&path).await?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn remove(mut self) {
        if tokio::fs::remove_dir_all(&self.path).await.is_ok() {
            self.path.clear();
        }
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty()
            && let Err(error) = std::fs::remove_dir_all(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("Temporary media cleanup failed: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn private_media_is_removed_if_rendering_is_cancelled() {
        let work = WorkDir::create(&std::env::temp_dir(), "iskra-test")
            .await
            .unwrap();
        let path = work.path().to_owned();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
        tokio::fs::write(path.join("source"), b"transient media")
            .await
            .unwrap();
        drop(work);
        assert!(!path.exists());
    }
}
