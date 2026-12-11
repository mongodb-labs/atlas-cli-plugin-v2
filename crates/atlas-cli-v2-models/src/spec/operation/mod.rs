use std::collections::BTreeMap;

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
