use std::collections::BTreeMap;

use openapiv3_resolve::openapiv3::{self, OpenAPI};
use schemars::Schema;
use serde::{Deserialize, Serialize};

use crate::spec::schema::{self, BundleError};
use crate::versioned_mediatype::{MediaType, Version};

/// A version of an operation (determined by version header, example: application/vnd.atlas.2024-10-23+json)
/// A version can have multiple response types, for example `getOrgBillingCostExplorerUsage` can both return csv and json, different schemas
///
/// Limitations:
/// - we only support JSON requests, so maximum 1 request body
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationVersion {
    pub version: Version,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_body: Option<Schema>,
    /// `None` for a response without a body, for example a `204`.
    pub response_bodies: BTreeMap<MediaType, Option<Schema>>,
}

impl OperationVersion {
    /// A request body without a schema has no meaning and is an error. A
    /// response without one keeps its media type, which the request still has
    /// to ask for.
    pub(super) fn try_new(
        version: Version,
        request_body: Option<&openapiv3::MediaType>,
        response_bodies: BTreeMap<MediaType, &openapiv3::MediaType>,
        openapi: &OpenAPI,
    ) -> Result<Self, OperationVersionTryNewError> {
        let request_body = match request_body {
            None => None,
            Some(media_type) => {
                let schema = media_type
                    .schema
                    .as_ref()
                    .ok_or(OperationVersionTryNewError::RequestBodyWithoutSchema)?;
                Some(schema::convert_request(schema, openapi)?)
            }
        };

        let mut bodies = BTreeMap::new();
        for (media_type, content) in response_bodies {
            let schema = content
                .schema
                .as_ref()
                .map(|schema| schema::convert_response(schema, openapi))
                .transpose()?;
            bodies.insert(media_type, schema);
        }

        Ok(Self {
            version,
            request_body,
            response_bodies: bodies,
        })
    }
}

/// Why an OpenAPI operation's version could not become an [`OperationVersion`].
#[derive(Debug, thiserror::Error)]
pub enum OperationVersionTryNewError {
    #[error("the request body has no schema")]
    RequestBodyWithoutSchema,
    #[error("failed to convert a schema")]
    InvalidSchema(#[from] BundleError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versioned_mediatype::VersionedAcceptHeader;

    /// Converts the one operation of a fixture: its request body media type
    /// and the media types of its 2xx responses, as `try_new` takes them.
    fn convert(fixture: &str) -> Result<OperationVersion, OperationVersionTryNewError> {
        let path = format!(
            "{}/src/spec/operation/fixtures/{fixture}.yaml",
            env!("CARGO_MANIFEST_DIR")
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();

        let item = openapi.paths.paths.values().next().unwrap();
        let (_, operation) = item.as_item().unwrap().iter().next().unwrap();

        let request_body = operation
            .request_body
            .as_ref()
            .and_then(|body| body.as_item()?.content.values().next());
        let mut responses = BTreeMap::new();
        for response in operation.responses.responses.values() {
            for (content_type, media_type) in &response.as_item().unwrap().content {
                let header = content_type.parse::<VersionedAcceptHeader>().unwrap();
                responses.insert(header.mediatype, media_type);
            }
        }

        OperationVersion::try_new(
            "2024-10-23".parse().unwrap(),
            request_body,
            responses,
            &openapi,
        )
    }

    #[test]
    fn keeps_the_media_type_of_a_response_without_a_body() {
        let version = convert("version_response_without_schema").unwrap();
        assert!(version.request_body.is_none());
        assert_eq!(
            version.response_bodies,
            BTreeMap::from([(MediaType::Json, None)])
        );
    }

    #[test]
    fn rejects_a_request_body_without_a_schema() {
        assert!(matches!(
            convert("version_request_without_schema"),
            Err(OperationVersionTryNewError::RequestBodyWithoutSchema)
        ));
    }

    #[test]
    fn rejects_a_schema_that_references_a_missing_component() {
        assert!(matches!(
            convert("version_missing_schema_ref"),
            Err(OperationVersionTryNewError::InvalidSchema(_))
        ));
    }
}
