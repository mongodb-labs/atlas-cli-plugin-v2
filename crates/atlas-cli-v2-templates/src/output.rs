use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The three request components produced by a template.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TemplateOutput {
    /// Values substituted into the operation's URL path.
    pub url_parameters: Map<String, Value>,
    /// Values encoded into the operation's query string.
    pub query_parameters: Map<String, Value>,
    /// The JSON request body.
    pub request: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_output_defaults_to_three_empty_maps() {
        let output = TemplateOutput::default();
        assert!(output.url_parameters.is_empty());
        assert!(output.query_parameters.is_empty());
        assert!(output.request.is_empty());
    }
}
