use nutype::nutype;

/// A full 40-character git commit SHA, stored lowercase.
#[nutype(
    sanitize(trim, lowercase),
    validate(with = validate_git_sha, error = GitShaError),
    derive(Debug, Clone, PartialEq, Eq, Hash, Display, AsRef, TryFrom, FromStr, Serialize, Deserialize)
)]
pub struct GitSha(String);

fn validate_git_sha(sha: &str) -> Result<(), GitShaError> {
    if sha.len() != 40 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(GitShaError);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("git sha must be 40 hexadecimal characters")]
pub struct GitShaError;

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "d702ab1a2b3c4d5e6f708192a3b4c5d6e7f80912";

    #[test]
    fn git_sha_accepts_full_sha_and_normalizes() {
        let sha = GitSha::try_new(format!("  {}  ", SHA.to_uppercase())).unwrap();
        assert_eq!(sha.as_ref(), SHA);
    }

    #[test]
    fn git_sha_rejects_invalid() {
        for input in [
            "",
            "d702ab1",
            &SHA[..39],
            &format!("{SHA}0"),
            &SHA.replace('d', "g"),
        ] {
            assert_eq!(GitSha::try_new(input), Err(GitShaError), "{input}");
        }
    }
}
