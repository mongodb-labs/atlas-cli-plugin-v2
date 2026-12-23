/// How many values a flag takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueCount {
    One,
    /// The flag can be repeated: `--tag a --tag b`.
    Many,
}
