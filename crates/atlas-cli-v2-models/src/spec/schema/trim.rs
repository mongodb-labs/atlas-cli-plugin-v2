//! Deletes what the CLI never reads, because the spec is embedded in its binary.
//!
//! `example`, `externalDocs` and the `x-` extensions are never read. `readOnly`
//! and `writeOnly` have done their work in [`visibility`](super::visibility).
//! `title` and `description` stay.
//!
//! Before:
//!
//! ```yaml
//! type: string
//! description: The cluster name.
//! example: Cluster0
//! x-xgen-version: "2023-01-01"
//! ```
//!
//! After:
//!
//! ```yaml
//! type: string
//! description: The cluster name.
//! ```

use schemars::Schema;
use schemars::transform::{Transform, transform_subschemas};
use serde_json::Value;

/// Keywords the CLI never reads. `readOnly` and `writeOnly` have done their
/// work once the properties of the other direction are gone.
const UNUSED: [&str; 4] = ["example", "externalDocs", "readOnly", "writeOnly"];

/// Removes what the CLI never reads, to keep the embedded spec small.
pub(super) struct Trim;

impl Transform for Trim {
    fn transform(&mut self, schema: &mut Schema) {
        transform_subschemas(self, schema);
        if let Some(object) = schema.as_object_mut() {
            object.retain(|keyword, _| is_used(keyword));
            if let Some(discriminator) = object
                .get_mut("discriminator")
                .and_then(Value::as_object_mut)
            {
                discriminator.retain(|keyword, _| is_used(keyword));
            }
        }
    }
}

fn is_used(keyword: &str) -> bool {
    !keyword.starts_with("x-") && !UNUSED.contains(&keyword)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn removes_unused_keywords_but_keeps_properties_with_those_names() {
        let mut schema = Schema::try_from(json!({
            "description": "d",
            "example": "e",
            "externalDocs": {"url": "u"},
            "readOnly": true,
            "x-xgen-hidden-env": {},
            "properties": {"example": {"type": "string", "writeOnly": true}}
        }))
        .unwrap();

        Trim.transform(&mut schema);

        assert_eq!(
            schema.to_value(),
            json!({"description": "d", "properties": {"example": {"type": "string"}}})
        );
    }
}
