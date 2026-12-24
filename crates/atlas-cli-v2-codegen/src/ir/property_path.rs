use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use nutype::nutype;

/// Where a property sits in a request body: `person`, then `firstName`.
#[nutype(
    validate(predicate = |names| !names.is_empty()),
    derive(Debug, Clone, PartialEq, Eq, AsRef)
)]
pub struct PropertyPath(Vec<NonEmptyString>);

impl PropertyPath {
    /// The path of the property `name` of the object at `parent`.
    #[expect(clippy::expect_used, reason = "the path ends with `name`")]
    pub(super) fn child(parent: &[NonEmptyString], name: NonEmptyString) -> Self {
        let mut names = parent.to_vec();
        names.push(name);
        Self::try_new(names).expect("a path with a name is not empty")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_empty_path() {
        assert!(PropertyPath::try_new(Vec::new()).is_err());
    }
}
