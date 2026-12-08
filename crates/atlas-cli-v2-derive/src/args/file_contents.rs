use std::{env, fs, path::PathBuf};

use darling::FromMeta;

use crate::{cargo_env::MANIFEST_DIR, error_chain::ResultExt};

/// Contents of a file named in an attribute argument, read while parsing.
///
/// The path is relative to `MANIFEST_DIR`. darling points the error at
/// the string literal.
pub struct FileContents(String);

impl FileContents {
    pub fn contents(&self) -> &str {
        &self.0
    }
}

impl FromMeta for FileContents {
    fn from_string(path: &str) -> darling::Result<Self> {
        let manifest_dir = env::var(MANIFEST_DIR).context(MANIFEST_DIR)?;
        let full = PathBuf::from(manifest_dir).join(path);
        fs::read_to_string(&full).map(Self).map_err(|error| {
            darling::Error::custom(format!(
                "cannot read `{}`: {}",
                full.display(),
                error.kind()
            ))
        })
    }
}
