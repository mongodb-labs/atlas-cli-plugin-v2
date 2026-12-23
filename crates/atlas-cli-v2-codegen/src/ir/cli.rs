use std::collections::{BTreeMap, BTreeSet};

use atlas_cli_v2_models::git_sha::GitSha;
use atlas_cli_v2_models::hierarchy::Hierarchy;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::Spec;

use super::{CommandName, Group, GroupFromHierarchyError};
use crate::config::Config;
use crate::from_hierarchy::{CommandsError, commands};
use crate::operation_ids::GetOperationIds;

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

/// Why the hierarchy and the exclusions do not match the spec.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    /// An operation gets one command. A second entry is most likely a
    /// copy-paste mistake that stands where another operation belongs.
    #[error("operations that are in the hierarchy more than once: {}", join(.0))]
    ListedMoreThanOnce(Vec<OperationId>),
    /// There is no request to build the command from. The ID has a typo, or
    /// the spec renamed or removed the operation.
    #[error("operations in the hierarchy that are not in the spec: {}", join(.0))]
    UnknownInHierarchy(Vec<OperationId>),
    /// The exclusion does nothing. Left in place, a typo or a renamed
    /// operation would go unnoticed.
    #[error("excluded operations that are not in the spec: {}", join(.0))]
    UnknownExclusions(Vec<OperationId>),
    /// The two contradict each other on whether the operation gets a command.
    #[error("excluded operations that are also in the hierarchy: {}", join(.0))]
    ExcludedButListed(Vec<OperationId>),
    /// Without this, an operation that is new in the spec would silently be
    /// missing from the CLI. Leaving one out has to be an explicit exclusion.
    #[error("operations that are neither in the hierarchy nor excluded: {}", join(.0))]
    Uncovered(Vec<OperationId>),
}

/// Checks that every operation of the spec is either in the hierarchy, once,
/// or excluded, and that neither names an operation the spec does not have.
///
/// The first kind of mismatch is reported, with all the operations that have it.
fn check_operation_coverage(
    spec: &Spec,
    hierarchy: &Hierarchy,
    config: &Config,
) -> Result<(), ValidationError> {
    let mut in_hierarchy = BTreeSet::new();
    let listed_more_than_once: BTreeSet<_> = hierarchy
        .operation_ids()
        // `insert` returns false for an ID that was seen before.
        .filter(|id| !in_hierarchy.insert(*id))
        .collect();
    let excluded: BTreeSet<_> = config.excluded_operation_ids.iter().collect();
    let in_spec: BTreeSet<_> = spec.operations.keys().collect();

    // Fail when an operation ID is in the hierarchy more than once.
    fail_if_any(
        listed_more_than_once.iter(),
        ValidationError::ListedMoreThanOnce,
    )?;
    // Fail when the hierarchy has an operation ID that is not in the spec.
    fail_if_any(
        in_hierarchy.difference(&in_spec),
        ValidationError::UnknownInHierarchy,
    )?;
    // Fail when an excluded operation ID is not in the spec.
    fail_if_any(
        excluded.difference(&in_spec),
        ValidationError::UnknownExclusions,
    )?;
    // Fail when an operation ID is both excluded and in the hierarchy.
    fail_if_any(
        excluded.intersection(&in_hierarchy),
        ValidationError::ExcludedButListed,
    )?;
    // Fail when an operation of the spec is neither in the hierarchy nor
    // excluded.
    fail_if_any(
        in_spec
            .difference(&in_hierarchy)
            .filter(|id| !excluded.contains(*id)),
        ValidationError::Uncovered,
    )
}

/// Returns `error` with the offending IDs, or `Ok` if there are none.
fn fail_if_any<'a>(
    offending: impl Iterator<Item = &'a &'a OperationId>,
    error: fn(Vec<OperationId>) -> ValidationError,
) -> Result<(), ValidationError> {
    let offending: Vec<_> = offending.map(|id| (*id).clone()).collect();
    if offending.is_empty() {
        Ok(())
    } else {
        Err(error(offending))
    }
}

fn join(ids: &[OperationId]) -> String {
    let ids: Vec<_> = ids.iter().map(ToString::to_string).collect();
    ids.join(", ")
}

#[cfg(test)]
mod tests {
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
