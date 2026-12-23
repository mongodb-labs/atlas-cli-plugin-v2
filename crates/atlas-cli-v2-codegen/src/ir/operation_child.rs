use std::collections::BTreeMap;

use atlas_cli_v2_models::spec::OperationVersion;
use atlas_cli_v2_models::versioned_mediatype::MediaType;
use schemars::Schema;

use super::Body;

/// What one API version of an operation sends and receives.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationChild {
    pub request: Option<Body>,
    /// The media types the response can have, `None` for one without a body,
    /// as with a `204`.
    pub responses: BTreeMap<MediaType, Option<Schema>>,
}

impl From<&OperationVersion> for OperationChild {
    fn from(version: &OperationVersion) -> Self {
        Self {
            request: version.request_body.as_ref().map(Body::from),
            responses: version.response_bodies.clone(),
        }
    }
}
