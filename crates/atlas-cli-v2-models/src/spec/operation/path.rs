use openapiv3_resolve::{ResolvedParameter, Shared};
use serde::{Deserialize, Serialize};

use super::parameter::Parameter;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterizedPath {
    pub parts: Vec<Part>,
    pub query_parameters: Vec<Parameter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Const(String),
    Parameter(Parameter),
}

impl ParameterizedPath {
    /// Builds the path from the OpenAPI path template, e.g.
    /// `/api/atlas/v2/groups/{groupId}/clusters`, and every parameter the
    /// operation declares. Assumes the path parameters the template names are
    /// declared in `parameters`, and that cookie parameters are already
    /// rejected by the caller.
    pub(super) fn try_new(
        _path: &str,
        _parameters: &[Shared<ResolvedParameter>],
    ) -> Result<Self, ParameterizedPathTryNewError> {
        todo!("path conversion is built in a later step")
    }
}

/// Why a resolved OpenAPI path could not become a [`ParameterizedPath`].
#[derive(Debug, thiserror::Error)]
pub enum ParameterizedPathTryNewError {}
