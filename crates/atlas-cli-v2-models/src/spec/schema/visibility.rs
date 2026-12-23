//! Removes the properties that cannot be used in one direction.
//!
//! OpenAPI describes a request and a response with one component. A `readOnly`
//! property is only set by the server, so a request does not have it. A
//! `writeOnly` property is only sent by the client, so a response does not have
//! it. A removed property also leaves the `required` lists.
//!
//! Before:
//!
//! ```yaml
//! required: [id, name, password]
//! properties:
//!   id: { type: string, readOnly: true }
//!   name: { type: string }
//!   password: { type: string, writeOnly: true }
//! ```
//!
//! After, for a request:
//!
//! ```yaml
//! required: [name, password]
//! properties:
//!   name: { type: string }
//!   password: { type: string, writeOnly: true }
//! ```
//!
//! After, for a response:
//!
//! ```yaml
//! required: [id, name]
//! properties:
//!   id: { type: string, readOnly: true }
//!   name: { type: string }
//! ```

use std::collections::BTreeSet;

use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde_json::{Map, Value};

use super::bundle::definition_name;

/// Who sends the value a schema describes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Direction {
    Request,
    Response,
}

impl Direction {
    /// The keyword that marks a property as absent in this direction.
    fn hidden_by(self) -> &'static str {
        match self {
            Self::Request => "readOnly",
            Self::Response => "writeOnly",
        }
    }
}

/// Removes the properties that do not exist in `direction`, also from the
/// `required` lists that name them.
pub(super) fn hide(schema: &mut Schema, direction: Direction) {
    // A copy: what is hidden is read from the components as they were.
    let definitions = schema
        .get("$defs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    Hide {
        keyword: direction.hidden_by(),
        definitions,
    }
    .transform(schema);
}

struct Hide {
    keyword: &'static str,
    definitions: Map<String, Value>,
}

impl Transform for Hide {
    fn transform(&mut self, schema: &mut Schema) {
        if let Some(object) = schema.as_object_mut() {
            let mut names = BTreeSet::new();
            self.hidden_names(object, &mut BTreeSet::new(), &mut names);
            remove(object, &names);
        }
        transform_subschemas(self, schema);
    }
}

impl Hide {
    /// Collects the hidden properties of an object, including those it gets
    /// through `allOf` and `$ref`, and those every branch of its `oneOf` and
    /// `anyOf` unions hides.
    fn hidden_names(
        &self,
        schema: &Map<String, Value>,
        seen: &mut BTreeSet<String>,
        names: &mut BTreeSet<String>,
    ) {
        for (name, property) in schema
            .get("properties")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let hidden = property
                .as_object()
                .is_some_and(|property| self.is_hidden(property, &mut BTreeSet::new()));
            if hidden {
                names.insert(name.clone());
            }
        }
        for member in self.parts(schema, seen) {
            self.hidden_names(member, seen, names);
        }
        for name in self.hidden_in_every_branch(schema, seen) {
            names.insert(name);
        }
    }

    fn is_hidden(&self, schema: &Map<String, Value>, seen: &mut BTreeSet<String>) -> bool {
        schema.get(self.keyword) == Some(&Value::Bool(true))
            || self
                .parts(schema, seen)
                .into_iter()
                .any(|part| self.is_hidden(part, seen))
            || self.is_hidden_in_every_branch(schema, seen)
    }

    /// Whether the schema is a union of which every branch is hidden. Each
    /// branch gets its own copy of `seen`, as in `hidden_in_every_branch`.
    fn is_hidden_in_every_branch(
        &self,
        schema: &Map<String, Value>,
        seen: &BTreeSet<String>,
    ) -> bool {
        let mut branches = branches(schema).peekable();
        branches.peek().is_some()
            && branches.all(|branch| self.is_hidden(branch, &mut seen.clone()))
    }

    /// The names that every branch of the `oneOf` and `anyOf` unions hides. A
    /// name only counts when every branch hides it: a branch that keeps the
    /// name visible, or does not define it at all, keeps it. Each branch is
    /// visited with its own copy of `seen`, so the components one branch
    /// visits do not stop another branch from following its references; the
    /// copy keeps the components on the way there, which stops a recursive
    /// component from being followed forever.
    fn hidden_in_every_branch(
        &self,
        schema: &Map<String, Value>,
        seen: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        let mut branches = branches(schema);
        let Some(first) = branches.next() else {
            return BTreeSet::new();
        };
        let mut hidden = self.hidden_in_branch(first, seen);
        for branch in branches {
            let other = self.hidden_in_branch(branch, seen);
            hidden.retain(|name| other.contains(name));
        }
        hidden
    }

    fn hidden_in_branch(
        &self,
        branch: &Map<String, Value>,
        seen: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        let mut seen = seen.clone();
        let mut names = BTreeSet::new();
        self.hidden_names(branch, &mut seen, &mut names);
        names
    }

    /// The schemas that `schema` is made of: its `allOf` members and the
    /// component it references, each component once.
    fn parts<'a>(
        &'a self,
        schema: &'a Map<String, Value>,
        seen: &mut BTreeSet<String>,
    ) -> Vec<&'a Map<String, Value>> {
        let referenced = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(definition_name)
            .filter(|name| seen.insert((*name).to_owned()))
            .and_then(|name| self.definitions.get(name));
        schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(referenced)
            .filter_map(Value::as_object)
            .collect()
    }
}

/// The branches of the `oneOf` and `anyOf` unions of a schema.
fn branches(schema: &Map<String, Value>) -> impl Iterator<Item = &Map<String, Value>> {
    ["oneOf", "anyOf"]
        .into_iter()
        .filter_map(|keyword| schema.get(keyword))
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_object)
}

/// Removes `names` from an object and from its inline `allOf` members.
fn remove(object: &mut Map<String, Value>, names: &BTreeSet<String>) {
    if let Some(Value::Object(properties)) = object.get_mut("properties") {
        properties.retain(|name, _| !names.contains(name));
    }
    if let Some(Value::Array(required)) = object.get_mut("required") {
        required.retain(|name| !name.as_str().is_some_and(|name| names.contains(name)));
    }
    if let Some(Value::Array(members)) = object.get_mut("allOf") {
        for member in members.iter_mut().filter_map(Value::as_object_mut) {
            remove(member, names);
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn hidden(schema: Value, direction: Direction) -> Value {
        let mut schema = Schema::try_from(schema).unwrap();
        hide(&mut schema, direction);
        schema.to_value()
    }

    #[rstest]
    #[case::request(Direction::Request, "password")]
    #[case::response(Direction::Response, "id")]
    fn drops_the_properties_of_the_other_direction(
        #[case] direction: Direction,
        #[case] kept: &str,
    ) {
        let schema = json!({
            "properties": {"id": {"readOnly": true}, "password": {"writeOnly": true}},
            "required": ["id", "password"]
        });

        let schema = hidden(schema, direction);

        assert_eq!(schema["required"], json!([kept]));
        assert_eq!(
            schema["properties"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [kept]
        );
    }

    #[rstest]
    #[case::reference(json!({"$ref": "#/$defs/Id"}))]
    #[case::all_of(json!({"allOf": [{"$ref": "#/$defs/Id"}]}))]
    fn drops_a_property_that_is_read_only_through_its_component(#[case] id: Value) {
        let schema = json!({
            "properties": {"id": id},
            "$defs": {"Id": {"type": "string", "readOnly": true}}
        });

        assert_eq!(hidden(schema, Direction::Request)["properties"], json!({}));
    }

    #[rstest]
    #[case::one_of("oneOf", json!({"readOnly": true}), json!({}))]
    #[case::any_of("anyOf", json!({"readOnly": true}), json!({}))]
    #[case::one_writable_branch("oneOf", json!({}), json!({"id": {"oneOf": [{"$ref": "#/$defs/A"}, {}]}}))]
    fn drops_a_property_only_when_every_branch_of_its_union_is_read_only(
        #[case] keyword: &str,
        #[case] second: Value,
        #[case] expected: Value,
    ) {
        let schema = json!({
            "properties": {"id": {keyword: [{"$ref": "#/$defs/A"}, second]}},
            "$defs": {"A": {"readOnly": true}}
        });

        let properties = hidden(schema, Direction::Request)["properties"].take();

        // The branches themselves are left as they were.
        assert_eq!(properties, expected);
    }

    #[test]
    fn drops_a_required_name_that_another_all_of_member_hides() {
        let schema = json!({
            "allOf": [{"$ref": "#/$defs/Base"}, {"required": ["id", "name"]}],
            "$defs": {"Base": {"properties": {"id": {"readOnly": true}}}}
        });

        let schema = hidden(schema, Direction::Request);

        assert_eq!(schema["allOf"][1]["required"], json!(["name"]));
        assert_eq!(schema["$defs"]["Base"]["properties"], json!({}));
    }

    #[test]
    fn drops_a_required_name_that_every_branch_of_a_union_hides() {
        let schema = json!({
            "required": ["id"],
            "oneOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}],
            "$defs": {
                "A": {"properties": {"id": {"readOnly": true}}},
                "B": {"properties": {"id": {"readOnly": true}}}
            }
        });

        let schema = hidden(schema, Direction::Request);

        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn drops_a_required_name_that_two_branches_hide_through_the_same_component() {
        let schema = json!({
            "required": ["id"],
            "oneOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/A"}],
            "$defs": {"A": {"properties": {"id": {"readOnly": true}}}}
        });

        let schema = hidden(schema, Direction::Request);

        assert_eq!(schema["required"], json!([]));
    }

    #[test]
    fn handles_a_recursive_component_in_a_union() {
        let schema = json!({
            "required": ["id"],
            "oneOf": [{"$ref": "#/$defs/Node"}],
            "$defs": {
                "Node": {
                    "properties": {"id": {"readOnly": true}, "child": {"$ref": "#/$defs/Node"}}
                }
            }
        });

        let schema = hidden(schema, Direction::Request);

        assert_eq!(schema["required"], json!([]));
    }

    #[rstest]
    #[case::writable(json!({"properties": {"id": {"type": "string"}}}))]
    #[case::without_the_property(json!({"type": "object"}))]
    fn keeps_a_required_name_that_not_every_branch_hides(#[case] b: Value) {
        let schema = json!({
            "required": ["id"],
            "oneOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}],
            "$defs": {
                "A": {"properties": {"id": {"readOnly": true}}},
                "B": b
            }
        });

        let schema = hidden(schema, Direction::Request);

        assert_eq!(schema["required"], json!(["id"]));
    }
}
