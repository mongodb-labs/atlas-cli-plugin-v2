use heck::ToKebabCase;
use nutype::nutype;

/// How a command is spelled, in kebab case: `sql-interface`.
///
/// Only ASCII kebab case is accepted, so that every command is spelled the same
/// way. `help` is rejected, because clap adds that subcommand itself.
#[nutype(
    validate(predicate = is_command_name),
    derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display, AsRef, FromStr)
)]
pub struct CommandName(String);

impl CommandName {
    /// Spells a hierarchy name the way the CLI spells commands: `Cloud Backups`
    /// becomes `cloud-backups`.
    pub(crate) fn from_hierarchy_name(name: &str) -> Result<Self, CommandNameError> {
        Self::try_new(name.to_kebab_case())
    }
}

fn is_command_name(name: &str) -> bool {
    !name.is_empty() && name.is_ascii() && name != "help" && name.to_kebab_case() == name
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("Cloud Backups", "cloud-backups")]
    #[case("MongoDBEmployeeAccess", "mongo-db-employee-access")]
    #[case("restartPrimaries", "restart-primaries")]
    fn turns_a_hierarchy_name_into_kebab_case(#[case] input: &str, #[case] expected: &str) {
        assert_eq!(
            CommandName::from_hierarchy_name(input),
            Ok(expected.parse().unwrap())
        );
    }

    #[rstest]
    #[case("clusters")]
    #[case("sql-interface")]
    #[case("x509")]
    fn accepts_kebab_case(#[case] name: &str) {
        assert!(name.parse::<CommandName>().is_ok());
    }

    #[rstest]
    #[case("")]
    #[case("help")]
    #[case("Clusters")]
    #[case("sql interface")]
    #[case("-read")]
    #[case("read-")]
    #[case("a--b")]
    fn rejects_anything_else(#[case] name: &str) {
        assert!(name.parse::<CommandName>().is_err());
    }
}
