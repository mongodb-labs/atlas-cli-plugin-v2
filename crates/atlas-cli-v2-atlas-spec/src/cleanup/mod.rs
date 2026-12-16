//! Cleanup steps that make the Atlas `OpenAPI` spec easier to turn into code.
//!
//! The spec is generated from Java code. Some constructs do not survive that
//! translation in a form a code generator can use directly. Examples are Java
//! types that have no natural `OpenAPI` equivalent and end up as awkward or
//! ambiguous schemas.
//!
//! Each step in this module takes the raw spec (an untyped YAML value) and
//! rewrites one such construct into a simpler, equivalent one. Code generation
//! then only has to handle the cleaned-up spec and does not need to know about
//! the quirks of the Java origin.
//!
//! Steps are kept small and independent so each one can be tested on its own.
//! Every step implements [`Fix`], lives in its own file in [`fixes`], and is
//! listed in [`fixes::all`]. [`apply_all`] runs them in that order.

mod fix;
pub mod fixes;
mod pointer;

use serde_json::Value;

pub use fix::Fix;

/// Runs every fix from [`fixes::all`] on `spec`, one after the other.
pub fn apply_all(spec: &mut Value) {
    for fix in fixes::all() {
        fix.apply(spec);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{BTreeMap, BTreeSet},
        env, fs,
        path::Path,
    };

    use openapiv3::{Schema, SchemaKind};
    use petgraph::{algo::tarjan_scc, graphmap::DiGraphMap};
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

    #[test]
    fn cleaned_spec_has_no_composition_cycles() {
        let mut spec = load_spec();
        apply_all(&mut spec);

        let cycles = composition_cycles(&spec);

        let shown = if env::var_os(SHOW_ALL_ENV).is_some() {
            cycles.len()
        } else {
            1
        };
        assert!(
            cycles.is_empty(),
            "{} groups of schemas reference each other through allOf, oneOf or anyOf, showing {shown} (set {SHOW_ALL_ENV}=1 to show all):\n{}",
            cycles.len(),
            cycles[..shown].join("\n")
        );
    }

    #[test]
    fn cleaned_spec_has_no_discriminator_without_union() {
        let mut spec = load_spec();
        apply_all(&mut spec);

        let violations = discriminators_without_union(&spec);

        let shown = if env::var_os(SHOW_ALL_ENV).is_some() {
            violations.len()
        } else {
            1
        };
        assert!(
            violations.is_empty(),
            "{} schemas have a discriminator but no oneOf or anyOf next to it, showing {shown} (set {SHOW_ALL_ENV}=1 to show all):\n{}",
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

    /// Returns one line per schema with a `discriminator` that has no `oneOf` or
    /// `anyOf` next to it. A discriminator selects one of the schemas of a union, so
    /// without one it has nothing to select from.
    fn discriminators_without_union(spec: &Value) -> Vec<String> {
        let query = JsonPath::parse("$..[?@.discriminator.propertyName]").unwrap();
        query
            .query_located(spec)
            .iter()
            .filter(|located| {
                let node = located.node();
                node.get("oneOf").is_none() && node.get("anyOf").is_none()
            })
            .map(|located| {
                let json = serde_json::to_string_pretty(located.node()).unwrap();
                format!("{}\n{json}\n", located.location())
            })
            .collect()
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

    /// Returns one entry per group of component schemas that reach each other
    /// through `allOf`, `oneOf` or `anyOf`.
    ///
    /// Java inheritance causes these: a base class lists its subtypes in a
    /// `oneOf`, and every subtype has the base class in an `allOf`. References
    /// through `properties` and `items` are left out, because a recursive data
    /// type is legitimate.
    ///
    /// An entry prints the full JSON of each schema in the group, followed by
    /// the edges inside the group, labelled with the keyword they go through.
    fn composition_cycles(spec: &Value) -> Vec<String> {
        let schemas = spec
            .pointer("/components/schemas")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, schema)| (name.as_str(), schema))
            .collect::<BTreeMap<_, _>>();
        let mut graph = DiGraphMap::<&str, BTreeSet<&str>>::new();
        for (name, schema) in &schemas {
            graph.add_node(name);
            let mut refs = Vec::new();
            composition_refs(schema, &mut refs);
            for (keyword, target) in refs {
                if let Some(keywords) = graph.edge_weight_mut(name, target) {
                    keywords.insert(keyword);
                } else {
                    graph.add_edge(name, target, BTreeSet::from([keyword]));
                }
            }
        }

        let mut cycles: Vec<String> = tarjan_scc(&graph)
            .into_iter()
            .filter(|group| group.len() > 1 || graph.contains_edge(group[0], group[0]))
            .map(|mut group| {
                group.sort_unstable();
                let members = group.iter().map(|&name| match schemas.get(name) {
                    Some(schema) => {
                        format!("{name}: {}", serde_json::to_string_pretty(schema).unwrap())
                    }
                    None => format!("{name}: not a component schema"),
                });
                let edges = group.iter().flat_map(|&from| {
                    let group = &group;
                    graph
                        .edges(from)
                        .filter(move |(_, to, _)| group.contains(to))
                        .map(|(from, to, keywords)| {
                            let keywords = keywords.iter().copied().collect::<Vec<_>>();
                            format!("  {from} -[{}]-> {to}", keywords.join(", "))
                        })
                });
                format!(
                    "{}\n{}\n",
                    members.collect::<Vec<_>>().join("\n"),
                    edges.collect::<Vec<_>>().join("\n")
                )
            })
            .collect();
        cycles.sort();
        cycles
    }

    /// Collects the component schemas that `schema` references through `allOf`,
    /// `oneOf` and `anyOf`, also in nested members. Each is paired with the
    /// keyword of the innermost composition it was found in.
    fn composition_refs<'a>(schema: &'a Value, refs: &mut Vec<(&'static str, &'a str)>) {
        for keyword in ["allOf", "oneOf", "anyOf"] {
            for member in schema
                .get(keyword)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(name) = member
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|reference| reference.strip_prefix("#/components/schemas/"))
                {
                    refs.push((keyword, name));
                }
                composition_refs(member, refs);
            }
        }
    }
}
