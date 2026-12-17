use std::collections::BTreeMap;

use openapiv3_resolve::ResolvedMediaType;
use serde::{Deserialize, Serialize};

use crate::datatypes::DataType;
use crate::versioned_mediatype::{MediaType, Version};

/// A version of an operation (determined by version header, example: application/vnd.atlas.2024-10-23+json)
/// A version can have multiple response types, for example `getOrgBillingCostExplorerUsage` can both return csv and json, different schemas
///
/// Limitations:
/// - we only support JSON requests, so maximum 1 request body
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationVersion {
    pub version: Version,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_body: Option<DataType>,
    pub response_bodies: BTreeMap<MediaType, DataType>,
}

impl OperationVersion {
    /// Builds one version of an operation from its request body media type
    /// (`None` when the version has no versioned request body) and the media
    /// types of its 2xx responses. Assumes every entry belongs to `version`,
    /// that the request body has at most one media type, and that
    /// `response_bodies` is never empty.
    pub(super) fn try_new(
        _version: Version,
        _request_body: Option<&ResolvedMediaType>,
        _response_bodies: BTreeMap<MediaType, &ResolvedMediaType>,
    ) -> Result<Self, OperationVersionTryNewError> {
        todo!("version conversion is built in a later step")
    }
}

/// Why a resolved OpenAPI operation's version could not become an [`OperationVersion`].
#[derive(Debug, thiserror::Error)]
pub enum OperationVersionTryNewError {}
