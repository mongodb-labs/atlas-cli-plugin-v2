use nutype::nutype;

/// The name a command is typed as, in kebab case: `sql-interface`.
///
/// `help` is rejected, because clap adds that subcommand itself.
#[nutype(
    validate(predicate = is_command_name),
    derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Display, AsRef, FromStr)
)]
pub struct CommandName(String);

fn is_command_name(name: &str) -> bool {
    name != "help"
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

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
