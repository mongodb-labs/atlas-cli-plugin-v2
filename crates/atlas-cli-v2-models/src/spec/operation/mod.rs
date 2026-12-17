use std::collections::BTreeMap;

use openapiv3_resolve::indexmap::IndexMap;
use openapiv3_resolve::{
    ResolvedMediaType, ResolvedOperation, ResolvedParameter, Shared, openapiv3::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::http_verb::Verb;
use crate::non_empty_string::{NonEmptyString, NonEmptyStringError};
use crate::operation_id::{OperationId, OperationIdParseError};
use crate::versioned_mediatype::{
    MediaType, Version, VersionedAcceptHeader, VersionedAcceptHeaderParseError,
};

mod headers;
mod parameter;
mod path;
mod version;

use headers::{Headers, HeadersTryNewError};
use path::{ParameterizedPath, ParameterizedPathTryNewError};
use version::{OperationVersion, OperationVersionTryNewError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub description: NonEmptyString,
    pub operation_id: OperationId,
    pub http_verb: Verb,
    pub path: ParameterizedPath,
    pub headers: Headers,
    pub versions: BTreeMap<Version, OperationVersion>,
}

impl Operation {
    /// Converts one resolved OpenAPI operation, found at `path` with `http_verb`.
    pub(super) fn try_new(
        path: &str,
        http_verb: Verb,
        operation: &ResolvedOperation,
    ) -> Result<Self, OperationTryNewError> {
        let description = NonEmptyString::try_new(
            operation
                .description
                .as_deref()
                .ok_or(OperationTryNewError::MissingDescription)?,
        )
        .map_err(OperationTryNewError::EmptyDescription)?;

        let operation_id = match operation.operation_id.as_deref() {
            None => return Err(OperationTryNewError::MissingOperationId),
            Some(operation_id) => operation_id
                .parse()
                .map_err(OperationTryNewError::InvalidOperationId)?,
        };

        // The CLI does not support cookie parameters.
        // Throw an Err if we encounter one.
        reject_cookie_parameters(&operation.parameters)?;

        // Group requests and responses per version
        let versions = versions(operation)?;

        let path = ParameterizedPath::try_new(path, &operation.parameters)
            .map_err(OperationTryNewError::InvalidPath)?;

        let headers = Headers::try_new(&operation.parameters)
            .map_err(OperationTryNewError::InvalidHeaders)?;

        Ok(Self {
            description,
            operation_id,
            http_verb,
            path,
            headers,
            versions,
        })
    }
}

/// The CLI never sends or reads cookies parameters
/// Returns an OperationTryNewError::UnsupportedCookieParameter when we find cookie parameters
fn reject_cookie_parameters(
    parameters: &[Shared<ResolvedParameter>],
) -> Result<(), OperationTryNewError> {
    for parameter in parameters {
        if let ResolvedParameter::Cookie { parameter_data, .. } = &**parameter {
            return Err(OperationTryNewError::UnsupportedCookieParameter(
                parameter_data.name.clone(),
            ));
        }
    }
    Ok(())
}

/// Builds one [`OperationVersion`] per API version the operation serves,
/// grouped by version and checked against each other.
fn versions(
    operation: &ResolvedOperation,
) -> Result<BTreeMap<Version, OperationVersion>, OperationTryNewError> {
    // Group the response schemas per version
    let response_bodies = response_bodies(operation)?;

    // Group request  schemas per version and content type
    // Operations don't need to have a request body, so return an empty BTreeMap if it's not defined
    let request_versions = match operation.request_body.as_deref() {
        Some(request_body) => versioned_content(&request_body.content)?,
        None => BTreeMap::new(),
    };

    // Make sure that every request has a corresponding response
    for version in request_versions.keys() {
        if !response_bodies.contains_key(version) {
            return Err(OperationTryNewError::RequestBodyWithoutResponse(*version));
        }
    }

    // Flatten the list of versions and mediatypes
    // Pick the first mediatype, if there are multiple, throw an error.
    // For example the request has 2 content types per request (does not exist in the current OpenAPI spec)
    let mut request_bodies = request_bodies(request_versions)?;

    // Combine request bodies and responses into a BTreeMap<Verion, OperationVersion>
    let mut versions = BTreeMap::new();
    for (version, version_responses) in response_bodies {
        let operation_version =
            OperationVersion::try_new(version, request_bodies.remove(&version), version_responses)?;
        versions.insert(version, operation_version);
    }

    Ok(versions)
}

/// Collects the media types of the 2xx responses of each API version the
/// operation serves. Other status codes do not exist for the CLI.
fn response_bodies(
    operation: &ResolvedOperation,
) -> Result<BTreeMap<Version, BTreeMap<MediaType, &ResolvedMediaType>>, OperationTryNewError> {
    let mut response_bodies: BTreeMap<Version, BTreeMap<MediaType, &ResolvedMediaType>> =
        BTreeMap::new();
    for (status_code, response) in &operation.responses.responses {
        let StatusCode::Code(code) = *status_code else {
            continue;
        };
        if !(200..=299).contains(&code) {
            continue;
        }
        for (version, media_types) in versioned_content(&response.content)? {
            response_bodies
                .entry(version)
                .or_default()
                .extend(media_types);
        }
    }
    Ok(response_bodies)
}

/// Picks the request body media type of each API version. A version sends at
/// most one request body media type.
fn request_bodies(
    request_versions: BTreeMap<Version, BTreeMap<MediaType, &ResolvedMediaType>>,
) -> Result<BTreeMap<Version, &ResolvedMediaType>, OperationTryNewError> {
    let mut request_bodies = BTreeMap::new();
    for (version, media_types) in request_versions {
        if media_types.len() > 1 {
            return Err(OperationTryNewError::AmbiguousRequestBody(version));
        }
        for (_, media_type) in media_types {
            request_bodies.insert(version, media_type);
        }
    }
    Ok(request_bodies)
}

/// Groups the media types of one OpenAPI `content` map by the API version in
/// their versioned accept header, e.g. `application/vnd.atlas.2024-10-23+json`
/// goes to version `2024-10-23` with media type `json`.
///
/// Content types without an Atlas version, e.g. plain `application/json`,
/// cannot be attributed to an operation version and are skipped.
fn versioned_content(
    content: &IndexMap<String, ResolvedMediaType>,
) -> Result<BTreeMap<Version, BTreeMap<MediaType, &ResolvedMediaType>>, OperationTryNewError> {
    let mut versions: BTreeMap<Version, BTreeMap<MediaType, &ResolvedMediaType>> = BTreeMap::new();
    for (content_type, media_type) in content {
        let header = match content_type.parse::<VersionedAcceptHeader>() {
            Ok(header) => header,
            Err(VersionedAcceptHeaderParseError::InvalidPrefix(_)) => continue,
            Err(source) => {
                return Err(OperationTryNewError::InvalidVersionedContentType {
                    content_type: content_type.clone(),
                    source,
                });
            }
        };
        versions
            .entry(header.version)
            .or_default()
            .insert(header.mediatype, media_type);
    }
    Ok(versions)
}

/// Why a resolved OpenAPI operation could not become an [`Operation`].
#[derive(Debug, thiserror::Error)]
pub enum OperationTryNewError {
    #[error("description is missing")]
    MissingDescription,
    #[error("description is empty")]
    EmptyDescription(#[source] NonEmptyStringError),
    #[error("operationId is missing")]
    MissingOperationId,
    #[error(transparent)]
    InvalidOperationId(#[from] OperationIdParseError),
    #[error("cookie parameter `{0}` is not supported")]
    UnsupportedCookieParameter(String),
    #[error("content type `{content_type}` is a versioned accept header that does not parse")]
    InvalidVersionedContentType {
        content_type: String,
        #[source]
        source: VersionedAcceptHeaderParseError,
    },
    #[error("request body version {0} has no 2xx response")]
    RequestBodyWithoutResponse(Version),
    #[error("request body of version {0} has more than one media type")]
    AmbiguousRequestBody(Version),
    #[error(transparent)]
    InvalidPath(#[from] ParameterizedPathTryNewError),
    #[error(transparent)]
    InvalidHeaders(#[from] HeadersTryNewError),
    #[error(transparent)]
    InvalidVersion(#[from] OperationVersionTryNewError),
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use openapiv3_resolve::ResolvedOpenAPI;
    use openapiv3_resolve::openapiv3::OpenAPI;

    use super::*;

    /// Reads the one operation of a fixture and converts it.
    fn operation(fixture: &str) -> Result<Operation, OperationTryNewError> {
        let path = format!(
            "{}/src/spec/operation/fixtures/{fixture}.yaml",
            env!("CARGO_MANIFEST_DIR")
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();
        let resolved = ResolvedOpenAPI::try_from(&openapi).unwrap();

        let (path, item) = resolved.paths().paths.iter().next().unwrap();
        let (verb, operation) = item.iter().next().unwrap();
        Operation::try_new(path, Verb::from_str(verb).unwrap(), operation)
    }

    #[test]
    fn rejects_a_missing_description() {
        assert!(matches!(
            operation("operation_missing_description"),
            Err(OperationTryNewError::MissingDescription)
        ));
    }

    #[test]
    fn rejects_an_empty_description() {
        assert!(matches!(
            operation("operation_empty_description"),
            Err(OperationTryNewError::EmptyDescription(_))
        ));
    }

    #[test]
    fn rejects_a_missing_operation_id() {
        assert!(matches!(
            operation("operation_missing_operation_id"),
            Err(OperationTryNewError::MissingOperationId)
        ));
    }

    #[test]
    fn rejects_an_invalid_operation_id() {
        assert!(matches!(
            operation("operation_invalid_operation_id"),
            Err(OperationTryNewError::InvalidOperationId(_))
        ));
    }

    #[test]
    fn rejects_a_cookie_parameter() {
        let error = operation("operation_cookie_parameter").unwrap_err();
        assert!(matches!(
            error,
            OperationTryNewError::UnsupportedCookieParameter(name) if name == "sessionId"
        ));
    }

    #[test]
    fn rejects_an_invalid_versioned_content_type() {
        let error = operation("operation_invalid_versioned_content_type").unwrap_err();
        assert!(matches!(
            error,
            OperationTryNewError::InvalidVersionedContentType {
                ref content_type,
                source: VersionedAcceptHeaderParseError::InvalidVersion(_)
            } if content_type == "application/vnd.atlas.2024-13-01+json"
        ));
    }

    #[test]
    fn rejects_a_request_body_without_a_response() {
        let error = operation("operation_request_body_without_response").unwrap_err();
        let version = "2024-10-23".parse().unwrap();
        assert!(matches!(
            error,
            OperationTryNewError::RequestBodyWithoutResponse(v) if v == version
        ));
    }

    #[test]
    fn rejects_an_ambiguous_request_body() {
        let error = operation("operation_ambiguous_request_body").unwrap_err();
        let version = "2024-10-23".parse().unwrap();
        assert!(matches!(
            error,
            OperationTryNewError::AmbiguousRequestBody(v) if v == version
        ));
    }

    fn media_type() -> ResolvedMediaType {
        ResolvedMediaType {
            schema: None,
            example: None,
            examples: IndexMap::new(),
            encoding: IndexMap::new(),
            extensions: IndexMap::new(),
        }
    }

    #[test]
    fn groups_versioned_content_by_version_and_skips_the_rest() {
        let mut content = IndexMap::new();
        content.insert("application/json".to_owned(), media_type());
        content.insert(
            "application/vnd.atlas.2024-10-23+json".to_owned(),
            media_type(),
        );
        content.insert(
            "application/vnd.atlas.2024-10-23+csv".to_owned(),
            media_type(),
        );
        content.insert(
            "application/vnd.atlas.preview+json".to_owned(),
            media_type(),
        );

        let grouped = versioned_content(&content).unwrap();

        assert_eq!(grouped.len(), 2);
        let stable = grouped
            .get(&"2024-10-23".parse::<Version>().unwrap())
            .unwrap();
        assert_eq!(
            stable.keys().copied().collect::<Vec<_>>(),
            vec![MediaType::Json, MediaType::Csv]
        );
        let preview = grouped.get(&Version::Preview).unwrap();
        assert_eq!(
            preview.keys().copied().collect::<Vec<_>>(),
            [MediaType::Json]
        );
    }
}
