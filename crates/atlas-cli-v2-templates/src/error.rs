/// An error produced while rendering a built-in template.
#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    /// Nickel evaluation failed for the named template.
    #[error("failed to evaluate Nickel template `{template}`: {message}")]
    Evaluation {
        /// Template source path used in diagnostics.
        template: String,
        /// Nickel evaluation diagnostic.
        message: String,
    },
    /// Input or output could not be converted to or from JSON.
    #[error("failed to convert template data for `{template}`: {message}")]
    Json {
        /// Template source path used in diagnostics.
        template: String,
        /// JSON conversion diagnostic.
        message: String,
    },
}
