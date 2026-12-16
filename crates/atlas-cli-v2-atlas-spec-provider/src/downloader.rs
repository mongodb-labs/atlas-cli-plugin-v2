use std::time::Duration;

pub use atlas_cli_v2_models::git_sha::GitSha;

#[cfg_attr(any(test, feature = "mock"), mockall::automock)]
pub trait Downloader {
    fn download(&self, sha: &GitSha) -> Result<String, DownloadError>;
}

const SPEC_URL_PREFIX: &str = "https://raw.githubusercontent.com/mongodb/openapi";
const SPEC_PATH: &str = "openapi/.raw/v2.yaml";
const TIMEOUT: Duration = Duration::from_secs(60);
const MAX_SPEC_BYTES: u64 = 64 * 1024 * 1024;

/// fea5bae9287abfab81569f0cbfc0d63e125ce8e1
pub struct UreqDownloader;

impl Downloader for UreqDownloader {
    /// Downloads `openapi/.raw/v2.yaml` from the `mongodb/openapi` repository at `sha`.
    fn download(&self, sha: &GitSha) -> Result<String, DownloadError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        let spec = agent
            .get(spec_url(sha))
            .call()?
            .body_mut()
            .with_config()
            .limit(MAX_SPEC_BYTES)
            .read_to_string()?;
        Ok(spec)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("failed to download the atlas openapi spec")]
pub struct DownloadError(#[from] ureq::Error);

fn spec_url(sha: &GitSha) -> String {
    format!("{SPEC_URL_PREFIX}/{sha}/{SPEC_PATH}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_url_points_at_raw_v2_yaml_for_sha() {
        let sha: GitSha = "fea5bae9287abfab81569f0cbfc0d63e125ce8e1".parse().unwrap();
        assert_eq!(
            spec_url(&sha),
            "https://raw.githubusercontent.com/mongodb/openapi/fea5bae9287abfab81569f0cbfc0d63e125ce8e1/openapi/.raw/v2.yaml"
        );
    }
}
