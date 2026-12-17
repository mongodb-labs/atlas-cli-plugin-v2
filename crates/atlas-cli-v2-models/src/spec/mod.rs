use std::{collections::BTreeMap, str::FromStr};

use crate::git_sha::{GitSha, GitShaError};
use crate::http_verb::{Verb, VerbParseError};
use crate::operation_id::OperationId;
use openapiv3_resolve::ResolvedOpenAPI;
use operation::{Operation, OperationTryNewError};

use serde::{Deserialize, Serialize};
use thiserror::Error;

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

/// The `info` extension that holds the commit of the spec repository.
const XGEN_SHA_EXTENSION: &str = "x-xgen-sha";

impl TryFrom<&ResolvedOpenAPI> for Spec {
    type Error = SpecTryFromError;

    fn try_from(openapi: &ResolvedOpenAPI) -> Result<Self, Self::Error> {
        let xgen_sha = xgen_sha(openapi)?;

        let mut operations = BTreeMap::new();
        for (path, item) in &openapi.paths().paths {
            for (verb, operation) in item.iter() {
                let http_verb = Verb::from_str(verb)?;
                let operation =
                    Operation::try_new(path, http_verb, operation).map_err(|source| {
                        SpecTryFromError::Operation {
                            path: path.clone(),
                            verb: http_verb,
                            source,
                        }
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

/// Why a resolved OpenAPI document could not become a [`Spec`].
#[derive(Debug, Error)]
pub enum SpecTryFromError {
    #[error("`info.{XGEN_SHA_EXTENSION}` is missing")]
    MissingXgenSha,
    #[error("`info.{XGEN_SHA_EXTENSION}` is not a string")]
    XgenShaNotAString,
    #[error("`info.{XGEN_SHA_EXTENSION}` is not a valid git sha")]
    InvalidXgenSha(#[source] GitShaError),
    #[error(transparent)]
    UnsupportedVerb(#[from] VerbParseError),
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
