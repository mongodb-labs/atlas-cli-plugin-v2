use serde::{Deserialize, Serialize};

use crate::{http_verb::Verb, operation_id::OperationId};

mod path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub description: String,
    pub operation_id: OperationId,
    pub http_verb: Verb,
    pub path: ParameterizedPath,
    //pub headers: Headers,

    //pub versions: BTreeMap<Version, OperationVersion>,
}
