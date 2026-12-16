use std::collections::BTreeMap;

use crate::git_sha::GitSha;
use crate::operation_id::OperationId;
use operation::Operation;

use serde::{Deserialize, Serialize};

mod operation;

/// The Atlas API spec, the way we conceptually talk about it.
///
/// OpenAPI describes an API as paths, each with one operation per HTTP verb.
/// Atlas thinks in versioned operations: one operation (for example
/// `getCluster`) that exists in several API versions, where each version has
/// its own request and response schemas. The version is selected with a media
/// type in the `Accept` header (for example `application/vnd.atlas.2024-10-23+json`),
/// which OpenAPI can only express as separate content entries buried in each
/// response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spec {
    pub operations: BTreeMap<OperationId, Operation>,
    pub xgen_sha: GitSha,
}
