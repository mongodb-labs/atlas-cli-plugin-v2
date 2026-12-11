use serde_json::Value;
use serde_json_path::JsonPath;

/// Returns the JSON pointer of every node in `spec` that matches the JSONPath `query`.
///
/// Pointers are returned instead of references so the caller can mutate `spec`
/// afterwards, using [`Value::pointer_mut`].
pub fn pointers(spec: &Value, query: &str) -> Vec<String> {
    let path = JsonPath::parse(query).expect("the query is a valid JSONPath");
    path.query_located(spec)
        .iter()
        .map(|located| located.location().to_json_pointer())
        .collect()
}
