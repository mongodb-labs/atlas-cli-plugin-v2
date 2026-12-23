use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use nutype::nutype;

/// Where a property sits in a request body: `person`, then `firstName`.
#[nutype(
    validate(predicate = |names| !names.is_empty()),
    derive(Debug, Clone, PartialEq, Eq, AsRef)
)]
pub struct PropertyPath(Vec<NonEmptyString>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_empty_path() {
        assert!(PropertyPath::try_new(Vec::new()).is_err());
    }
}
