use std::{env, fs, path::PathBuf};

use darling::FromMeta;

/// Contents of a file named in an attribute argument, read while parsing.
///
/// The path is relative to `CARGO_MANIFEST_DIR`. darling points the error at
/// the string literal.
pub struct FileContents(String);

impl FileContents {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromMeta for FileContents {
    fn from_string(path: &str) -> darling::Result<Self> {
        let manifest_dir = env::var("CARGO_MANIFEST_DIR")
            .map_err(|error| darling::Error::custom(format!("CARGO_MANIFEST_DIR: {error}")))?;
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
