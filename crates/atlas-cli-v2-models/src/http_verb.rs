use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An HTTP method used by an operation in the Atlas API spec.
///
/// Parsing is case-insensitive. Serializing writes the uppercase name used on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE", try_from = "String")]
pub enum Verb {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("unknown http verb: {0:?}")]
pub struct VerbParseError(String);

impl FromStr for Verb {
    type Err = VerbParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "get" => Ok(Self::Get),
            "post" => Ok(Self::Post),
            "put" => Ok(Self::Put),
            "patch" => Ok(Self::Patch),
            "delete" => Ok(Self::Delete),
            _ => Err(VerbParseError(s.to_owned())),
        }
    }
}

impl TryFrom<String> for Verb {
    type Error = VerbParseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("get", Verb::Get)]
    #[case("post", Verb::Post)]
    #[case("put", Verb::Put)]
    #[case("patch", Verb::Patch)]
    #[case("delete", Verb::Delete)]
    fn parses_lowercase(#[case] input: &str, #[case] expected: Verb) {
        assert_eq!(input.parse::<Verb>(), Ok(expected));
    }

    #[rstest]
    #[case("GET", Verb::Get)]
    #[case("POST", Verb::Post)]
    #[case("PUT", Verb::Put)]
    #[case("PATCH", Verb::Patch)]
    #[case("DELETE", Verb::Delete)]
    fn parses_uppercase(#[case] input: &str, #[case] expected: Verb) {
        assert_eq!(input.parse::<Verb>(), Ok(expected));
    }

    #[rstest]
    #[case("Get", Verb::Get)]
    #[case("pOsT", Verb::Post)]
    #[case("Put", Verb::Put)]
    #[case("pAtCh", Verb::Patch)]
    #[case("DeLeTe", Verb::Delete)]
    fn parses_mixed_case(#[case] input: &str, #[case] expected: Verb) {
        assert_eq!(input.parse::<Verb>(), Ok(expected));
    }

    #[rstest]
    #[case("options")]
    #[case("")]
    #[case("gett")]
    fn rejects_unknown_verb(#[case] input: &str) {
        assert!(input.parse::<Verb>().is_err());
    }

    #[rstest]
    #[case("\"get\"", Verb::Get)]
    #[case("\"DELETE\"", Verb::Delete)]
    #[case("\"pAtCh\"", Verb::Patch)]
    fn deserializes_case_insensitively(#[case] json: &str, #[case] expected: Verb) {
        assert_eq!(serde_json::from_str::<Verb>(json).unwrap(), expected);
    }

    #[test]
    fn serializes_uppercase() {
        assert_eq!(serde_json::to_string(&Verb::Patch).unwrap(), "\"PATCH\"");
    }
}
