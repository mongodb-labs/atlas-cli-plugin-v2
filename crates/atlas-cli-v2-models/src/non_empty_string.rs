use nutype::nutype;

/// A string that is not empty.
#[nutype(
    validate(not_empty),
    derive(
        Debug,
        Clone,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Hash,
        Display,
        AsRef,
        TryFrom,
        FromStr,
        Serialize,
        Deserialize
    )
)]
pub struct NonEmptyString(String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_non_empty_string() {
        assert_eq!(
            NonEmptyString::try_new("groupId".to_owned())
                .unwrap()
                .as_ref(),
            "groupId"
        );
    }

    #[test]
    fn rejects_the_empty_string() {
        assert_eq!(
            NonEmptyString::try_new(String::new()),
            Err(NonEmptyStringError::NotEmptyViolated)
        );
    }

    // Snapshots and spec files store these as plain JSON strings.
    #[test]
    fn serializes_as_a_plain_json_string() {
        let name = NonEmptyString::try_new("groupId".to_owned()).unwrap();
        assert_eq!(serde_json::to_string(&name).unwrap(), r#""groupId""#);
        assert_eq!(
            serde_json::from_str::<NonEmptyString>(r#""groupId""#).unwrap(),
            name
        );
        assert!(serde_json::from_str::<NonEmptyString>(r#""""#).is_err());
    }
}
