use std::collections::BTreeMap;

use openapiv3_resolve::{ResolvedParameter, Shared};
use serde::{Deserialize, Serialize};

use crate::non_empty_string::{NonEmptyString, NonEmptyStringError};

use super::parameter::{Parameter, ParameterTryFromError};

/// The operation's header parameters, keyed by their lowercase header name:
/// HTTP header names are case-insensitive, so `X-Request-Id` and
/// `x-request-id` are the same header. [`Parameter::name`] keeps the
/// original casing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    pub parameters: BTreeMap<NonEmptyString, Parameter>,
}

impl Headers {
    pub(super) fn try_new(
        parameters: &[Shared<ResolvedParameter>],
    ) -> Result<Self, HeadersTryNewError> {
        let mut headers = BTreeMap::<NonEmptyString, Parameter>::new();
        for parameter in parameters {
            let ResolvedParameter::Header { parameter_data, .. } = &**parameter else {
                continue;
            };
            let name = NonEmptyString::try_new(parameter_data.name.to_ascii_lowercase())
                .map_err(HeadersTryNewError::EmptyHeaderName)?;
            if headers.contains_key(&name) {
                return Err(HeadersTryNewError::DuplicateHeader(
                    parameter_data.name.clone(),
                ));
            }
            let parameter = Parameter::try_from(parameter_data)?;
            headers.insert(name, parameter);
        }
        Ok(Self {
            parameters: headers,
        })
    }
}

/// Why a resolved OpenAPI operation's parameters could not become [`Headers`].
#[derive(Debug, thiserror::Error)]
pub enum HeadersTryNewError {
    #[error(transparent)]
    InvalidParameter(#[from] ParameterTryFromError),
    #[error("header name is empty")]
    EmptyHeaderName(#[source] NonEmptyStringError),
    #[error("duplicate header parameter `{0}`")]
    DuplicateHeader(String),
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::ResolvedOpenAPI;
    use openapiv3_resolve::openapiv3::OpenAPI;
    use rstest::rstest;

    use super::*;

    /// Reads the one operation of a fixture and converts its parameters.
    fn headers(fixture: &str) -> Result<Headers, HeadersTryNewError> {
        let path = format!(
            "{}/src/spec/operation/fixtures/{fixture}.yaml",
            env!("CARGO_MANIFEST_DIR")
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();
        let resolved = ResolvedOpenAPI::try_from(&openapi).unwrap();

        let (_, item) = resolved.paths().paths.iter().next().unwrap();
        let (_, operation) = item.iter().next().unwrap();
        Headers::try_new(&operation.parameters)
    }

    fn non_empty(s: &str) -> NonEmptyString {
        NonEmptyString::try_new(s.to_owned()).unwrap()
    }

    #[test]
    fn keys_header_parameters_by_lowercase_name() {
        let headers = headers("headers_two").unwrap();

        assert_eq!(headers.parameters.len(), 2);
        assert_eq!(
            headers.parameters.get(&non_empty("x-request-id")),
            Some(&Parameter {
                description: non_empty("Unique request identifier."),
                name: non_empty("X-Request-Id"),
                required: true,
            })
        );
        assert_eq!(
            headers.parameters.get(&non_empty("x-atlas-ciphertext")),
            Some(&Parameter {
                description: non_empty("Encrypted request payload."),
                name: non_empty("X-Atlas-Ciphertext"),
                required: false,
            })
        );
    }

    #[test]
    fn ignores_non_header_parameters() {
        let headers = headers("headers_mixed").unwrap();

        assert_eq!(headers.parameters.len(), 1);
        assert!(headers.parameters.contains_key(&non_empty("x-request-id")));
    }

    #[rstest]
    #[case("headers_duplicate")]
    #[case("headers_case_duplicate")]
    fn rejects_a_duplicate_header_name(#[case] fixture: &str) {
        assert!(matches!(
            headers(fixture),
            Err(HeadersTryNewError::DuplicateHeader(_))
        ));
    }

    #[test]
    fn rejects_an_empty_header_name() {
        assert!(matches!(
            headers("headers_empty_name"),
            Err(HeadersTryNewError::EmptyHeaderName(_))
        ));
    }

    #[test]
    fn rejects_a_header_without_a_description() {
        assert!(matches!(
            headers("headers_missing_description"),
            Err(HeadersTryNewError::InvalidParameter(
                ParameterTryFromError::MissingDescription
            ))
        ));
    }
}
