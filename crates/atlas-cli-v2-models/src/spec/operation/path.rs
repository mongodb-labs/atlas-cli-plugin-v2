use openapiv3_resolve::openapiv3::{self, OpenAPI};
use serde::{Deserialize, Serialize};

use crate::non_empty_string::NonEmptyString;

use super::parameter::{
    Parameter, ParameterTryNewError, QueryParameter, SingleParameterTryNewError,
};
use super::path_template::{Segment, Suffix, TemplateParseError, parse_template};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterizedPath {
    pub parts: Vec<Part>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suffix: Option<Suffix>,
    pub query_parameters: Vec<QueryParameter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Const(NonEmptyString),
    Parameter(Parameter),
}

impl ParameterizedPath {
    pub(super) fn try_new(
        path: &str,
        parameters: &[&openapiv3::Parameter],
        openapi: &OpenAPI,
    ) -> Result<Self, ParameterizedPathTryNewError> {
        let (template, suffix) = parse_template(path)?;
        let path_parameters = path_parameters(parameters, openapi)?;
        let parts = path_parts(template, &path_parameters)?;

        let query_parameters = query_parameters(parameters, openapi)?;

        Ok(Self {
            parts,
            suffix,
            query_parameters,
        })
    }
}

/// The declared path parameters, in declaration order.
fn path_parameters(
    parameters: &[&openapiv3::Parameter],
    openapi: &OpenAPI,
) -> Result<Vec<Parameter>, SingleParameterTryNewError> {
    parameters_of_kind(parameters, |parameter| match parameter {
        openapiv3::Parameter::Path { parameter_data, .. } => Some(parameter_data),
        openapiv3::Parameter::Query { .. }
        | openapiv3::Parameter::Header { .. }
        | openapiv3::Parameter::Cookie { .. } => None,
    })
    .map(|data| Parameter::try_new(data, openapi))
    .collect()
}

/// The declared query parameters, in declaration order.
fn query_parameters(
    parameters: &[&openapiv3::Parameter],
    openapi: &OpenAPI,
) -> Result<Vec<QueryParameter>, ParameterTryNewError> {
    parameters_of_kind(parameters, |parameter| match parameter {
        openapiv3::Parameter::Query { parameter_data, .. } => Some(parameter_data),
        openapiv3::Parameter::Path { .. }
        | openapiv3::Parameter::Header { .. }
        | openapiv3::Parameter::Cookie { .. } => None,
    })
    .map(|data| QueryParameter::try_new(data, openapi))
    .collect()
}

/// The data of every parameter the selector picks.
fn parameters_of_kind<'a>(
    parameters: &[&'a openapiv3::Parameter],
    select: impl Fn(&'a openapiv3::Parameter) -> Option<&'a openapiv3::ParameterData>,
) -> impl Iterator<Item = &'a openapiv3::ParameterData> {
    parameters
        .iter()
        .filter_map(move |&parameter| select(parameter))
}

/// Fills the template with the declared path parameters, one placeholder at a
/// time.
fn path_parts(
    template: Vec<Segment>,
    path_parameters: &[Parameter],
) -> Result<Vec<Part>, ParameterizedPathTryNewError> {
    let mut parts = Vec::new();
    let mut placeholder_names = Vec::new();
    for segment in template {
        match segment {
            Segment::Const(text) => parts.push(Part::Const(text)),
            Segment::Placeholder(name) => {
                let parameter = path_parameters
                    .iter()
                    .find(|parameter| parameter.name == name)
                    .ok_or_else(|| {
                        ParameterizedPathTryNewError::UndeclaredPathParameter(
                            name.as_ref().to_owned(),
                        )
                    })?;
                placeholder_names.push(name);
                parts.push(Part::Parameter(parameter.clone()));
            }
        }
    }

    reject_unused_path_parameters(path_parameters, &placeholder_names)?;

    Ok(parts)
}

fn reject_unused_path_parameters(
    path_parameters: &[Parameter],
    placeholder_names: &[NonEmptyString],
) -> Result<(), ParameterizedPathTryNewError> {
    if let Some(parameter) = path_parameters
        .iter()
        .find(|parameter| !placeholder_names.contains(&parameter.name))
    {
        return Err(ParameterizedPathTryNewError::UnusedPathParameter(
            parameter.name.as_ref().to_owned(),
        ));
    }
    Ok(())
}

/// Why a resolved OpenAPI path could not become a [`ParameterizedPath`].
#[derive(Debug, thiserror::Error)]
pub enum ParameterizedPathTryNewError {
    #[error(transparent)]
    InvalidTemplate(#[from] TemplateParseError),
    #[error("path template names parameter `{0}`, which the operation does not declare")]
    UndeclaredPathParameter(String),
    #[error("path parameter `{0}` is declared but the path template does not use it")]
    UnusedPathParameter(String),
    #[error(transparent)]
    InvalidPathParameter(#[from] SingleParameterTryNewError),
    #[error(transparent)]
    InvalidQueryParameter(#[from] ParameterTryNewError),
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::ResolvedOpenAPI;
    use openapiv3_resolve::openapiv3::OpenAPI;

    use super::*;
    use crate::spec::operation::resolve_parameters;
    use crate::test_support::non_empty;

    fn parameterized_path(
        fixture: &str,
    ) -> Result<ParameterizedPath, ParameterizedPathTryNewError> {
        let path = format!(
            "{}/src/spec/operation/fixtures/{fixture}.yaml",
            env!("CARGO_MANIFEST_DIR")
        );
        let yaml = std::fs::read_to_string(path).unwrap();
        let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();
        let resolved = ResolvedOpenAPI::try_from(&openapi).unwrap();

        let (path, _) = resolved.paths().paths.iter().next().unwrap();
        let source_item = openapi.paths.paths.values().next().unwrap();
        let (_, source) = source_item.as_item().unwrap().iter().next().unwrap();
        let parameters = resolve_parameters(source, &openapi).unwrap();
        ParameterizedPath::try_new(path, &parameters, &openapi)
    }

    #[test]
    fn builds_parts_and_query_parameters() {
        insta::assert_json_snapshot!(parameterized_path("path_groups_clusters").unwrap());
    }

    #[test]
    fn builds_the_action_of_the_last_parameter_segment() {
        insta::assert_json_snapshot!(parameterized_path("path_action_parameter").unwrap());
    }

    #[test]
    fn builds_the_action_of_the_last_const_segment() {
        let path = parameterized_path("path_action_const").unwrap();

        assert_eq!(
            path.parts,
            [
                Part::Const(non_empty("api")),
                Part::Const(non_empty("atlas")),
                Part::Const(non_empty("v2")),
                Part::Const(non_empty("ready")),
            ]
        );
        assert_eq!(path.suffix, Some(Suffix::Action(non_empty("export"))));
    }

    #[test]
    fn builds_the_extension_of_the_last_parameter_segment() {
        insta::assert_json_snapshot!(parameterized_path("path_extension_parameter").unwrap());
    }

    #[test]
    fn rejects_a_placeholder_without_a_declared_path_parameter() {
        assert!(matches!(
            parameterized_path("path_undeclared_parameter"),
            Err(ParameterizedPathTryNewError::UndeclaredPathParameter(name)) if name == "groupId"
        ));
    }

    #[test]
    fn rejects_a_declared_path_parameter_the_template_does_not_use() {
        assert!(matches!(
            parameterized_path("path_unused_parameter"),
            Err(ParameterizedPathTryNewError::UnusedPathParameter(name)) if name == "groupId"
        ));
    }

    #[test]
    fn rejects_a_path_parameter_without_a_description() {
        assert!(matches!(
            parameterized_path("path_parameter_without_description"),
            Err(ParameterizedPathTryNewError::InvalidPathParameter(
                SingleParameterTryNewError::Invalid(ParameterTryNewError::MissingDescription)
            ))
        ));
    }

    #[test]
    fn rejects_a_template_where_a_placeholder_spans_only_part_of_a_segment() {
        assert!(matches!(
            parameterized_path("path_partial_segment"),
            Err(ParameterizedPathTryNewError::InvalidTemplate(
                TemplateParseError::PartialSegment(_)
            ))
        ));
    }
}
