use atlas_cli_v2_models::http_verb::Verb;
use atlas_cli_v2_models::non_empty_string::NonEmptyString;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::{Headers, ParameterizedPath};

use super::OperationVersions;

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
