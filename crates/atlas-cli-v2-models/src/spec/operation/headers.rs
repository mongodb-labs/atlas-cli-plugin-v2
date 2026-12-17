use std::collections::BTreeMap;

use openapiv3_resolve::{ResolvedParameter, Shared};
use serde::{Deserialize, Serialize};

use super::parameter::Parameter;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    pub parameters: BTreeMap<String, Parameter>,
}

impl Headers {
    /// Builds the headers from the operation's header parameters. Assumes
    /// `parameters` are all the parameters the operation declares, and that
    /// cookie parameters are already rejected by the caller.
    pub(super) fn try_new(
        _parameters: &[Shared<ResolvedParameter>],
    ) -> Result<Self, HeadersTryNewError> {
        todo!("header conversion is built in a later step")
    }
}

/// Why a resolved OpenAPI operation's parameters could not become [`Headers`].
#[derive(Debug, thiserror::Error)]
pub enum HeadersTryNewError {}
