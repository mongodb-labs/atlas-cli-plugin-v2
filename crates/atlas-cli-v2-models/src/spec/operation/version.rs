use std::collections::BTreeMap;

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
