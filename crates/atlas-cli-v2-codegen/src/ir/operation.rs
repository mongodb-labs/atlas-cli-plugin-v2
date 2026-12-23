use atlas_cli_v2_models::hierarchy::OperationConfig;
use atlas_cli_v2_models::http_verb::Verb;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::{self, Headers, ParameterizedPath, Spec};

use crate::from_hierarchy::TryFromHierarchy;

use super::{OperationChild, OperationVersions, OperationVersionsError};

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
    type Error = OperationVersionsError;

    fn try_from(operation: &spec::Operation) -> Result<Self, Self::Error> {
        let versions = operation
            .versions
            .iter()
            .map(|(version, content)| (*version, OperationChild::from(content)))
            .collect();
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
        Self::try_from(operation).map_err(|source| OperationError::NoVersions {
            id: id.clone(),
            source,
        })
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{slot, spec};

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
    fn rejects_an_operation_without_versions() {
        assert!(matches!(
            Operation::try_from_hierarchy(&spec(), &slot("getSystemStatus")),
            Err(OperationError::NoVersions { .. })
        ));
    }
}
