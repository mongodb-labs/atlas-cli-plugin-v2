use serde_json::Value;

use crate::cleanup::Fix;

const COMPONENT_NAMES: [&str; 2] = ["envelope", "pretty"];
const COMPONENT_REF_PREFIX: &str = "#/components/parameters/";

/// Removes the `envelope` and `pretty` query parameters from every operation.
///
/// Both are accepted by every endpoint, but neither belongs in a generated client:
/// - `envelope=true` wraps the response body in an `envelope` object, which none of the
///   response schemas in the spec describe. A client that sent it would get a body that
///   does not match the spec.
/// - `pretty=true` only changes the whitespace of the response body, which does not
///   make it to the client.
///
/// The Atlas Go SDK removes the same two parameters:
/// <https://github.com/mongodb/atlas-sdk-go/blob/c31d12a5df1cd364d910fe241802b9fa8549c9cf/tools/transformer/src/atlasTransformations.js#L90-L93>
///
/// ```yaml
/// parameters:                     parameters:
///   - $ref: '#/.../groupId'         - $ref: '#/.../groupId'
///   - $ref: '#/.../envelope'
///   - $ref: '#/.../pretty'
///
/// components:                     components:
///   parameters:                     parameters:
///     envelope: { ... }               groupId: { ... }
///     pretty: { ... }
///     groupId: { ... }
/// ```
///
/// It removes the `$ref`s to the two shared definitions in `components/parameters`, the
/// operations that declare the same query parameter inline, and then the definitions.
pub struct RemoveEnvelopeAndPrettyParameters;

impl Fix for RemoveEnvelopeAndPrettyParameters {
    fn name(&self) -> &'static str {
        "envelope and pretty parameters"
    }

    fn apply(&self, spec: &mut Value) {
        if let Some(Value::Object(paths)) = spec.get_mut("paths") {
            let operations = paths
                .values_mut()
                .filter_map(Value::as_object_mut)
                .flat_map(|path_item| path_item.values_mut());
            for operation in operations {
                if let Some(Value::Array(parameters)) = operation.get_mut("parameters") {
                    parameters.retain(|parameter| !is_removed(parameter));
                }
            }
        }
        if let Some(Value::Object(parameters)) = spec.pointer_mut("/components/parameters") {
            parameters.retain(|name, _| !COMPONENT_NAMES.contains(&name.as_str()));
        }
    }
}

fn is_removed(parameter: &Value) -> bool {
    let is_component_ref = parameter
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix(COMPONENT_REF_PREFIX))
        .is_some_and(|name| COMPONENT_NAMES.contains(&name));
    let is_inline_query_parameter = parameter.get("in").and_then(Value::as_str) == Some("query")
        && parameter
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| COMPONENT_NAMES.contains(&name));
    is_component_ref || is_inline_query_parameter
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn apply(mut spec: Value) -> Value {
        RemoveEnvelopeAndPrettyParameters.apply(&mut spec);
        spec
    }

    #[test]
    fn removes_the_refs_and_inline_parameters_from_every_operation_and_keeps_the_others() {
        let other = json!({"$ref": "#/components/parameters/groupId"});
        let other_inline = json!({"name": "envelope", "in": "header"});
        let spec = json!({"paths": {
            "/a": {
                "get": {"parameters": [
                    {"$ref": "#/components/parameters/envelope"}, other, other_inline,
                    {"name": "envelope", "in": "query", "schema": {"type": "boolean"}},
                    {"$ref": "#/components/parameters/pretty"},
                ]},
                "post": {"parameters": [{"$ref": "#/components/parameters/pretty"}]},
            },
            "/b": {"delete": {"parameters": [other]}},
        }});

        assert_eq!(
            apply(spec),
            json!({"paths": {
                "/a": {
                    "get": {"parameters": [other, other_inline]},
                    "post": {"parameters": []},
                },
                "/b": {"delete": {"parameters": [other]}},
            }})
        );
    }

    #[test]
    fn removes_the_definitions_and_keeps_the_other_parameters() {
        let spec = json!({"components": {"parameters": {
            "envelope": {"name": "envelope"},
            "pretty": {"name": "pretty"},
            "groupId": {"name": "groupId"},
        }}});

        assert_eq!(
            apply(spec),
            json!({"components": {"parameters": {"groupId": {"name": "groupId"}}}})
        );
    }

    #[test]
    fn leaves_a_spec_without_parameters_alone() {
        let spec = json!({"paths": {"/a": {"summary": "x", "get": {"responses": {}}}}});

        assert_eq!(apply(spec.clone()), spec);
    }
}
