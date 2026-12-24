use std::collections::BTreeMap;

use atlas_cli_v2_models::versioned_mediatype::Version;
use nutype::nutype;

use super::OperationChild;

/// The API versions of an operation, at least one. The last one is the default.
#[nutype(
    validate(predicate = |versions| !versions.is_empty()),
    derive(Debug, Clone, PartialEq, AsRef)
)]
pub struct OperationVersions(BTreeMap<Version, OperationChild>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_operation_without_versions() {
        assert!(OperationVersions::try_new(BTreeMap::new()).is_err());
    }
}
