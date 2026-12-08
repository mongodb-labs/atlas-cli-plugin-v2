use crate::cargo_env::{MANIFEST_DIR, TARGET_DIR};

use std::path::PathBuf;

/// The cargo target directory: `TARGET_DIR`, else the nearest `target`
/// directory above `MANIFEST_DIR`.
///
/// Takes the environment as an iterator, so tests can pass their own.
pub fn target_dir(
    vars: impl IntoIterator<Item = (String, String)>,
) -> Result<PathBuf, TargetDirError> {
    let mut target = None;
    let mut manifest = None;
    for (key, value) in vars {
        match key.as_str() {
            TARGET_DIR => target = Some(value),
            MANIFEST_DIR => manifest = Some(value),
            _ => {}
        }
    }
    if let Some(target) = target {
        return Ok(PathBuf::from(target));
    }
    let manifest = PathBuf::from(manifest.ok_or(TargetDirError::MissingManifestDir)?);
    manifest
        .ancestors()
        .map(|dir| dir.join("target"))
        .find(|target| target.is_dir())
        .ok_or(TargetDirError::NotFound { manifest })
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TargetDirError {
    #[error("{MANIFEST_DIR} is not set", MANIFEST_DIR = MANIFEST_DIR)]
    MissingManifestDir,
    #[error("no `target` directory above `{}`, set {}", manifest.display(), TARGET_DIR)]
    NotFound { manifest: PathBuf },
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Iterator<Item = (String, String)> + 'a {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
    }

    #[test]
    fn configured_target_dir_wins() {
        let result = target_dir(vars(&[
            (MANIFEST_DIR, "/anywhere"),
            (TARGET_DIR, "/custom"),
        ]));

        assert_eq!(result, Ok(PathBuf::from("/custom")));
    }

    #[test]
    fn configured_target_dir_needs_no_manifest_dir() {
        let result = target_dir(vars(&[(TARGET_DIR, "/custom")]));

        assert_eq!(result, Ok(PathBuf::from("/custom")));
    }

    #[test]
    fn nearest_target_above_the_manifest_dir_is_used() {
        let root = tempfile::tempdir().unwrap();
        let member = root.path().join("crates/member");
        fs::create_dir_all(&member).unwrap();
        fs::create_dir(root.path().join("target")).unwrap();
        fs::create_dir_all(root.path().join("crates/target")).unwrap();

        let result = target_dir(vars(&[(MANIFEST_DIR, member.to_str().unwrap())]));

        assert_eq!(result, Ok(root.path().join("crates/target")));
    }

    #[test]
    fn missing_manifest_dir_is_an_error() {
        assert_eq!(
            target_dir(vars(&[])),
            Err(TargetDirError::MissingManifestDir)
        );
    }

    #[test]
    fn no_target_directory_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let manifest = root.path().to_path_buf();

        let result = target_dir(vars(&[(MANIFEST_DIR, manifest.to_str().unwrap())]));

        assert_eq!(result, Err(TargetDirError::NotFound { manifest }));
    }
}
