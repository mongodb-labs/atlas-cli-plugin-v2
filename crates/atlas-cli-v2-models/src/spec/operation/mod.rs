use std::collections::BTreeMap;

use openapiv3_resolve::ResolvedOperation;
use serde::{Deserialize, Serialize};

use crate::{http_verb::Verb, operation_id::OperationId, versioned_mediatype::Version};

mod headers;
mod parameter;
mod path;
mod version;

use headers::Headers;
use path::ParameterizedPath;
use version::OperationVersion;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub description: String,
    pub operation_id: OperationId,
    pub http_verb: Verb,
    pub path: ParameterizedPath,
    pub headers: Headers,
    pub versions: BTreeMap<Version, OperationVersion>,
}

impl Operation {
    /// Converts one resolved OpenAPI operation, found at `path` with `http_verb`.
    pub(super) fn try_new(
        _path: &str,
        _http_verb: Verb,
        _operation: &ResolvedOperation,
    ) -> Result<Self, OperationTryNewError> {
        todo!("operation conversion is built in the next step")
    }
}

/// Why a resolved OpenAPI operation could not become an [`Operation`].
#[derive(Debug, thiserror::Error)]
pub enum OperationTryNewError {}
