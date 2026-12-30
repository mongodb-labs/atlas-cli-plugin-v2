use std::collections::BTreeSet;

use atlas_cli_v2_models::hierarchy::OperationConfig;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::{self, Spec};
use atlas_cli_v2_models::versioned_mediatype::Version;
use heck::ToKebabCase;

use crate::from_hierarchy::TryFromHierarchy;

use super::{
    Body, BodyError, Headers, OperationChild, OperationVersions, OperationVersionsError,
    ParameterizedPath, Part, Verb,
};

/// One command that sends a request.
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub id: OperationId,
    pub description: NonEmptyString,
    pub method: Verb,
    /// The URL path, with its path and query parameters.
    pub path: ParameterizedPath,
    pub headers: Headers,
    pub versions: OperationVersions,
}

impl TryFrom<&spec::Operation> for Operation {
    type Error = OperationFromSpecError;

    fn try_from(operation: &spec::Operation) -> Result<Self, Self::Error> {
        let versions = operation
            .versions
            .iter()
            .map(
                |(version, content)| match OperationChild::try_from(content) {
                    Ok(child) => match duplicate_flag(operation, child.request.as_ref()) {
                        None => Ok((*version, child)),
                        Some(name) => Err(OperationFromSpecError::DuplicateFlag {
                            version: *version,
                            name,
                        }),
                    },
                    Err(source) => Err(OperationFromSpecError::RequestBody {
                        version: *version,
                        source,
                    }),
                },
            )
            .collect::<Result<_, _>>()?;
        Ok(Self {
            id: operation.operation_id.clone(),
            description: operation.description.clone(),
            method: operation.http_verb,
            path: operation.path.clone(),
            headers: operation.headers.clone(),
            versions: OperationVersions::try_new(versions)?,
        })
    }
}

impl TryFromHierarchy for Operation {
    type Node = OperationConfig;
    type Error = OperationError;

    fn try_from_hierarchy(spec: &Spec, config: &Self::Node) -> Result<Self, Self::Error> {
        // TODO: CLOUDP-493625: carry over `config.template`.
        let id = &config.operation_id;
        let operation = spec
            .operations
            .get(id)
            .ok_or_else(|| OperationError::NotInSpec(id.clone()))?;
        Self::try_from(operation).map_err(|error| match error {
            OperationFromSpecError::RequestBody { version, source } => {
                OperationError::RequestBody {
                    id: id.clone(),
                    version,
                    source,
                }
            }
            OperationFromSpecError::DuplicateFlag { version, name } => {
                OperationError::DuplicateFlag {
                    id: id.clone(),
                    version,
                    name,
                }
            }
            OperationFromSpecError::NoVersions(source) => OperationError::NoVersions {
                id: id.clone(),
                source,
            },
        })
    }
}

/// The first name that two flags of the command would share. Parameters and body
/// properties are all flags of the same command, and names are compared as they
/// are typed: `fooBar` and `foo.bar` are both `--foo-bar`.
fn duplicate_flag(operation: &spec::Operation, body: Option<&Body>) -> Option<String> {
    let path = operation.path.parts.iter().filter_map(|part| match part {
        Part::Parameter(parameter) => Some(parameter),
        Part::Const(_) => None,
    });
    let query = operation.path.query_parameters.iter();
    let parameters = path
        .chain(query.map(|query| &query.parameter))
        .chain(operation.headers.parameters.values())
        .map(|parameter| parameter.name.as_ref().to_kebab_case());
    let properties = body.into_iter().flat_map(|body| &body.flags).map(|flag| {
        let path = flag.path();
        let names: Vec<&str> = path.names().iter().map(AsRef::as_ref).collect();
        names.join(".").to_kebab_case()
    });

    let mut names = BTreeSet::new();
    parameters
        .chain(properties)
        .find(|name| !names.insert(name.clone()))
}

/// Why a spec operation could not become an [`Operation`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum OperationFromSpecError {
    /// The flags of a request body cannot be derived from its schema.
    #[error("invalid request body of API version {version}")]
    RequestBody {
        version: Version,
        #[source]
        source: BodyError,
    },
    /// The command line could not tell the two flags apart.
    #[error("API version {version} has two flags called `--{name}`")]
    DuplicateFlag { version: Version, name: String },
    /// A request has to name an API version, so the command could not send one.
    #[error(transparent)]
    NoVersions(#[from] OperationVersionsError),
}

/// Why a hierarchy slot could not become an [`Operation`].
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    /// There is no request to build the command from.
    #[error("operation `{0}` is not in the spec")]
    NotInSpec(OperationId),
    /// A request has to name an API version, so the command could not send one.
    #[error("operation `{id}` has no API version")]
    NoVersions {
        id: OperationId,
        #[source]
        source: OperationVersionsError,
    },
    /// The command line could not tell the two flags apart. One of them may be a
    /// flag of the CLI itself.
    #[error("operation `{id}`, API version {version}, has two flags called `--{name}`")]
    DuplicateFlag {
        id: OperationId,
        version: Version,
        name: String,
    },
    /// The flags of a request body cannot be derived from its schema.
    #[error("invalid request body of operation `{id}`, API version {version}")]
    RequestBody {
        id: OperationId,
        version: Version,
        #[source]
        source: BodyError,
    },
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::{slot, spec, yaml};

    #[test]
    fn rejects_an_operation_that_is_not_in_the_spec() {
        assert_eq!(
            Operation::try_from_hierarchy(&spec(), &slot("getGroupMissing")),
            Err(OperationError::NotInSpec(
                "getGroupMissing".parse().unwrap()
            ))
        );
    }

    #[test]
    fn reports_the_operation_with_an_invalid_request_body() {
        let mut spec = spec();
        let id: OperationId = "createGroupCluster".parse().unwrap();
        for version in spec.operations.get_mut(&id).unwrap().versions.values_mut() {
            version.request_body = Some(yaml("{ properties: { '': { type: string } } }"));
        }

        assert!(matches!(
            Operation::try_from_hierarchy(&spec, &slot("createGroupCluster")),
            Err(OperationError::RequestBody { .. })
        ));
    }

    #[rstest]
    #[case::path_and_body("{ properties: { groupId: { type: string } } }", "group-id")]
    #[case::two_body_flags(
        "{ properties: { a.b: { type: string }, a: { properties: { b: { type: string } } } } }",
        "a-b"
    )]
    #[case::same_spelling(
        "{ properties: { fooBar: { type: string }, foo: { properties: { bar: { type: string } } } } }",
        "foo-bar"
    )]
    fn rejects_two_flags_with_the_same_name(#[case] body: &str, #[case] flag: &str) {
        let mut spec = spec();
        let id: OperationId = "createGroupCluster".parse().unwrap();
        for version in spec.operations.get_mut(&id).unwrap().versions.values_mut() {
            version.request_body = Some(yaml(body));
        }

        let result = Operation::try_from_hierarchy(&spec, &slot("createGroupCluster"));

        assert!(matches!(
            result,
            Err(OperationError::DuplicateFlag { name, .. }) if name == flag
        ));
    }

    #[test]
    fn names_the_api_version_as_a_date_in_an_error() {
        let error = OperationError::DuplicateFlag {
            id: "createGroupCluster".parse().unwrap(),
            version: "2024-10-23".parse().unwrap(),
            name: "groupId".to_owned(),
        };

        assert!(error.to_string().contains("API version 2024-10-23,"));
    }

    #[test]
    fn rejects_an_operation_without_versions() {
        assert!(matches!(
            Operation::try_from_hierarchy(&spec(), &slot("getSystemStatus")),
            Err(OperationError::NoVersions { .. })
        ));
    }
}
