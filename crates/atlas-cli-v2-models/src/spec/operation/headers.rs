use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::parameter::Parameter;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    pub parameters: BTreeMap<String, Parameter>,
}
