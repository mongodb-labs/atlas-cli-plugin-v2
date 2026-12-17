use openapiv3_resolve::{ResolvedParameter, ResolvedParameterData, Shared};
use serde::{Deserialize, Serialize};

use crate::non_empty_string::NonEmptyString;

use super::parameter::{Parameter, ParameterTryFromError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterizedPath {
    pub parts: Vec<Part>,
    pub query_parameters: Vec<Parameter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Const(NonEmptyString),
    Parameter(Parameter),
}

impl ParameterizedPath {
    pub(super) fn try_new(
        path: &str,
        parameters: &[Shared<ResolvedParameter>],
    ) -> Result<Self, ParameterizedPathTryNewError> {
        let template = parse_template(path)?;
        let path_parameters = path_parameters(parameters)?;
        let parts = path_parts(template, &path_parameters)?;

        let query_parameters = query_parameters(parameters)?;

        Ok(Self {
            parts,
            query_parameters,
        })
    }
}

/// The declared path parameters, in declaration order.
fn path_parameters(
    parameters: &[Shared<ResolvedParameter>],
) -> Result<Vec<Parameter>, ParameterTryFromError> {
    parameters_of_kind(parameters, |parameter| match parameter {
        ResolvedParameter::Path { parameter_data, .. } => Some(parameter_data),
        ResolvedParameter::Query { .. }
        | ResolvedParameter::Header { .. }
        | ResolvedParameter::Cookie { .. } => None,
    })
}

/// The declared query parameters, in declaration order.
fn query_parameters(
    parameters: &[Shared<ResolvedParameter>],
) -> Result<Vec<Parameter>, ParameterTryFromError> {
    parameters_of_kind(parameters, |parameter| match parameter {
        ResolvedParameter::Query { parameter_data, .. } => Some(parameter_data),
        ResolvedParameter::Path { .. }
        | ResolvedParameter::Header { .. }
        | ResolvedParameter::Cookie { .. } => None,
    })
}

/// Converts every parameter the selector picks, keeping the first conversion
/// failure.
fn parameters_of_kind(
    parameters: &[Shared<ResolvedParameter>],
    select: impl Fn(&ResolvedParameter) -> Option<&ResolvedParameterData>,
) -> Result<Vec<Parameter>, ParameterTryFromError> {
    parameters
        .iter()
        .filter_map(|parameter| select(parameter).map(Parameter::try_from))
        .collect()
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

/// One segment of the OpenAPI path template: literal text, or a `{name}`
/// placeholder spanning the whole segment.
#[derive(Debug, PartialEq)]
enum Segment {
    Const(NonEmptyString),
    Placeholder(NonEmptyString),
}

/// Splits the path template into its segments. This only parses; matching the
/// placeholders against the declared parameters happens in [`path_parts`].
fn parse_template(path: &str) -> Result<Vec<Segment>, TemplateParseError> {
    let mut segments = Vec::new();
    for segment in path.strip_prefix('/').unwrap_or(path).split('/') {
        segments.push(parse_segment(segment)?);
    }
    Ok(segments)
}

fn parse_segment(segment: &str) -> Result<Segment, TemplateParseError> {
    if let Some(name) = segment
        .strip_prefix('{')
        .and_then(|name| name.strip_suffix('}'))
        && !name.contains('{')
        && !name.contains('}')
    {
        let Ok(name) = NonEmptyString::try_new(name.to_owned()) else {
            return Err(TemplateParseError::EmptyPlaceholder);
        };
        return Ok(Segment::Placeholder(name));
    }

    let open = segment.matches('{').count();
    let close = segment.matches('}').count();
    if open != close {
        return Err(TemplateParseError::UnbalancedBraces(segment.to_owned()));
    }
    if open > 0 {
        return Err(TemplateParseError::PartialSegment(segment.to_owned()));
    }
    let Ok(text) = NonEmptyString::try_new(segment.to_owned()) else {
        return Err(TemplateParseError::EmptySegment);
    };
    Ok(Segment::Const(text))
}

/// Why an OpenAPI path template does not parse.
#[derive(Debug, thiserror::Error)]
pub enum TemplateParseError {
    #[error("path template has an empty segment")]
    EmptySegment,
    #[error("path template segment `{0}` has unbalanced braces")]
    UnbalancedBraces(String),
    #[error("path template has an empty placeholder `{{}}`")]
    EmptyPlaceholder,
    #[error("path template segment `{0}` mixes literal text with a placeholder")]
    PartialSegment(String),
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
    InvalidParameter(#[from] ParameterTryFromError),
}

#[cfg(test)]
mod tests {
    use openapiv3_resolve::ResolvedOpenAPI;
    use openapiv3_resolve::openapiv3::OpenAPI;
    use rstest::rstest;

    use super::*;

    fn non_empty(name: &str) -> NonEmptyString {
        NonEmptyString::try_new(name.to_owned()).unwrap()
    }

    #[test]
    fn splits_a_path_into_const_and_placeholder_segments() {
        let segments = parse_template("/api/atlas/v2/groups/{groupId}/clusters").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("api")),
                Segment::Const(non_empty("atlas")),
                Segment::Const(non_empty("v2")),
                Segment::Const(non_empty("groups")),
                Segment::Placeholder(non_empty("groupId")),
                Segment::Const(non_empty("clusters")),
            ]
        );
    }

    #[test]
    fn parses_a_path_of_only_placeholders() {
        let segments = parse_template("/{groupId}/{clusterName}").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Placeholder(non_empty("groupId")),
                Segment::Placeholder(non_empty("clusterName")),
            ]
        );
    }

    #[test]
    fn parses_a_const_only_path() {
        let segments = parse_template("/api/atlas/v2/ready").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("api")),
                Segment::Const(non_empty("atlas")),
                Segment::Const(non_empty("v2")),
                Segment::Const(non_empty("ready")),
            ]
        );
    }

    #[rstest]
    #[case("")]
    #[case("/")]
    #[case("/api//clusters")]
    #[case("/api/clusters/")]
    fn rejects_an_empty_segment(#[case] path: &str) {
        assert!(matches!(
            parse_template(path),
            Err(TemplateParseError::EmptySegment)
        ));
    }

    #[rstest]
    #[case("/{groupId")]
    #[case("/groupId}")]
    #[case("/{group{Id}")]
    #[case("/{group}Id}")]
    fn rejects_unbalanced_braces(#[case] path: &str) {
        assert!(matches!(
            parse_template(path),
            Err(TemplateParseError::UnbalancedBraces(_))
        ));
    }

    #[test]
    fn rejects_an_empty_placeholder() {
        assert!(matches!(
            parse_template("/groups/{}"),
            Err(TemplateParseError::EmptyPlaceholder)
        ));
    }

    #[rstest]
    #[case("/groups/x{groupId}")]
    #[case("/groups/{groupId}x")]
    #[case("/groups/x{groupId}y")]
    #[case("/groups/{a}{b}")]
    fn rejects_a_partial_segment(#[case] path: &str) {
        assert!(matches!(
            parse_template(path),
            Err(TemplateParseError::PartialSegment(_))
        ));
    }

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

        let (path, item) = resolved.paths().paths.iter().next().unwrap();
        let (_, operation) = item.iter().next().unwrap();
        ParameterizedPath::try_new(path, &operation.parameters)
    }

    #[test]
    fn builds_parts_and_query_parameters() {
        insta::assert_json_snapshot!(parameterized_path("path_groups_clusters").unwrap());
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
            Err(ParameterizedPathTryNewError::InvalidParameter(
                ParameterTryFromError::MissingDescription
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
