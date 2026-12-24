use crate::non_empty_string::NonEmptyString;

pub(crate) fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::try_new(text).unwrap()
}
