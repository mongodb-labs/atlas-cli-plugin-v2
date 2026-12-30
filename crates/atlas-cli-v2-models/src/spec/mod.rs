use std::{collections::BTreeMap, str::FromStr};

use crate::git_sha::{GitSha, GitShaError};
use crate::http_verb::{Verb, VerbParseError};
use crate::operation_id::OperationId;
use openapiv3_resolve::openapiv3::OpenAPI;
use openapiv3_resolve::{ResolveError, ResolveWithOpenAPI, ResolvedOpenAPI};
use operation::{OperationTryNewError, SourceOperation};

pub use composition::{Composition, ValueTypeError};
pub use enum_values::{EnumValues, EnumValuesError};
pub use operation::{
    HeaderName, HeaderNameError, Headers, Operation, OperationVersion, Parameter,
    ParameterizedPath, Part, QueryParameter, Suffix,
};
pub use value_count::ValueCount;
pub use value_kind::ValueKind;

use serde::{Deserialize, Serialize};
use thiserror::Error;

mod composition;
mod enum_values;
mod operation;
mod schema;
mod value_count;
mod value_kind;

/// The Atlas API spec, the way we conceptually talk about it.
///
/// OpenAPI describes an API as paths, each with one operation per HTTP verb.
/// Atlas thinks in versioned operations: one operation (for example
/// `getCluster`) that exists in several API versions, where each version has
/// its own request and response schemas. The version is selected with a media
/// type in the `Accept` header (for example `application/vnd.atlas.2024-10-23+json`),
/// which OpenAPI can only express as separate content entries buried in each
/// response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    pub operations: BTreeMap<OperationId, Operation>,
    pub xgen_sha: GitSha,
}

/// The `info` extension that holds the commit of the spec repository.
const XGEN_SHA_EXTENSION: &str = "x-xgen-sha";

impl TryFrom<&OpenAPI> for Spec {
    type Error = SpecTryFromError;

    fn try_from(openapi: &OpenAPI) -> Result<Self, Self::Error> {
        let resolved = ResolvedOpenAPI::try_from(openapi)?;
        let xgen_sha = xgen_sha(&resolved)?;

        let mut operations = BTreeMap::new();
        // The resolved document has the paths and verbs of the source, keyed
        // the same way. Schemas are read from the source, which keeps the
        // names of the components they reference.
        for (path, item) in resolved.paths().paths.iter() {
            let source_item = openapi
                .paths
                .paths
                .get(path)
                .ok_or_else(|| SpecTryFromError::SourcePathMissing(path.clone()))?
                .resolve(openapi)?;
            for (verb, operation) in item.iter() {
                let http_verb = Verb::from_str(verb)?;
                let source_operation = source_item
                    .iter()
                    .find(|(source_verb, _)| *source_verb == verb)
                    .ok_or(SpecTryFromError::SourceOperationMissing {
                        path: path.clone(),
                        verb: http_verb,
                    })?
                    .1;
                let operation = Operation::try_new(
                    path,
                    http_verb,
                    SourceOperation {
                        resolved: operation,
                        source: source_operation,
                        openapi,
                    },
                )
                .map_err(|source| SpecTryFromError::Operation {
                    path: path.clone(),
                    verb: http_verb,
                    source,
                })?;

                let operation_id = operation.operation_id.clone();
                if operations.insert(operation_id.clone(), operation).is_some() {
                    return Err(SpecTryFromError::DuplicateOperationId(operation_id));
                }
            }
        }

        Ok(Self {
            operations,
            xgen_sha,
        })
    }
}

fn xgen_sha(openapi: &ResolvedOpenAPI) -> Result<GitSha, SpecTryFromError> {
    openapi
        .info()
        .extensions
        .get(XGEN_SHA_EXTENSION)
        .ok_or(SpecTryFromError::MissingXgenSha)?
        .as_str()
        .ok_or(SpecTryFromError::XgenShaNotAString)?
        .parse()
        .map_err(SpecTryFromError::InvalidXgenSha)
}

/// Why an OpenAPI document could not become a [`Spec`].
#[derive(Debug, Error)]
pub enum SpecTryFromError {
    #[error(transparent)]
    Unresolvable(#[from] ResolveError),
    #[error("`info.{XGEN_SHA_EXTENSION}` is missing")]
    MissingXgenSha,
    #[error("`info.{XGEN_SHA_EXTENSION}` is not a string")]
    XgenShaNotAString,
    #[error("`info.{XGEN_SHA_EXTENSION}` is not a valid git sha")]
    InvalidXgenSha(#[source] GitShaError),
    #[error(transparent)]
    UnsupportedVerb(#[from] VerbParseError),
    #[error("the source document has no path `{0}`")]
    SourcePathMissing(String),
    #[error("the source document has no {verb:?} operation on `{path}`")]
    SourceOperationMissing { path: String, verb: Verb },
    #[error("failed to convert operation {verb:?} {path}")]
    Operation {
        path: String,
        verb: Verb,
        #[source]
        source: OperationTryNewError,
    },
    #[error("operation id {0} is used by more than one operation")]
    DuplicateOperationId(OperationId),
}
