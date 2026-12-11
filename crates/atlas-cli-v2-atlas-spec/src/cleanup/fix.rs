use serde_json::Value;

/// One cleanup step. A fix rewrites a single category of hard-to-parse
/// construct in the raw spec into a simpler, equivalent one.
pub trait Fix {
    /// Short name of the category this fix handles, used in logs and test output.
    fn name(&self) -> &'static str;

    /// Rewrites every occurrence of the category in the raw `spec`.
    fn apply(&self, spec: &mut Value);
}
