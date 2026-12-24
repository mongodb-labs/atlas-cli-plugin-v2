use nutype::nutype;

/// The name of a header in lowercase: HTTP header names are case-insensitive,
/// so `X-Request-Id` and `x-request-id` are the same header.
#[nutype(
    sanitize(with = |name| name.to_ascii_lowercase()),
    validate(not_empty),
    derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, AsRef, Serialize, Deserialize)
)]
pub struct HeaderName(String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercases_the_name() {
        let name = HeaderName::try_new("X-Request-Id").unwrap();

        assert_eq!(name.as_ref(), "x-request-id");
    }

    #[test]
    fn rejects_an_empty_name() {
        assert!(HeaderName::try_new("").is_err());
    }
}
