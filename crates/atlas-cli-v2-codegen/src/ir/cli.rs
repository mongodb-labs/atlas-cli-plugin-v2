use std::collections::BTreeMap;

use atlas_cli_v2_models::git_sha::GitSha;

use super::{CommandName, Group};

/// The whole generated CLI tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Cli {
    /// The commit of the spec repository the CLI is generated from, shown by
    /// `--version`.
    pub spec_sha: GitSha,
    pub groups: BTreeMap<CommandName, Group>,
}
