use crate::non_empty_string::NonEmptyString;
use nutype::nutype;

/// The values a string flag or parameter accepts, in spec order.
#[nutype(
    validate(predicate = |values| !values.is_empty()),
    derive(Debug, Clone, PartialEq, Eq, AsRef, Serialize, Deserialize)
)]
pub struct EnumValues(Vec<NonEmptyString>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_empty_list() {
        assert!(EnumValues::try_new(Vec::new()).is_err());
    }
}
