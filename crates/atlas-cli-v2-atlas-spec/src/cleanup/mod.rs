//! Cleanup steps that make the Atlas `OpenAPI` spec easier to turn into code.
//!
//! The spec is generated from Java code. Some constructs do not survive that
//! translation in a form a code generator can use directly. Examples are Java
//! types that have no natural `OpenAPI` equivalent and end up as awkward or
//! ambiguous schemas.
//!
//! Each step in this module takes the raw spec (an untyped YAML value) and rewrites one such construct
//! into a simpler, equivalent one. Code generation then only has to handle the
//! cleaned-up spec and does not need to know about the quirks of the Java
//! origin.
//!
//! Steps are kept small and independent so each one can be tested on its own.
//! Every step implements [`Fix`], lives in its own file, and is listed in
//! [`fixes`]. [`apply_all`] runs them in that order.

mod fix;

use serde_json::Value;

pub use fix::Fix;

/// All cleanup steps, in the order they run.
pub fn fixes() -> Vec<Box<dyn Fix>> {
    vec![]
}

/// Runs every fix from [`fixes`] on `spec`, one after the other.
pub fn apply_all(spec: &mut Value) {
    for fix in fixes() {
        fix.apply(spec);
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::Path};

    use openapiv3::{Schema, SchemaKind};
    use serde_json_path::JsonPath;

    use crate::{cache::Cache, downloader::UreqDownloader};

    use super::*;

    /// Latest spec at the time of writing.
    const SPEC_SHA: &str = "e50dfbb28f9a661ee0ae04580a535da6575ab817";
    const CACHE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/spec-cache");
    /// JSONPath queries for every place a schema can appear.
    const SCHEMA_QUERIES: [&str; 7] = [
        "$.components.schemas.*",
        "$..schema",
        "$..properties.*",
        "$..items",
        "$..not",
        "$..additionalProperties",
        "$..['allOf','oneOf','anyOf'][*]",
    ];
    /// Set to any value to print every violation instead of only the first.
    const SHOW_ALL_ENV: &str = "SHOW_ALL";

    #[test]
    fn cleaned_spec_has_no_any_schemas() {
        let mut spec = load_spec();
        apply_all(&mut spec);

        let violations = any_schemas(&spec);

        let shown = if env::var_os(SHOW_ALL_ENV).is_some() {
            violations.len()
        } else {
            1
        };
        assert!(
            violations.is_empty(),
            "{} schemas are SchemaKind::Any, showing {shown} (set {SHOW_ALL_ENV}=1 to show all):\n{}",
            violations.len(),
            violations[..shown].join("\n")
        );
    }

    fn load_spec() -> Value {
        fs::create_dir_all(CACHE_DIR).unwrap();
        let path = Cache::new(Box::new(UreqDownloader))
            .ensure_cached(
                Path::new(CACHE_DIR).to_path_buf(),
                SPEC_SHA.parse().unwrap(),
            )
            .unwrap();
        serde_saphyr::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Returns one line per schema that `openapiv3` can only parse as `SchemaKind::Any`.
    fn any_schemas(spec: &Value) -> Vec<String> {
        let mut violations = Vec::new();
        for query in SCHEMA_QUERIES {
            for located in JsonPath::parse(query).unwrap().query_located(spec).iter() {
                let location = located.location().to_string();
                let node = located.node();
                // Queries also match example payloads, `$ref`s and `additionalProperties: true`.
                if location.contains("['example") || node.get("$ref").is_some() || !node.is_object()
                {
                    continue;
                }
                let schema: Schema = serde_json::from_value(node.clone())
                    .unwrap_or_else(|error| panic!("{location} is not a schema: {error}"));
                if matches!(schema.schema_kind, SchemaKind::Any(_)) {
                    let json = serde_json::to_string_pretty(node).unwrap();
                    violations.push(format!("{location}\n{json}\n"));
                }
            }
        }
        violations
    }
}
