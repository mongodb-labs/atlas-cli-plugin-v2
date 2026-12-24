use serde::{Deserialize, Serialize};

use crate::non_empty_string::NonEmptyString;

/// The suffix of the last segment of a path: an action after `:`, or a file
/// extension after `.`, as in `chartsDashboards/{dashboardId}:export` or
/// `logs/{logName}.gz`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Suffix {
    Action(NonEmptyString),
    Extension(NonEmptyString),
}

/// One segment of the OpenAPI path template: literal text, or a `{name}`
/// placeholder spanning the whole segment.
#[derive(Debug, PartialEq)]
pub(super) enum Segment {
    Const(NonEmptyString),
    Placeholder(NonEmptyString),
}

/// Splits the path template into its segments. This only parses; matching the
/// placeholders against the declared parameters happens in `path_parts` of the path.
/// The last segment may carry an action or an extension suffix.
pub(super) fn parse_template(
    path: &str,
) -> Result<(Vec<Segment>, Option<Suffix>), TemplateParseError> {
    let path = path.strip_prefix('/').unwrap_or(path);
    let (mut segments, last) = match path.rsplit_once('/') {
        Some((head, last)) => (
            head.split('/')
                .map(parse_segment)
                .collect::<Result<Vec<_>, _>>()?,
            last,
        ),
        None => (Vec::new(), path),
    };
    let (segment, suffix) = parse_last_segment(last)?;
    segments.push(segment);
    Ok((segments, suffix))
}

/// Parses the last segment, which may carry an action after the first `:` or
/// an extension after the first `.` following a whole `{name}` placeholder,
/// as in `{logName}.tar.gz`. Any other `:` or `.` is literal text.
fn parse_last_segment(segment: &str) -> Result<(Segment, Option<Suffix>), TemplateParseError> {
    if let Some((path, action)) = segment.split_once(':') {
        let Ok(action) = NonEmptyString::try_new(action.to_owned()) else {
            return Err(TemplateParseError::EmptyAction(segment.to_owned()));
        };
        return Ok((parse_segment(path)?, Some(Suffix::Action(action))));
    }
    if let Some((path, extension)) = segment.split_once('.')
        && placeholder_name(path).is_some()
    {
        let Ok(extension) = NonEmptyString::try_new(extension.to_owned()) else {
            return Err(TemplateParseError::EmptyExtension(segment.to_owned()));
        };
        return Ok((parse_segment(path)?, Some(Suffix::Extension(extension))));
    }
    Ok((parse_segment(segment)?, None))
}

/// The name of a `{name}` placeholder spanning the whole segment.
fn placeholder_name(segment: &str) -> Option<&str> {
    let name = segment.strip_prefix('{')?.strip_suffix('}')?;
    (!name.contains(['{', '}'])).then_some(name)
}

fn parse_segment(segment: &str) -> Result<Segment, TemplateParseError> {
    if let Some(name) = placeholder_name(segment) {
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
    #[error("path template segment `{0}` has an empty action")]
    EmptyAction(String),
    #[error("path template segment `{0}` has an empty extension")]
    EmptyExtension(String),
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::test_support::non_empty;

    #[test]
    fn splits_a_path_into_const_and_placeholder_segments() {
        let (segments, suffix) = parse_template("/api/atlas/v2/groups/{groupId}/clusters").unwrap();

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
        assert_eq!(suffix, None);
    }

    #[test]
    fn parses_a_path_of_only_placeholders() {
        let (segments, suffix) = parse_template("/{groupId}/{clusterName}").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Placeholder(non_empty("groupId")),
                Segment::Placeholder(non_empty("clusterName")),
            ]
        );
        assert_eq!(suffix, None);
    }

    #[test]
    fn parses_a_const_only_path() {
        let (segments, suffix) = parse_template("/api/atlas/v2/ready").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("api")),
                Segment::Const(non_empty("atlas")),
                Segment::Const(non_empty("v2")),
                Segment::Const(non_empty("ready")),
            ]
        );
        assert_eq!(suffix, None);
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

    #[test]
    fn parses_an_action_after_a_placeholder() {
        let (segments, suffix) =
            parse_template("/api/atlas/v2/chartsDashboards/{dashboardId}:export").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("api")),
                Segment::Const(non_empty("atlas")),
                Segment::Const(non_empty("v2")),
                Segment::Const(non_empty("chartsDashboards")),
                Segment::Placeholder(non_empty("dashboardId")),
            ]
        );
        assert_eq!(suffix, Some(Suffix::Action(non_empty("export"))));
    }

    #[test]
    fn parses_an_action_after_a_const() {
        let (segments, suffix) = parse_template("/api/atlas/v2/ready:export").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("api")),
                Segment::Const(non_empty("atlas")),
                Segment::Const(non_empty("v2")),
                Segment::Const(non_empty("ready")),
            ]
        );
        assert_eq!(suffix, Some(Suffix::Action(non_empty("export"))));
    }

    #[test]
    fn parses_an_extension_after_a_placeholder() {
        let (segments, suffix) = parse_template("/logs/{logName}.gz").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("logs")),
                Segment::Placeholder(non_empty("logName")),
            ]
        );
        assert_eq!(suffix, Some(Suffix::Extension(non_empty("gz"))));
    }

    #[test]
    fn parses_a_multi_part_extension_after_a_placeholder() {
        let (segments, suffix) = parse_template("/logs/{logName}.tar.gz").unwrap();

        assert_eq!(
            segments,
            [
                Segment::Const(non_empty("logs")),
                Segment::Placeholder(non_empty("logName")),
            ]
        );
        assert_eq!(suffix, Some(Suffix::Extension(non_empty("tar.gz"))));
    }

    #[rstest]
    #[case("/swagger.json")]
    #[case("/v1.0/groups")]
    fn keeps_a_dotted_const_whole(#[case] path: &str) {
        let (_, suffix) = parse_template(path).unwrap();

        assert_eq!(suffix, None);
    }

    #[test]
    fn rejects_an_empty_action() {
        assert!(matches!(
            parse_template("/groups/{groupId}:"),
            Err(TemplateParseError::EmptyAction(_))
        ));
    }

    #[test]
    fn rejects_an_empty_extension() {
        assert!(matches!(
            parse_template("/logs/{logName}."),
            Err(TemplateParseError::EmptyExtension(_))
        ));
    }

    #[rstest]
    #[case("/{logName}.gz:export")]
    #[case("/groups/:export")]
    fn rejects_a_suffix_that_is_not_a_whole_placeholder_or_action(#[case] path: &str) {
        assert!(matches!(
            parse_template(path),
            Err(TemplateParseError::PartialSegment(_)) | Err(TemplateParseError::EmptySegment)
        ));
    }
}
