use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use nutype::nutype;

/// The values a string flag accepts, in spec order.
#[nutype(
    validate(predicate = |values| !values.is_empty()),
    derive(Debug, Clone, PartialEq, Eq, AsRef)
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
