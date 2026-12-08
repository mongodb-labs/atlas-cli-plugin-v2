use std::{error::Error, fmt::Display};

/// Adds context to the error of a `Result`, as a darling error.
pub trait ResultExt<T> {
    /// Turns the error into a darling error that reads
    /// `context: error: cause: ...`, so the sources of the error are not lost.
    fn context(self, context: impl Display) -> darling::Result<T>;
}

impl<T, E: Error> ResultExt<T> for Result<T, E> {
    fn context(self, context: impl Display) -> darling::Result<T> {
        self.map_err(|error| {
            let mut message = format!("{context}: {error}");
            let mut source = error.source();
            while let Some(cause) = source {
                message.push_str(&format!(": {cause}"));
                source = cause.source();
            }
            darling::Error::custom(message)
        })
    }
}
