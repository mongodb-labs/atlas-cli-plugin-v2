use std::collections::BTreeSet;

use atlas_cli_v2_models::hierarchy::Hierarchy;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::Spec;

use crate::config::Config;
use crate::operation_ids::GetOperationIds;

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
pub(super) fn check_operation_coverage(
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

    fail_if_any(
        listed_more_than_once.iter(),
        ValidationError::ListedMoreThanOnce,
    )?;
    fail_if_any(
        in_hierarchy.difference(&in_spec),
        ValidationError::UnknownInHierarchy,
    )?;
    fail_if_any(
        excluded.difference(&in_spec),
        ValidationError::UnknownExclusions,
    )?;
    fail_if_any(
        excluded.intersection(&in_hierarchy),
        ValidationError::ExcludedButListed,
    )?;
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
