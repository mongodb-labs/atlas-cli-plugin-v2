use std::collections::BTreeMap;

use openapiv3_resolve::openapiv3::{self, OpenAPI};
use serde::{Deserialize, Serialize};

use super::header_name::{HeaderName, HeaderNameError};
use super::parameter::{Parameter, SingleParameterTryNewError};

/// The operation's header parameters, keyed by their header name.
/// [`Parameter::name`] keeps the original casing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    pub parameters: BTreeMap<HeaderName, Parameter>,
}

impl Headers {
    pub(super) fn try_new(
        parameters: &[&openapiv3::Parameter],
        openapi: &OpenAPI,
    ) -> Result<Self, HeadersTryNewError> {
        let mut headers = BTreeMap::<HeaderName, Parameter>::new();
        for parameter in parameters {
            let openapiv3::Parameter::Header { parameter_data, .. } = parameter else {
                continue;
            };
            let name = HeaderName::try_new(parameter_data.name.as_str())
                .map_err(HeadersTryNewError::EmptyHeaderName)?;
            if headers.contains_key(&name) {
                return Err(HeadersTryNewError::DuplicateHeader(
                    parameter_data.name.clone(),
                ));
            }
            let parameter = Parameter::try_new(parameter_data, openapi)?;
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
    InvalidParameter(#[from] SingleParameterTryNewError),
    #[error("header name is empty")]
    EmptyHeaderName(#[source] HeaderNameError),
    #[error("duplicate header parameter `{0}`")]
    DuplicateHeader(String),
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::openapiv3::OpenAPI;
    use rstest::rstest;

    use super::*;
    use crate::spec::ValueKind;
    use crate::spec::operation::parameter::ParameterTryNewError;
    use crate::spec::operation::resolve_parameters;
    use crate::test_support::non_empty;

    /// Reads the one operation of a fixture and converts its parameters.
    fn headers(fixture: &str) -> Result<Headers, HeadersTryNewError> {
        let path = format!(
            "{}/src/spec/operation/fixtures/{fixture}.yaml",
            env!("CARGO_MANIFEST_DIR")
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();

        let item = openapi.paths.paths.values().next().unwrap();
        let (_, operation) = item.as_item().unwrap().iter().next().unwrap();
        let parameters = resolve_parameters(operation, &openapi).unwrap();
        Headers::try_new(&parameters, &openapi)
    }

    fn header(name: &str) -> HeaderName {
        HeaderName::try_new(name).unwrap()
    }

    #[test]
    fn keys_header_parameters_by_lowercase_name() {
        let headers = headers("headers_two").unwrap();

        assert_eq!(headers.parameters.len(), 2);
        assert_eq!(
            headers.parameters.get(&header("x-request-id")),
            Some(&Parameter {
                description: Some(non_empty("Unique request identifier.")),
                name: non_empty("X-Request-Id"),
                required: true,
                kind: ValueKind::String,
            })
        );
        assert_eq!(
            headers.parameters.get(&header("x-atlas-ciphertext")),
            Some(&Parameter {
                description: Some(non_empty("Encrypted request payload.")),
                name: non_empty("X-Atlas-Ciphertext"),
                required: false,
                kind: ValueKind::String,
            })
        );
    }

    #[test]
    fn ignores_non_header_parameters() {
        let headers = headers("headers_mixed").unwrap();

        assert_eq!(headers.parameters.len(), 1);
        assert!(headers.parameters.contains_key(&header("x-request-id")));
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
                SingleParameterTryNewError::Invalid(ParameterTryNewError::MissingDescription)
            ))
        ));
    }
}
