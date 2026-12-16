use serde_json::{Map, Value, json};

use crate::cleanup::Fix;

pub(super) const SCHEMAS_POINTER: &str = "/components/schemas";
pub(super) const SCHEMA_REF_PREFIX: &str = "#/components/schemas/";

/// Turns a base class into a pure `oneOf` of its subtypes and moves its fields into
/// the subtypes.
///
/// A Java base class lists its subtypes in a `oneOf`, and every subtype extends the
/// base class with an `allOf`. Together they form a cycle. Copying the fields of the
/// base into the subtypes removes the edge from the subtype to the base:
///
/// ```yaml
/// # before                                 # after
/// Base:                                    Base:
///   discriminator: { propertyName: kind }    discriminator: { propertyName: kind }
///   allOf:                                   oneOf: [A, B]
///     - type: object
///       properties: { kind: ... }
///     - oneOf: [A]                         # B extended Base but was not listed
///
/// A:                                       A:
///   allOf:                                   allOf:
///     - $ref: Base                             - type: object
///     - properties: { a: ... }                   properties: { kind: ... }
///                                              - properties: { a: ... }
/// B: (same shape as A)                     B: (same shape as A)
/// ```
///
/// The subtypes of a base are all component schemas with a `$ref` to it as a member
/// of their `allOf`, not only the ones in its `oneOf`. All of them get the fields of
/// the base. A `discriminator` is additive and also covers the schemas that extend the
/// base without being listed, so with a `discriminator` those are appended to the
/// `oneOf`. Without one they stay out of the union, as they were before. The
/// `discriminator.mapping` is left as it is.
///
/// The fields are copied as separate `allOf` members, so a field that a subtype
/// defines again keeps both definitions, as before. Only acts on a component schema
/// when all of this holds:
///
/// - the last member of its `allOf` has nothing but a `oneOf` of plain `$ref`s, and
///   optionally a `discriminator`, and the other members are not `$ref`s and there is
///   at least one;
/// - the `discriminator` is on the base or on that member, not both. One on the member
///   moves to the base;
/// - every `oneOf` member extends the base;
/// - nothing but those subtypes extends the base anywhere in the spec.
///
/// A base class that is also a subtype only qualifies once its own base has copied
/// its fields into it, because until then one of its object members is a `$ref`. So
/// the conversion repeats until no base qualifies, from the top of a chain down. A
/// converted base loses its `allOf`, so this always ends.
///
/// Run it after the fixes that move the object part of a base next to its `oneOf`
/// into an `allOf` member.
pub struct BaseClassUnion;

impl Fix for BaseClassUnion {
    fn name(&self) -> &'static str {
        "base class with a oneOf of its subtypes"
    }

    fn apply(&self, spec: &mut Value) {
        while convert_bases(spec) {}
    }
}

/// Converts every base class that qualifies right now. Returns whether there was one.
fn convert_bases(spec: &mut Value) -> bool {
    let Some(schemas) = spec.pointer(SCHEMAS_POINTER).and_then(Value::as_object) else {
        return false;
    };
    let plans: Vec<Plan> = schemas
        .keys()
        .filter_map(|name| Plan::new(spec, schemas, name))
        .collect();

    let converted = !plans.is_empty();
    if let Some(Value::Object(schemas)) = spec.pointer_mut(SCHEMAS_POINTER) {
        for plan in plans {
            plan.execute(schemas);
        }
    }
    converted
}

/// What to change for one base class, worked out before anything is changed.
struct Plan {
    base: String,
    /// The `$ref` to the base.
    reference: String,
    /// The members of the base that are not the `oneOf`.
    object_members: Vec<Value>,
    /// The `oneOf` of the new union: the listed subtypes, then the unlisted ones.
    one_of: Vec<Value>,
    /// The `discriminator` of the `oneOf` member, to put on the base itself.
    member_discriminator: Option<Value>,
    subtypes: Vec<String>,
}

impl Plan {
    fn new(spec: &Value, schemas: &Map<String, Value>, base: &str) -> Option<Self> {
        let reference = schema_ref(base);
        let (last, object_members) = schemas.get(base)?.get("allOf")?.as_array()?.split_last()?;
        let (listed, member_discriminator) = one_of_members(last)?;
        let subtypes: Vec<&String> = schemas
            .iter()
            .filter(|(_, schema)| extends(schema, &reference) > 0)
            .map(|(name, _)| name)
            .collect();

        let unlisted: Vec<Value> = subtypes
            .iter()
            .map(|name| schema_ref(name))
            .filter(|reference| {
                !listed
                    .iter()
                    .any(|member| plain_ref(member) == Some(reference))
            })
            .map(|reference| json!({"$ref": reference}))
            .collect();
        let every_listed_extends = listed.iter().all(|member| {
            let name = plain_ref(member).and_then(|r| r.strip_prefix(SCHEMA_REF_PREFIX));
            name.is_some_and(|name| subtypes.iter().any(|subtype| *subtype == name))
        });
        let outer_discriminator = schemas[base].get("discriminator");
        if outer_discriminator.is_some() && member_discriminator.is_some() {
            return None;
        }
        let has_discriminator = outer_discriminator.or(member_discriminator).is_some();
        let unlisted = if has_discriminator { unlisted } else { vec![] };
        let extending: usize = schemas
            .values()
            .map(|schema| extends(schema, &reference))
            .sum();

        let applies = !object_members.is_empty()
            && object_members
                .iter()
                .all(|member| member.get("$ref").is_none())
            && every_listed_extends
            && extending == count_extending(spec, &reference);
        applies.then(|| Self {
            base: base.to_owned(),
            reference,
            object_members: object_members.to_vec(),
            one_of: listed.iter().cloned().chain(unlisted).collect(),
            member_discriminator: member_discriminator.cloned(),
            subtypes: subtypes.into_iter().cloned().collect(),
        })
    }

    fn execute(self, schemas: &mut Map<String, Value>) {
        for name in &self.subtypes {
            if let Some(Value::Array(members)) = schemas
                .get_mut(name)
                .and_then(|schema| schema.get_mut("allOf"))
            {
                *members = self.inline_base(members);
            }
        }
        if let Some(Value::Object(base)) = schemas.get_mut(&self.base) {
            base.remove("allOf");
            base.insert("oneOf".to_owned(), Value::Array(self.one_of));
            if let Some(discriminator) = self.member_discriminator {
                base.insert("discriminator".to_owned(), discriminator);
            }
        }
    }

    /// Replaces each `$ref` to the base with the members of the base.
    fn inline_base(&self, members: &[Value]) -> Vec<Value> {
        members
            .iter()
            .flat_map(|member| match plain_ref(member) {
                Some(reference) if reference == self.reference => self.object_members.clone(),
                _ => vec![member.clone()],
            })
            .collect()
    }
}

pub(super) fn schema_ref(name: &str) -> String {
    format!("{SCHEMA_REF_PREFIX}{name}")
}

/// The members of a `oneOf` of plain `$ref`s, and the `discriminator` next to it if
/// there is one, if `member` has nothing else.
fn one_of_members(member: &Value) -> Option<(&Vec<Value>, Option<&Value>)> {
    let object = member.as_object()?;
    let one_of = object.get("oneOf")?.as_array()?;
    let discriminator = object.get("discriminator");
    let has_nothing_else = object.len() == 1 + usize::from(discriminator.is_some());
    let is_plain = one_of.iter().all(|member| plain_ref(member).is_some());
    (has_nothing_else && is_plain && !one_of.is_empty()).then_some((one_of, discriminator))
}

/// The `$ref` of an object that has nothing but a `$ref`.
pub(super) fn plain_ref(member: &Value) -> Option<&str> {
    let object = member.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get("$ref")?.as_str()
}

/// How many members of the `allOf` of `schema` are a plain `$ref` to `reference`.
pub(super) fn extends(schema: &Value, reference: &str) -> usize {
    schema
        .get("allOf")
        .and_then(Value::as_array)
        .map_or(0, |members| {
            members
                .iter()
                .filter(|member| plain_ref(member) == Some(reference))
                .count()
        })
}

/// How many `allOf` members in the whole spec are a plain `$ref` to `reference`.
pub(super) fn count_extending(value: &Value, reference: &str) -> usize {
    match value {
        Value::Object(object) => {
            extends(value, reference)
                + object
                    .values()
                    .map(|value| count_extending(value, reference))
                    .sum::<usize>()
        }
        Value::Array(items) => items
            .iter()
            .map(|value| count_extending(value, reference))
            .sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use openapiv3::{Schema, SchemaKind};

    use super::*;

    const BASE: &str = "#/components/schemas/Base";

    fn apply(mut spec: Value) -> Value {
        BaseClassUnion.apply(&mut spec);
        spec
    }

    fn schema_of<'a>(spec: &'a Value, name: &str) -> &'a Value {
        &spec["components"]["schemas"][name]
    }

    fn object_part() -> Value {
        json!({
            "type": "object",
            "required": ["kind"],
            "properties": {"kind": {"type": "string"}},
        })
    }

    fn one_of(names: &[&str]) -> Value {
        let members: Vec<Value> = names
            .iter()
            .map(|n| json!({"$ref": schema_ref(n)}))
            .collect();
        json!({"oneOf": members})
    }

    fn base(listed: &[&str]) -> Value {
        json!({
            "description": "d",
            "title": "t",
            "discriminator": {"propertyName": "kind", "mapping": {"c": "#/components/schemas/C"}},
            "allOf": [object_part(), one_of(listed)],
        })
    }

    fn subtype(own: Value) -> Value {
        json!({"allOf": [{"$ref": BASE}, own]})
    }

    fn spec(base: Value, subtypes: &[&str]) -> Value {
        let mut schemas = Map::new();
        schemas.insert("Base".to_owned(), base);
        for name in subtypes {
            schemas.insert(
                (*name).to_owned(),
                subtype(json!({"properties": {*name: {}}})),
            );
        }
        json!({"components": {"schemas": schemas}})
    }

    #[test]
    fn turns_the_base_into_a_one_of_and_inlines_its_fields_into_the_subtypes() {
        let cleaned = apply(spec(base(&["C", "D"]), &["C", "D"]));

        assert_eq!(
            schema_of(&cleaned, "Base"),
            &json!({
                "description": "d",
                "title": "t",
                "discriminator": {"propertyName": "kind",
                    "mapping": {"c": "#/components/schemas/C"}},
                "oneOf": one_of(&["C", "D"])["oneOf"],
            })
        );
        for name in ["C", "D"] {
            assert_eq!(
                schema_of(&cleaned, name),
                &json!({"allOf": [object_part(), {"properties": {name: {}}}]})
            );
        }
    }

    #[test]
    fn moves_the_discriminator_of_the_one_of_member_to_the_base() {
        let discriminator = json!({"propertyName": "kind", "mapping": {"c": "#/x"}});
        let mut base = base(&["C"]);
        base.as_object_mut().unwrap().remove("discriminator");
        base["allOf"][1]["discriminator"] = discriminator.clone();

        let cleaned = apply(spec(base, &["C"]));

        assert_eq!(
            schema_of(&cleaned, "Base"),
            &json!({
                "description": "d",
                "title": "t",
                "discriminator": discriminator,
                "oneOf": one_of(&["C"])["oneOf"],
            })
        );
    }

    #[test]
    fn adds_unlisted_subtypes_for_a_discriminator_in_the_one_of_member() {
        let mut base = base(&["D"]);
        base.as_object_mut().unwrap().remove("discriminator");
        base["allOf"][1]["discriminator"] = json!({"propertyName": "kind"});

        let cleaned = apply(spec(base, &["C", "D"]));

        assert_eq!(
            schema_of(&cleaned, "Base")["oneOf"],
            one_of(&["D", "C"])["oneOf"]
        );
    }

    #[test]
    fn leaves_a_base_with_a_discriminator_on_both_the_base_and_the_member() {
        let mut base = base(&["C"]);
        base["allOf"][1]["discriminator"] = json!({"propertyName": "kind"});
        let before = spec(base, &["C"]);

        assert_eq!(apply(before.clone()), before);
    }

    #[test]
    fn adds_a_subtype_that_is_not_listed_after_the_listed_ones() {
        let cleaned = apply(spec(base(&["D"]), &["C", "D"]));

        assert_eq!(
            schema_of(&cleaned, "Base")["oneOf"],
            one_of(&["D", "C"])["oneOf"]
        );
        assert_eq!(
            schema_of(&cleaned, "C"),
            &json!({"allOf": [object_part(), {"properties": {"C": {}}}]})
        );
    }

    #[test]
    fn keeps_both_definitions_of_a_field_the_subtype_defines_again() {
        let mut spec = spec(base(&["C"]), &[]);
        let own = json!({"properties": {"kind": {"type": "string", "enum": ["c"]}}});
        spec["components"]["schemas"]["C"] = subtype(own.clone());

        let cleaned = apply(spec);

        assert_eq!(
            schema_of(&cleaned, "C"),
            &json!({"allOf": [object_part(), own]})
        );
    }

    #[test]
    fn inlines_the_fields_at_the_position_of_the_ref() {
        let mut spec = spec(base(&["C"]), &[]);
        spec["components"]["schemas"]["C"] =
            json!({"allOf": [{"$ref": "#/components/schemas/X"}, {"$ref": BASE}, {"x": 1}]});

        let cleaned = apply(spec);

        assert_eq!(
            schema_of(&cleaned, "C"),
            &json!({"allOf": [{"$ref": "#/components/schemas/X"}, object_part(), {"x": 1}]})
        );
    }

    #[test]
    fn handles_a_subtype_of_two_bases() {
        let mut spec = spec(base(&["C"]), &[]);
        let other = json!({"allOf": [{"type": "object", "properties": {"o": {}}}, one_of(&["C"])],
            "discriminator": {"propertyName": "o"}});
        spec["components"]["schemas"]["Other"] = other;
        spec["components"]["schemas"]["C"] = json!({"allOf": [
            {"$ref": BASE}, {"$ref": "#/components/schemas/Other"},
        ]});

        let cleaned = apply(spec);

        assert_eq!(
            schema_of(&cleaned, "C"),
            &json!({"allOf": [object_part(), {"type": "object", "properties": {"o": {}}}]})
        );
    }

    fn chain(middle_extra: Value) -> Value {
        json!({"components": {"schemas": {
            "Root": {
                "discriminator": {"propertyName": "r"},
                "allOf": [{"type": "object", "properties": {"r": {}}}, one_of(&["Middle"])],
            },
            "Middle": {
                "discriminator": {"propertyName": "m"},
                "allOf": [
                    {"$ref": "#/components/schemas/Root"},
                    {"type": "object", "properties": {"m": {}}},
                    middle_extra,
                    one_of(&["Leaf"]),
                ],
            },
            "Leaf": {"allOf": [
                {"$ref": "#/components/schemas/Middle"},
                {"type": "object", "properties": {"l": {}}},
            ]},
        }}})
    }

    #[test]
    fn converts_a_chain_of_base_classes_from_the_top_down() {
        let cleaned = apply(chain(json!({"description": "x"})));

        assert_eq!(
            cleaned["components"]["schemas"],
            json!({
                "Root": {
                    "discriminator": {"propertyName": "r"},
                    "oneOf": one_of(&["Middle"])["oneOf"],
                },
                "Middle": {
                    "discriminator": {"propertyName": "m"},
                    "oneOf": one_of(&["Leaf"])["oneOf"],
                },
                "Leaf": {"allOf": [
                    {"type": "object", "properties": {"r": {}}},
                    {"type": "object", "properties": {"m": {}}},
                    {"description": "x"},
                    {"type": "object", "properties": {"l": {}}},
                ]},
            })
        );
    }

    #[test]
    fn stops_at_a_middle_layer_that_cannot_be_converted() {
        // a $ref in an object member of the middle layer that is not its base
        let spec = chain(json!({"$ref": "#/components/schemas/Other"}));

        let cleaned = apply(spec.clone());

        assert_eq!(
            schema_of(&cleaned, "Root"),
            &json!({
                "discriminator": {"propertyName": "r"},
                "oneOf": one_of(&["Middle"])["oneOf"],
            })
        );
        assert_eq!(
            schema_of(&cleaned, "Middle")["allOf"],
            json!([
                {"type": "object", "properties": {"r": {}}},
                {"type": "object", "properties": {"m": {}}},
                {"$ref": "#/components/schemas/Other"},
                one_of(&["Leaf"]),
            ])
        );
        assert_eq!(schema_of(&cleaned, "Leaf"), schema_of(&spec, "Leaf"));
    }

    #[test]
    fn leaves_other_schemas_alone() {
        let mut spec = spec(base(&["C"]), &["C"]);
        spec["components"]["schemas"]["Z"] = json!({"allOf": [{"$ref": "#/components/schemas/Y"}]});
        spec["components"]["schemas"]["P"] = json!({"properties": {"b": {"$ref": BASE}}});

        let cleaned = apply(spec.clone());

        for name in ["Z", "P"] {
            assert_eq!(schema_of(&cleaned, name), schema_of(&spec, name));
        }
    }

    #[test]
    fn leaves_schemas_that_must_not_change() {
        let plain = |name: &str| json!({"$ref": schema_ref(name)});
        let discriminator = json!({"propertyName": "kind"});
        let must_not_change = [
            // an object member that is a $ref: a base class that is also a subtype
            json!({"discriminator": discriminator, "allOf": [{"$ref": "#/components/schemas/X"},
                object_part(), one_of(&["C"])]}),
            // no object members, or a oneOf that is not the last member
            json!({"discriminator": discriminator, "allOf": [one_of(&["C"])]}),
            json!({"discriminator": discriminator, "allOf": [one_of(&["C"]), object_part()]}),
            // an empty oneOf, a oneOf with more than a oneOf, members that are not plain refs
            json!({"discriminator": discriminator, "allOf": [object_part(), {"oneOf": []}]}),
            json!({"discriminator": discriminator,
                "allOf": [object_part(), {"oneOf": [plain("C")], "description": "d"}]}),
            json!({"discriminator": discriminator,
                "allOf": [object_part(), {"oneOf": [plain("C"), {"type": "object"}]}]}),
            json!({"discriminator": discriminator,
                "allOf": [object_part(), {"oneOf": [{"$ref": "#/components/schemas/C", "x": 1}]}]}),
            // a listed schema that does not extend the base, or does not exist
            json!({"discriminator": discriminator, "allOf": [object_part(), one_of(&["Z"])]}),
            json!({"discriminator": discriminator, "allOf": [object_part(), one_of(&["C", "Gone"])]}),
            // no allOf, a oneOf of its own
            json!({"type": "object", "discriminator": discriminator, "oneOf": one_of(&["C"])["oneOf"]}),
        ];

        for schema in must_not_change {
            let mut spec = spec(schema, &["C"]);
            spec["components"]["schemas"]["Z"] = json!({"type": "object"});
            assert_eq!(apply(spec.clone()), spec);
        }
    }

    #[test]
    fn inlines_into_a_subtype_that_is_not_listed_without_adding_it_to_the_one_of() {
        let mut base = base(&["D"]);
        base.as_object_mut().unwrap().remove("discriminator");

        let cleaned = apply(spec(base, &["C", "D"]));

        assert_eq!(
            schema_of(&cleaned, "Base")["oneOf"],
            one_of(&["D"])["oneOf"]
        );
        assert_eq!(
            schema_of(&cleaned, "C"),
            &json!({"allOf": [object_part(), {"properties": {"C": {}}}]})
        );
    }

    #[test]
    fn leaves_the_base_when_something_outside_the_subtypes_extends_it() {
        let inline = json!({"allOf": [{"$ref": BASE}, {"type": "object"}]});
        let places = [
            json!({"paths": {"/x": {"get": {"responses": {"200": {"content": {
                "application/json": {"schema": inline}}}}}}}}),
            json!({"components": {"schemas": {"P": {"properties": {"p": inline}}}}}),
        ];

        for place in places {
            let mut spec = spec(base(&["C"]), &["C"]);
            spec.as_object_mut().unwrap().extend(
                place
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(key, _)| *key != "components")
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
            if let Some(extra) = place.pointer("/components/schemas") {
                spec["components"]["schemas"]
                    .as_object_mut()
                    .unwrap()
                    .extend(extra.as_object().unwrap().clone());
            }

            assert_eq!(apply(spec.clone()), spec);
        }
    }

    #[test]
    fn leaves_schemas_outside_the_components_alone() {
        let nested = base(&["C"]);
        let spec = json!({"paths": {"x": nested}, "components": {"schemas": {"A": {
            "properties": {"Base": nested},
        }}}});

        assert_eq!(apply(spec.clone()), spec);
    }

    #[test]
    fn result_is_parsed_as_a_one_of_and_all_ofs_and_has_no_cycle() {
        let cleaned = apply(spec(base(&["C"]), &["C"]));

        let parse = |name: &str| -> Schema {
            serde_json::from_value(schema_of(&cleaned, name).clone()).unwrap()
        };
        assert!(matches!(
            parse("Base").schema_kind,
            SchemaKind::OneOf { .. }
        ));
        assert!(matches!(parse("C").schema_kind, SchemaKind::AllOf { .. }));
        assert!(
            !cleaned
                .to_string()
                .contains(&format!("{{\"$ref\":\"{BASE}\"}}"))
        );
    }
}
