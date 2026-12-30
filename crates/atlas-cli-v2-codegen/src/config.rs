use std::collections::BTreeSet;

use atlas_cli_v2_models::operation_id::OperationId;

/// The choices that neither the spec nor the hierarchy make.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Operations of the spec that deliberately get no command.
    pub excluded_operation_ids: BTreeSet<OperationId>,
}
