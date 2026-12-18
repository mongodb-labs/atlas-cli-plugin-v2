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
    /// A response media type without a schema is a response without a body,
    /// for example a `204`: it is left out of `response_bodies`, which may
    /// leave that map empty. A request body without a schema has no meaning
    /// and is an error.
    pub(super) fn try_new(
        version: Version,
        request_body: Option<&ResolvedMediaType>,
        response_bodies: BTreeMap<MediaType, &ResolvedMediaType>,
    ) -> Result<Self, OperationVersionTryNewError> {
        let request_body = match request_body {
            None => None,
            Some(media_type) => {
                let _schema = media_type
                    .schema
                    .as_deref()
                    .ok_or(OperationVersionTryNewError::RequestBodyWithoutSchema)?;
                // TODO: CLOUDP-493711 convert `_schema` into a `DataType`
                None
            }
        };

        let bodies = BTreeMap::new();
        for (_media_type, resolved) in response_bodies {
            let Some(_schema) = resolved.schema.as_deref() else {
                continue;
            };
            // TODO: CLOUDP-493711 convert `_schema` into a `DataType` and insert it into `bodies`
        }

        Ok(Self {
            version,
            request_body,
            response_bodies: bodies,
        })
    }
}

/// Why a resolved OpenAPI operation's version could not become an [`OperationVersion`].
#[derive(Debug, thiserror::Error)]
pub enum OperationVersionTryNewError {
    #[error("the request body has no schema")]
    RequestBodyWithoutSchema,
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::ResolvedOpenAPI;
    use openapiv3_resolve::openapiv3::OpenAPI;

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
        let resolved = ResolvedOpenAPI::try_from(&openapi).unwrap();

        let (_, item) = resolved.paths().paths.iter().next().unwrap();
        let (_, operation) = item.iter().next().unwrap();

        let request_body = operation
            .request_body
            .as_deref()
            .and_then(|body| body.content.values().next());
        let mut responses = BTreeMap::new();
        for response in operation.responses.responses.values() {
            for (content_type, media_type) in &response.content {
                let header = content_type.parse::<VersionedAcceptHeader>().unwrap();
                responses.insert(header.mediatype, media_type);
            }
        }

        OperationVersion::try_new("2024-10-23".parse().unwrap(), request_body, responses)
    }

    #[test]
    fn leaves_a_response_without_a_body_out_of_the_map() {
        let version = convert("version_response_without_schema").unwrap();
        assert!(version.request_body.is_none());
        assert!(version.response_bodies.is_empty());
    }

    #[test]
    fn rejects_a_request_body_without_a_schema() {
        assert!(matches!(
            convert("version_request_without_schema"),
            Err(OperationVersionTryNewError::RequestBodyWithoutSchema)
        ));
    }
}
