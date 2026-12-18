use std::{
    fs,
    path::{Path, PathBuf},
};

use atlas_cli_v2_models::git_sha::GitSha;
use serde_json::Value;

use crate::{
    cleanup,
    downloader::{DownloadError, Downloader},
};

pub struct Cache {
    downloader: Box<dyn Downloader>,
}

impl Cache {
    pub fn new(downloader: Box<dyn Downloader>) -> Self {
        Self { downloader }
    }

    /// Returns the path of the cached spec, downloading it first when missing.
    ///
    /// The cached file is the downloaded spec after [`cleanup::apply_all`].
    pub fn ensure_cached(&self, directory: PathBuf, sha: GitSha) -> Result<PathBuf, CacheError> {
        let cached_spec_path = cached_spec_path(&directory, &sha);

        // If the cached spec exists, exit, nothing to do
        if cached_spec_path.exists() {
            return Ok(cached_spec_path);
        }

        let mut spec: Value = serde_saphyr::from_str(&self.downloader.download(&sha)?)?;
        cleanup::apply_all(&mut spec);
        fs::write(&cached_spec_path, serde_saphyr::to_string(&spec)?)?;

        Ok(cached_spec_path)
    }
}

fn cached_spec_path(directory: &Path, sha: &GitSha) -> PathBuf {
    let mut path = directory.to_path_buf();
    path.push(sha.as_ref());
    path.add_extension("yaml");

    path
}

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("failed to download spec to cache")]
    DownloadFailed(#[from] DownloadError),
    #[error("failed to parse the downloaded spec")]
    ParseFailed(#[from] serde_saphyr::Error),
    #[error("failed to serialize the cleaned spec")]
    SerializeFailed(#[from] serde_saphyr::ser::Error),
    #[error("failed to write the spec")]
    WriteError(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use crate::downloader::MockDownloader;

    use super::*;

    const SHA: &str = "d702ab1a2b3c4d5e6f708192a3b4c5d6e7f80912";

    fn sha() -> GitSha {
        SHA.parse().unwrap()
    }

    fn download_error() -> DownloadError {
        DownloadError::from(ureq::Error::ConnectionFailed)
    }

    #[test]
    fn ensure_cached_downloads_and_writes_spec_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let mut downloader = MockDownloader::new();
        downloader
            .expect_download()
            .with(eq(sha()))
            .times(1)
            .returning(|_| Ok("openapi: 3.0.1".to_owned()));

        Cache::new(Box::new(downloader))
            .ensure_cached(dir.path().to_path_buf(), sha())
            .unwrap();

        let written = fs::read_to_string(dir.path().join(format!("{SHA}.yaml"))).unwrap();
        assert_eq!(written, "openapi: \"3.0.1\"\n");
    }

    #[test]
    fn ensure_cached_writes_the_cleaned_spec() {
        let dir = tempfile::tempdir().unwrap();
        let mut downloader = MockDownloader::new();
        downloader.expect_download().returning(|_| {
            Ok("components:\n  schemas:\n    Unused:\n      type: string\n".to_owned())
        });

        let path = Cache::new(Box::new(downloader))
            .ensure_cached(dir.path().to_path_buf(), sha())
            .unwrap();

        let written: Value = serde_saphyr::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let mut expected = written.clone();
        cleanup::apply_all(&mut expected);
        assert_eq!(written, expected);
    }

    #[test]
    fn ensure_cached_returns_parse_error_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut downloader = MockDownloader::new();
        downloader
            .expect_download()
            .returning(|_| Ok("a: [".to_owned()));

        let result =
            Cache::new(Box::new(downloader)).ensure_cached(dir.path().to_path_buf(), sha());

        assert!(matches!(result, Err(CacheError::ParseFailed(_))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn ensure_cached_skips_download_when_spec_is_cached() {
        let dir = tempfile::tempdir().unwrap();
        let cached = dir.path().join(format!("{SHA}.yaml"));
        fs::write(&cached, "cached").unwrap();
        let mut downloader = MockDownloader::new();
        downloader.expect_download().never();

        Cache::new(Box::new(downloader))
            .ensure_cached(dir.path().to_path_buf(), sha())
            .unwrap();

        assert_eq!(fs::read_to_string(cached).unwrap(), "cached");
    }

    #[test]
    fn ensure_cached_returns_download_error_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut downloader = MockDownloader::new();
        downloader
            .expect_download()
            .returning(|_| Err(download_error()));

        let result =
            Cache::new(Box::new(downloader)).ensure_cached(dir.path().to_path_buf(), sha());

        assert!(matches!(result, Err(CacheError::DownloadFailed(_))));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn ensure_cached_returns_write_error_when_directory_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("does-not-exist");
        let mut downloader = MockDownloader::new();
        downloader
            .expect_download()
            .returning(|_| Ok(String::new()));

        let result = Cache::new(Box::new(downloader)).ensure_cached(missing, sha());

        assert!(matches!(result, Err(CacheError::WriteError(_))));
    }

    #[test]
    fn cached_spec_path_is_directory_joined_with_sha_and_yaml_extension() {
        let path = cached_spec_path(&PathBuf::from("/cache"), &sha());

        assert_eq!(path, PathBuf::from(format!("/cache/{SHA}.yaml")));
    }
}
