use serde_json::{Map, Value};

/// Returns the JSON pointer of every object below the root of `spec` that
/// `matches`, in the order of the JSONPath `$..[?filter]`.
///
/// Pointers are returned instead of references so the caller can mutate `spec`
/// afterwards, using [`Value::pointer_mut`].
///
/// A predicate instead of a JSONPath query: a query is a string that is only
/// parsed, and can only be rejected, while the program runs.
pub fn pointers(spec: &Value, matches: impl Fn(&Map<String, Value>) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    collect(spec, "", &matches, &mut found);
    found
}

/// Whether the schema is an integer.
pub fn is_integer(schema: &Map<String, Value>) -> bool {
    schema.get("type").is_some_and(|kind| kind == "integer")
}

/// Adds the matching children of `node`, then searches inside each child.
fn collect(
    node: &Value,
    pointer: &str,
    matches: &impl Fn(&Map<String, Value>) -> bool,
    found: &mut Vec<String>,
) {
    let children = children(node, pointer);
    found.extend(
        children
            .iter()
            .filter(|(_, child)| child.as_object().is_some_and(matches))
            .map(|(pointer, _)| pointer.clone()),
    );
    for (pointer, child) in children {
        collect(child, &pointer, matches, found);
    }
}

/// The members or elements of `node`, each with its JSON pointer.
fn children<'a>(node: &'a Value, pointer: &str) -> Vec<(String, &'a Value)> {
    match node {
        Value::Object(members) => members
            .iter()
            .map(|(name, child)| {
                // <https://www.rfc-editor.org/rfc/rfc6901#section-3>
                let name = name.replace('~', "~0").replace('/', "~1");
                (format!("{pointer}/{name}"), child)
            })
            .collect(),
        Value::Array(elements) => elements
            .iter()
            .enumerate()
            .map(|(index, child)| (format!("{pointer}/{index}"), child))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn marked(spec: Value) -> Vec<String> {
        pointers(&spec, |object| object.contains_key("x"))
    }

    #[test]
    fn finds_objects_at_any_depth_parents_first() {
        let spec = json!({"a": [{"x": 1, "b": {"x": 2}}], "c": {"x": 3}});

        assert_eq!(marked(spec), ["/c", "/a/0", "/a/0/b"]);
    }

    #[test]
    fn leaves_out_the_root() {
        assert!(marked(json!({"x": 1})).is_empty());
    }

    #[test]
    fn escapes_the_names_in_a_pointer() {
        assert_eq!(marked(json!({"a/b~c": {"x": 1}})), ["/a~1b~0c"]);
    }
}
