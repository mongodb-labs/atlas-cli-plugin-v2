use std::{error::Error, fmt::Display};

/// Adds context to the error of a `Result`, as a darling error.
pub trait ResultExt<T, E> {
    /// Turns the error into a darling error that reads
    /// `context: error: cause: ...`, so the sources of the error are not lost.
    fn context(self, context: impl Display) -> darling::Result<T>;

    /// Turns the error into a darling error with the message that `message`
    /// builds from the error.
    fn with_context<D: Display>(self, message: impl FnOnce(E) -> D) -> darling::Result<T>;
}

impl<T, E: Error> ResultExt<T, E> for Result<T, E> {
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

    fn with_context<D: Display>(self, message: impl FnOnce(E) -> D) -> darling::Result<T> {
        self.map_err(|error| darling::Error::custom(message(error)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_context_builds_the_message_from_the_error() {
        let result: Result<(), std::io::Error> =
            Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        let error = result
            .with_context(|error| format!("cannot read: {}", error.kind()))
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "cannot read: entity not found");
    }

    #[test]
    fn with_context_keeps_ok() {
        let result: Result<u8, std::io::Error> = Ok(1);
        assert_eq!(result.with_context(|error| error.to_string()).ok(), Some(1));
    }
}
