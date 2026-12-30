use std::collections::{BTreeMap, BTreeSet};

use schemars::Schema;
use serde_json::{Map, Value};

use crate::non_empty_string::{NonEmptyString, NonEmptyStringError};

use super::{EnumValues, EnumValuesError, ValueCount, ValueKind};

/// The schemas that a value has to match all of: a schema and the members of
/// its `allOf`, outermost first.
///
/// Because a value has to match all of them, what they say about its `type` and
/// its `enum` is intersected:
/// <https://json-schema.org/understanding-json-schema/reference/combining#allOf>
#[derive(Debug, Default)]
pub struct Composition<'a>(Vec<&'a Map<String, Value>>);

impl<'a> Composition<'a> {
    pub fn new(schema: &'a Schema) -> Self {
        let mut composition = Self::default();
        if let Some(schema) = schema.as_object() {
            composition.add(schema);
        }
        composition
    }

    /// What a flag or parameter for this value takes, `None` if it is neither
    /// a scalar nor an array of scalars.
    pub fn value_type(&self) -> Result<Option<(ValueKind, ValueCount)>, ValueTypeError> {
        let (kind, value_count) = if self.declared_type() == DeclaredType::One(JsonType::Array) {
            // The kind is that of one item, so it has no place for the default of
            // the whole list.
            if let Some(default) = self.default_value() {
                return Err(ValueTypeError::invalid("default", default));
            }
            (self.items().scalar_kind()?, ValueCount::Many)
        } else {
            (self.scalar_kind()?, ValueCount::One)
        };
        Ok(kind.map(|kind| (kind, value_count)))
    }

    /// Adds `schema` and what it is composed of. A union adds nothing, unless
    /// it is one with `null` or one of string enums.
    fn add(&mut self, schema: &'a Map<String, Value>) {
        let is_real_union = |(union, branches): (Union, &Value)| {
            non_null_branch(branches).is_none() && union.string_values(branches).is_none()
        };
        if !unions(schema).any(is_real_union) {
            self.add_member(schema);
        }
    }

    /// Like [`Composition::add`], for a member of an `allOf`: the branches of
    /// a `oneOf` or `anyOf` that is a real union are ignored, the rest of it
    /// counts. A reference, which is only left in a recursive schema, adds
    /// nothing.
    fn add_member(&mut self, schema: &'a Map<String, Value>) {
        if schema.contains_key("$ref") {
            return;
        }
        self.0.push(schema);
        for branch in unions(schema).filter_map(|(_, branches)| non_null_branch(branches)) {
            self.add(branch);
        }
        let members = schema.get("allOf").and_then(Value::as_array);
        for member in members.into_iter().flatten().filter_map(Value::as_object) {
            self.add_member(member);
        }
    }

    fn scalar_kind(&self) -> Result<Option<ValueKind>, ValueTypeError> {
        Ok(match self.declared_type() {
            DeclaredType::One(JsonType::String) => Some(self.string_kind()?),
            DeclaredType::One(JsonType::Integer) => Some(ValueKind::Integer {
                default: self.typed_default(Value::as_i64)?,
                minimum: self.typed("minimum", Value::as_i64)?,
                maximum: self.typed("maximum", Value::as_i64)?,
            }),
            DeclaredType::One(JsonType::Number) => Some(ValueKind::Double {
                default: self.typed_default(|value| value.as_number().cloned())?,
                minimum: self.typed("minimum", |value| value.as_number().cloned())?,
                maximum: self.typed("maximum", |value| value.as_number().cloned())?,
            }),
            DeclaredType::One(JsonType::Boolean) => Some(ValueKind::Boolean {
                default: self.typed_default(Value::as_bool)?,
            }),
            DeclaredType::Undeclared if self.lists_only_strings() => Some(self.string_kind()?),
            DeclaredType::One(_) | DeclaredType::Undeclared | DeclaredType::Several => None,
        })
    }

    /// Whether the `enum` makes this a string, which a schema does not need a
    /// `type` for: <https://json-schema.org/understanding-json-schema/reference/enum>
    fn lists_only_strings(&self) -> bool {
        let values = self.enum_values();
        !values.is_empty() && values.iter().all(|value| value.is_string())
    }

    fn string_kind(&self) -> Result<ValueKind, ValueTypeError> {
        if self.enum_lists().is_empty() {
            let default = self.typed_default(|value| value.as_str().map(str::to_owned))?;
            return Ok(ValueKind::String { default });
        }
        let values = self
            .enum_values()
            .into_iter()
            .filter_map(Value::as_str)
            .map(|value| NonEmptyString::try_new(value.to_owned()))
            .collect::<Result<_, _>>()
            .map_err(ValueTypeError::EmptyValue)?;
        let values = match EnumValues::try_new(values) {
            Ok(values) => values,
            Err(EnumValuesError::PredicateViolated) => return Err(ValueTypeError::NoAllowedValue),
        };
        let default = self.typed_default(|value| {
            let allowed: &[NonEmptyString] = values.as_ref();
            let value = value.as_str()?;
            allowed.iter().find(|one| one.as_ref() == value).cloned()
        })?;
        Ok(ValueKind::Enum { values, default })
    }

    /// The outermost `default`, `None` if it is `null`.
    fn default_value(&self) -> Option<&'a Value> {
        self.keyword("default").find(|default| !default.is_null())
    }

    fn typed_default<T>(
        &self,
        parse: impl FnOnce(&Value) -> Option<T>,
    ) -> Result<Option<T>, ValueTypeError> {
        self.default_value()
            .map(|value| parse(value).ok_or_else(|| ValueTypeError::invalid("default", value)))
            .transpose()
    }

    /// The outermost value of `keyword`.
    fn typed<T>(
        &self,
        keyword: &'static str,
        parse: impl FnOnce(&Value) -> Option<T>,
    ) -> Result<Option<T>, ValueTypeError> {
        self.keyword(keyword)
            .next()
            .map(|value| parse(value).ok_or_else(|| ValueTypeError::invalid(keyword, value)))
            .transpose()
    }

    /// The values that every list allows, without `null`.
    fn enum_values(&self) -> Vec<&'a Value> {
        let mut lists = self.enum_lists().into_iter();
        let mut values = lists.next().unwrap_or_default();
        values.retain(|value| !value.is_null());
        for other in lists {
            values.retain(|value| other.contains(value));
        }
        values
    }

    /// The values of each `enum`, and of each union of string enums.
    fn enum_lists(&self) -> Vec<Vec<&'a Value>> {
        let enums = self
            .keyword("enum")
            .filter_map(Value::as_array)
            .map(|values| values.iter().collect());
        let unions = self
            .0
            .iter()
            .flat_map(|&schema| unions(schema))
            .filter_map(|(union, branches)| union.string_values(branches));
        enums.chain(unions).collect()
    }

    /// The type that all `type` keywords allow, `null` aside: it only makes a
    /// value nullable.
    fn declared_type(&self) -> DeclaredType {
        let allowed = self
            .keyword("type")
            .map(|kind| {
                let mut types = json_types(kind);
                types.retain(|&json_type| json_type != JsonType::Null);
                types
            })
            .filter(|types| !types.is_empty())
            .reduce(common_types);
        match allowed.as_deref() {
            None => DeclaredType::Undeclared,
            Some(&[json_type]) => DeclaredType::One(json_type),
            Some(_) => DeclaredType::Several,
        }
    }

    pub fn description(&self) -> Option<NonEmptyString> {
        let description = self.keyword("description").find_map(Value::as_str)?;
        // Only an empty one fails, which says as little as a missing one.
        NonEmptyString::try_new(description.to_owned()).ok()
    }

    /// Whether the value, or each item of the array, has the `password` format.
    pub fn is_secret(&self) -> bool {
        self.has_password_format() || self.items().has_password_format()
    }

    fn has_password_format(&self) -> bool {
        self.keyword("format").any(|format| format == "password")
    }

    fn items(&self) -> Self {
        let mut items = Self::default();
        for schema in self.keyword("items").filter_map(Value::as_object) {
            items.add(schema);
        }
        items
    }

    pub fn properties(&self) -> BTreeMap<&'a str, Self> {
        let mut properties = BTreeMap::<_, Self>::new();
        let declared = self.keyword("properties").filter_map(Value::as_object);
        for (name, schema) in declared.flatten() {
            if let Some(schema) = schema.as_object() {
                properties.entry(name.as_str()).or_default().add(schema);
            }
        }
        properties
    }

    pub fn required(&self) -> BTreeSet<&'a str> {
        self.keyword("required")
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    fn keyword(&self, keyword: &str) -> impl Iterator<Item = &'a Value> {
        self.0.iter().filter_map(move |schema| schema.get(keyword))
    }
}

/// What the `type` keywords of a [`Composition`] say about a value.
#[derive(Debug, PartialEq, Eq)]
enum DeclaredType {
    Undeclared,
    One(JsonType),
    /// A union of types, or types that no value has at once.
    Several,
}

/// A type that a `type` keyword can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonType {
    Array,
    Boolean,
    Integer,
    Null,
    Number,
    String,
    /// `object`, or no JSON type at all: neither gets a flag.
    Unsupported,
}

impl From<&Value> for JsonType {
    fn from(name: &Value) -> Self {
        match name.as_str() {
            Some("array") => Self::Array,
            Some("boolean") => Self::Boolean,
            Some("integer") => Self::Integer,
            Some("null") => Self::Null,
            Some("number") => Self::Number,
            Some("string") => Self::String,
            _ => Self::Unsupported,
        }
    }
}

/// A keyword that combines alternative schemas.
#[derive(Debug, Clone, Copy)]
enum Union {
    AnyOf,
    OneOf,
}

impl Union {
    fn keyword(self) -> &'static str {
        match self {
            Self::AnyOf => "anyOf",
            Self::OneOf => "oneOf",
        }
    }

    /// The values of a union whose branches, `null` aside, are all string
    /// enums. Atlas splits long lists, such as the event types, this way.
    ///
    /// A value has to match exactly one branch of a `oneOf`, so a value that
    /// several of them list is not allowed.
    fn string_values(self, branches: &Value) -> Option<Vec<&Value>> {
        if non_null_branch(branches).is_some() {
            return None;
        }
        let branches = branches.as_array()?.iter();
        let lists = branches
            .filter(|branch| !is_null(branch))
            .map(string_enum)
            .collect::<Option<Vec<_>>>()?;
        let listed_once = |value: &&Value| {
            let lists_with_value = lists.iter().filter(|list| list.contains(value));
            lists_with_value.count() == 1
        };
        let mut values: Vec<&Value> = Vec::new();
        for &value in lists.iter().flatten() {
            let allowed = match self {
                Self::AnyOf => true,
                Self::OneOf => listed_once(&value),
            };
            if allowed && !values.contains(&value) {
                values.push(value);
            }
        }
        (!values.is_empty()).then_some(values)
    }
}

/// The unions of a schema.
fn unions(schema: &Map<String, Value>) -> impl Iterator<Item = (Union, &Value)> {
    [Union::AnyOf, Union::OneOf]
        .into_iter()
        .filter_map(|union| Some((union, schema.get(union.keyword())?)))
}

/// The values of a schema that is a string enum.
fn string_enum(schema: &Value) -> Option<Vec<&Value>> {
    let mut composition = Composition::default();
    composition.add(schema.as_object()?);
    let is_string = matches!(
        composition.declared_type(),
        DeclaredType::Undeclared | DeclaredType::One(JsonType::String)
    );
    (is_string && composition.lists_only_strings()).then(|| composition.enum_values())
}

/// The types that a `type` keyword names.
fn json_types(kind: &Value) -> Vec<JsonType> {
    let names = kind
        .as_array()
        .map_or(std::slice::from_ref(kind), Vec::as_slice);
    names.iter().map(JsonType::from).collect()
}

/// The types that both lists allow. Every integer is a number.
fn common_types(left: Vec<JsonType>, right: Vec<JsonType>) -> Vec<JsonType> {
    left.into_iter()
        .filter_map(|json_type| {
            if right.contains(&json_type) {
                return Some(json_type);
            }
            let other = match json_type {
                JsonType::Integer => JsonType::Number,
                JsonType::Number => JsonType::Integer,
                JsonType::Array
                | JsonType::Boolean
                | JsonType::Null
                | JsonType::String
                | JsonType::Unsupported => return None,
            };
            right.contains(&other).then_some(JsonType::Integer)
        })
        .collect()
}

/// The other branch of a union with `null`, which is how a nullable schema
/// without a `type` is written.
fn non_null_branch(union: &Value) -> Option<&Map<String, Value>> {
    match union.as_array()?.as_slice() {
        [branch, null] | [null, branch] if is_null(null) => branch.as_object(),
        _ => None,
    }
}

/// Whether a schema allows nothing but `null`.
fn is_null(schema: &Value) -> bool {
    let only_null_type = schema.get("type").is_some_and(|kind| {
        let types = json_types(kind);
        !types.is_empty() && types.iter().all(|&json_type| json_type == JsonType::Null)
    });
    let only_null_values = schema
        .get("enum")
        .and_then(Value::as_array)
        .is_some_and(|values| !values.is_empty() && values.iter().all(Value::is_null));
    only_null_type || only_null_values
}

/// Why a schema cannot say what a flag or parameter takes.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ValueTypeError {
    #[error("an enum value is empty")]
    EmptyValue(#[source] NonEmptyStringError),
    #[error("none of the enum values is allowed")]
    NoAllowedValue,
    /// A `default` or a bound that the value itself could not have.
    #[error("`{keyword}` cannot be {value}")]
    InvalidKeyword {
        keyword: &'static str,
        /// Boxed to keep the errors that carry this one small.
        value: Box<Value>,
    },
}

impl ValueTypeError {
    fn invalid(keyword: &'static str, value: &Value) -> Self {
        Self::InvalidKeyword {
            keyword,
            value: Box::new(value.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn value_type(schema: Value) -> Result<Option<(ValueKind, ValueCount)>, ValueTypeError> {
        Composition::new(&Schema::try_from(schema).unwrap()).value_type()
    }

    fn enum_of(values: &[&str]) -> ValueKind {
        let values = values
            .iter()
            .map(|value| NonEmptyString::try_new(*value).unwrap())
            .collect();
        ValueKind::Enum {
            values: EnumValues::try_new(values).unwrap(),
            default: None,
        }
    }

    #[rstest]
    #[case::one_of(json!({"oneOf": [{"type": "string", "enum": ["A"]}, {"type": "string", "enum": ["B"]}]}))]
    #[case::any_of_with_overlap(json!({"anyOf": [{"enum": ["A"]}, {"enum": ["B", "A"]}]}))]
    #[case::null_type(json!({"oneOf": [{"enum": ["A"]}, {"enum": ["B"]}, {"type": "null"}]}))]
    #[case::null_type_list(json!({"oneOf": [{"enum": ["A"]}, {"enum": ["B"]}, {"type": ["null"]}]}))]
    #[case::null_enum(json!({"anyOf": [{"enum": ["A"]}, {"enum": ["B"]}, {"enum": [null]}]}))]
    fn merges_a_union_of_string_enums(#[case] items: Value) {
        assert_eq!(
            value_type(json!({"type": "array", "items": items})),
            Ok(Some((enum_of(&["A", "B"]), ValueCount::Many)))
        );
    }

    #[rstest]
    #[case::string(json!({"type": "string", "default": "a"}),
        ValueKind::String { default: Some("a".to_owned()) })]
    #[case::enumeration(json!({"enum": ["A"], "default": "A"}),
        ValueKind::Enum {
            values: EnumValues::try_new(vec![NonEmptyString::try_new("A").unwrap()]).unwrap(),
            default: NonEmptyString::try_new("A").ok(),
        })]
    #[case::integer(json!({"type": "integer", "default": 3, "minimum": 1, "maximum": 7}),
        ValueKind::Integer { default: Some(3), minimum: Some(1), maximum: Some(7) })]
    #[case::number(json!({"type": "number", "default": 1.5, "minimum": 0}),
        ValueKind::Double {
            default: serde_json::Number::from_f64(1.5), minimum: Some(0.into()), maximum: None,
        })]
    #[case::boolean(json!({"type": "boolean", "default": false}),
        ValueKind::Boolean { default: Some(false) })]
    #[case::null_default(json!({"type": "string", "default": null}), ValueKind::STRING)]
    #[case::bound_of_a_string(json!({"type": "string", "minimum": 1}), ValueKind::STRING)]
    fn carries_over_what_the_schema_says_about_the_type(
        #[case] schema: Value,
        #[case] expected: ValueKind,
    ) {
        assert_eq!(value_type(schema), Ok(Some((expected, ValueCount::One))));
    }

    #[rstest]
    #[case::wrong_type(json!({"type": "integer", "default": "3"}), "default", json!("3"))]
    #[case::not_listed(json!({"enum": ["A"], "default": "B"}), "default", json!("B"))]
    #[case::fraction(json!({"type": "integer", "minimum": 1.5}), "minimum", json!(1.5))]
    #[case::list(json!({"type": "array", "items": {"type": "string"}, "default": []}),
        "default", json!([]))]
    fn rejects_what_the_value_could_not_have(
        #[case] schema: Value,
        #[case] keyword: &'static str,
        #[case] value: Value,
    ) {
        assert_eq!(
            value_type(schema),
            Err(ValueTypeError::InvalidKeyword {
                keyword,
                value: Box::new(value)
            })
        );
    }

    #[test]
    fn allows_no_value_that_two_branches_of_one_of_list() {
        let schema = json!({"oneOf": [{"enum": ["A", "B"]}, {"enum": ["B"]}]});

        assert_eq!(
            value_type(schema),
            Ok(Some((enum_of(&["A"]), ValueCount::One)))
        );
    }

    #[rstest]
    #[case::number_then_integer(["number", "integer"], Some(ValueKind::INTEGER))]
    #[case::integer_then_number(["integer", "number"], Some(ValueKind::INTEGER))]
    #[case::number_twice(["number", "number"], Some(ValueKind::DOUBLE))]
    #[case::disjoint(["string", "integer"], None)]
    fn intersects_the_types_of_all_of(
        #[case] types: [&str; 2],
        #[case] expected: Option<ValueKind>,
    ) {
        let [first, second] = types;

        assert_eq!(
            value_type(json!({"allOf": [{"type": first}, {"type": second}]})),
            Ok(expected.map(|kind| (kind, ValueCount::One)))
        );
    }

    #[rstest]
    #[case::free_string(json!({"oneOf": [{"enum": ["A"]}, {"type": "string"}]}))]
    #[case::number(json!({"oneOf": [{"enum": ["A"]}, {"enum": [1]}]}))]
    #[case::conflicting_types_with_an_enum(
        json!({"allOf": [{"type": "string", "enum": ["A"]}, {"type": "integer"}]})
    )]
    fn gives_no_type_to(#[case] schema: Value) {
        assert_eq!(value_type(schema), Ok(None));
    }
}
