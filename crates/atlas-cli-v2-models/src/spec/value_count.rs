use serde::{Deserialize, Serialize};

/// How many values a flag or query parameter takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueCount {
    One,
    /// It can be repeated: `--tag a --tag b`.
    Many,
}
