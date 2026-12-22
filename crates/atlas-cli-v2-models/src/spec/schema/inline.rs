//! Replaces each reference with the component it points at.
//!
//! A consumer can then read the properties of a schema without following
//! references.
//!
//! Before:
//!
//! ```yaml
//! properties:
//!   tag: { $ref: "#/$defs/Tag" }
//! $defs:
//!   Tag: { type: string }
//! ```
//!
//! After:
//!
//! ```yaml
//! properties:
//!   tag: { type: string }
//! ```
//!
//! A component that contains itself cannot be expanded forever. It is expanded
//! once, and the reference inside it stays, with the component in `$defs`:
//!
//! ```yaml
//! properties:
//!   parent:
//!     properties:
//!       parent: { $ref: "#/$defs/Node" }
//! $defs:
//!   Node:
//!     properties:
//!       parent: { $ref: "#/$defs/Node" }
//! ```
//!
//! Keywords next to a reference apply on top of the component, so the component
//! moves into an `allOf` beside them: `{$ref: A, required: [a]}` becomes
//! `{allOf: [A], required: [a]}`.

use std::collections::BTreeSet;

use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde_json::{Map, Value};

use super::bundle::definition_name;

/// Replaces each reference into `$defs` with the component itself. A component
/// that contains itself stays a reference at that point, and is the only kind
/// left in `$defs`.
pub(super) fn inline(schema: &mut Schema) {
    let Some(Value::Object(definitions)) = schema.remove("$defs") else {
        return;
    };
    let mut inline = Inline {
        definitions: &definitions,
        open: Vec::new(),
        recursive: BTreeSet::new(),
    };
    inline.transform(schema);

    let mut kept = Map::new();
    while let Some(name) = inline
        .recursive
        .iter()
        .find(|name| !kept.contains_key(*name))
        .cloned()
    {
        match inline.expand(&name) {
            Some(component) => {
                kept.insert(name, component.to_value());
            }
            // The component cannot be expanded; drop the name so the loop
            // makes progress instead of finding it again forever.
            None => {
                inline.recursive.remove(&name);
            }
        }
    }
    if !kept.is_empty() {
        schema.insert("$defs".to_owned(), Value::Object(kept));
    }
}

struct Inline<'a> {
    definitions: &'a Map<String, Value>,
    /// The components being inlined, outermost first.
    open: Vec<String>,
    recursive: BTreeSet<String>,
}

impl Inline<'_> {
    fn expand(&mut self, name: &str) -> Option<Schema> {
        let mut component = Schema::try_from(self.definitions.get(name)?.clone()).ok()?;
        self.open.push(name.to_owned());
        self.transform(&mut component);
        self.open.pop();
        Some(component)
    }
}

impl Transform for Inline<'_> {
    fn transform(&mut self, schema: &mut Schema) {
        transform_subschemas(self, schema);
        let Some(name) = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(definition_name)
            .map(str::to_owned)
        else {
            return;
        };
        if self.open.contains(&name) {
            self.recursive.insert(name);
            return;
        }
        let Some(component) = self.expand(&name) else {
            return;
        };
        schema.remove("$ref");
        match schema.as_object_mut() {
            // Keywords next to the reference apply on top of the component.
            Some(siblings) if !siblings.is_empty() => {
                siblings.insert("allOf".to_owned(), Value::Array(vec![component.to_value()]));
            }
            _ => *schema = component,
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    #[rstest]
    #[case::nested(
        json!({"items": {"$ref": "#/$defs/A"}, "$defs": {"A": {"$ref": "#/$defs/B"}, "B": {"type": "string"}}}),
        json!({"items": {"type": "string"}})
    )]
    #[case::siblings(
        json!({"$ref": "#/$defs/A", "required": ["a"], "$defs": {"A": {"type": "object"}}}),
        json!({"allOf": [{"type": "object"}], "required": ["a"]})
    )]
    #[case::recursive(
        json!({"$ref": "#/$defs/N", "$defs": {"N": {"items": {"$ref": "#/$defs/N"}}}}),
        json!({"items": {"$ref": "#/$defs/N"}, "$defs": {"N": {"items": {"$ref": "#/$defs/N"}}}})
    )]
    fn replaces_references_with_components(#[case] bundled: Value, #[case] expected: Value) {
        let mut schema = Schema::try_from(bundled).unwrap();

        inline(&mut schema);

        assert_eq!(schema.to_value(), expected);
    }
}
