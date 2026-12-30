use nutype::nutype;

/// The name of an entity within a group.
#[nutype(
    validate(not_empty),
    derive(
        Debug,
        Clone,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Display,
        AsRef,
        FromStr,
        Serialize,
        Deserialize
    )
)]
pub struct EntityName(String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_name_with_spaces() {
        let name = EntityName::try_new("Slow Query Logs".to_owned()).unwrap();
        assert_eq!(name.as_ref(), "Slow Query Logs");
    }

    #[test]
    fn rejects_the_empty_name() {
        assert_eq!(
            EntityName::try_new(String::new()),
            Err(EntityNameError::NotEmptyViolated)
        );
    }
}
