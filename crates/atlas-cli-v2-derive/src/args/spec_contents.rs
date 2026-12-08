use std::{env, fs, path::PathBuf};

use atlas_cli_v2_atlas_spec::{cache::Cache, downloader::UreqDownloader, git_sha::GitSha};
use darling::FromMeta;

use crate::{error_chain::ResultExt, target_dir::target_dir};

/// Contents of the Atlas spec at the git sha named in an attribute argument.
///
/// The spec is downloaded into `<target dir>/atlas-spec` when it is not cached
/// there yet.
/// darling points the error at the string literal.
pub struct SpecContents(String);

impl SpecContents {
    pub fn contents(&self) -> &str {
        &self.0
    }
}

impl FromMeta for SpecContents {
    fn from_string(sha: &str) -> darling::Result<Self> {
        let sha: GitSha = sha.parse().context("invalid git sha")?;
        let directory = cache_dir()?;
        load(&Cache::new(Box::new(UreqDownloader)), directory, sha)
    }
}

/// The `atlas-spec` directory inside the target directory.
fn cache_dir() -> darling::Result<PathBuf> {
    let directory = target_dir(env::vars())
        .context("cannot find the target directory")?
        .join("atlas-spec");
    fs::create_dir_all(&directory).map_err(|error| {
        darling::Error::custom(format!(
            "cannot create `{}`: {}",
            directory.display(),
            error.kind()
        ))
    })?;
    Ok(directory)
}

fn load(cache: &Cache, directory: PathBuf, sha: GitSha) -> darling::Result<SpecContents> {
    let path = cache
        .ensure_cached(directory, sha)
        .context("cannot cache the spec")?;
    fs::read_to_string(&path)
        .map(SpecContents)
        .map_err(|error| {
            darling::Error::custom(format!(
                "cannot read `{}`: {}",
                path.display(),
                error.kind()
            ))
        })
}

#[cfg(test)]
mod tests {
    use atlas_cli_v2_atlas_spec::downloader::{DownloadError, Downloader};

    use super::*;

    struct NeverDownloads;

    impl Downloader for NeverDownloads {
        fn download(&self, _sha: &GitSha) -> Result<String, DownloadError> {
            unimplemented!("the spec is cached")
        }
    }

    const SHA: &str = "d702ab1a2b3c4d5e6f708192a3b4c5d6e7f80912";

    #[test]
    fn load_returns_the_cached_spec_without_downloading() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(format!("{SHA}.yaml")), "openapi: 3.0.1").unwrap();

        let spec = load(
            &Cache::new(Box::new(NeverDownloads)),
            dir.path().to_path_buf(),
            SHA.parse().unwrap(),
        )
        .unwrap();

        assert_eq!(spec.contents(), "openapi: 3.0.1");
    }
}
