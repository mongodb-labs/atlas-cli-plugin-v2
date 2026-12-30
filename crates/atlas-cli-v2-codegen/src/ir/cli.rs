use std::collections::BTreeMap;

use atlas_cli_v2_models::git_sha::GitSha;
use atlas_cli_v2_models::hierarchy::Hierarchy;
use atlas_cli_v2_models::spec::Spec;

use super::coverage::check_operation_coverage;
use super::{CommandName, Group, GroupFromHierarchyError, ValidationError};
use crate::config::Config;
use crate::from_hierarchy::{CommandsError, commands};

/// The whole generated CLI tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Cli {
    /// The commit of the spec repository the CLI is generated from, shown by
    /// `--version`.
    pub spec_sha: GitSha,
    pub groups: BTreeMap<CommandName, Group>,
}

impl Cli {
    /// Builds the CLI that `hierarchy` describes. Every operation of `spec`
    /// has to be either in the hierarchy or excluded by `config`.
    pub fn try_new(spec: &Spec, hierarchy: &Hierarchy, config: &Config) -> Result<Self, CliError> {
        check_operation_coverage(spec, hierarchy, config)?;
        let groups = commands(spec, hierarchy.groups()).map_err(CliError::Group)?;
        Ok(Self {
            spec_sha: spec.xgen_sha.clone(),
            groups,
        })
    }
}

/// Why a [`Cli`] could not be built.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CliError {
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    #[error("invalid group")]
    Group(#[source] CommandsError<GroupFromHierarchyError>),
}

#[cfg(test)]
mod tests {
    use atlas_cli_v2_models::operation_id::OperationId;
    use rstest::rstest;

    use super::*;
    use crate::test_support::{spec, yaml};

    /// Lists every operation of the test spec but `getSystemStatus`.
    const HIERARCHY: &str = include_str!("../../tests/fixtures/hierarchy.yaml");

    fn ids(ids: &[&str]) -> Vec<OperationId> {
        ids.iter().map(|id| id.parse().unwrap()).collect()
    }

    #[rstest]
    #[case::uncovered(
        HIERARCHY,
        &[],
        ValidationError::Uncovered(ids(&["getSystemStatus"]))
    )]
    #[case::unknown_exclusion(
        HIERARCHY,
        &["getSystemStatus", "getGroupMissing"],
        ValidationError::UnknownExclusions(ids(&["getGroupMissing"]))
    )]
    #[case::excluded_but_listed(
        HIERARCHY,
        &["getSystemStatus", "getGroupCluster"],
        ValidationError::ExcludedButListed(ids(&["getGroupCluster"]))
    )]
    #[case::unknown_in_hierarchy(
        "groups: { A: { entities: { B: { crud: { read: getGroupMissing } } } } }",
        &[],
        ValidationError::UnknownInHierarchy(ids(&["getGroupMissing"]))
    )]
    #[case::listed_more_than_once(
        "groups:
          A: { entities: { B: { crud: { read: getGroupCluster } } } }
          C: { entities: { D: { actions: { get: getGroupCluster } } } }",
        &[],
        ValidationError::ListedMoreThanOnce(ids(&["getGroupCluster"]))
    )]
    fn rejects_a_mismatch(
        #[case] hierarchy: &str,
        #[case] excluded: &[&str],
        #[case] expected: ValidationError,
    ) {
        let config = Config {
            excluded_operation_ids: ids(excluded).into_iter().collect(),
        };

        let result = Cli::try_new(&spec(), &yaml(hierarchy), &config);

        assert_eq!(result, Err(CliError::Invalid(expected)));
    }
}
