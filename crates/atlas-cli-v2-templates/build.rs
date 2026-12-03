use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[cfg(not(test))]
use std::env;

use heck::{ToPascalCase, ToSnakeCase};
use nickel_lang_core::{
    eval::{cache::CacheImpl, value::Container},
    program::ProgramBuilder,
    term::{MergePriority, record::Field},
    typ::{EnumRows, EnumRowsF, Type, TypeF},
};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
struct InputFieldMetadata {
    name: String,
    rust_name: String,
    description: String,
    value_type: InputType,
    default: Option<Value>,
    optional: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum InputType {
    String,
    Number,
    Integer,
    Boolean,
    StringArray,
    Enum(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
struct TemplateMetadata {
    name: String,
    operation_id: String,
    api_version: String,
    input: Vec<InputFieldMetadata>,
}

#[derive(Debug, Clone, PartialEq)]
struct TemplateModel {
    metadata: TemplateMetadata,
    source_path: String,
    module_name: String,
    input_type_name: String,
    render_function_name: String,
}

#[derive(Debug, thiserror::Error)]
enum TemplateCodegenError {
    #[error("cannot evaluate Nickel template `{path}`: {message}")]
    Nickel { path: String, message: String },
    #[error("invalid template `{path}`: {message}")]
    Invalid { path: String, message: String },
    #[error("template `{path}` produced an invalid Rust identifier `{value}`")]
    Identifier { path: String, value: String },
    #[error("duplicate template `{operation_id}/{api_version}/{name}`")]
    Duplicate {
        operation_id: String,
        api_version: String,
        name: String,
    },
}

fn parse_template(source_path: &str, source: &str) -> Result<TemplateModel, TemplateCodegenError> {
    let mut program = ProgramBuilder::new()
        .add_source_string(source, source_path)
        .build::<CacheImpl>()
        .map_err(|error| nickel(source_path, format!("{error:?}")))?;
    let value = program
        .eval_record_spine()
        .map_err(|error| nickel(source_path, format!("{error:?}")))?;
    let record = match value.as_record() {
        Some(Container::Alloc(record)) => record,
        _ => return Err(invalid(source_path, "template must evaluate to a record")),
    };

    let operation_id = required_string(
        record.fields.get(&ident("operation_id")),
        source_path,
        "operation_id",
    )?;
    operation_id
        .parse::<atlas_cli_v2_models::operation_id::OperationId>()
        .map_err(|error| invalid(source_path, format!("invalid operation_id: {error}")))?;
    let api_version = required_string(
        record.fields.get(&ident("api_version")),
        source_path,
        "api_version",
    )?;
    let input_field = record
        .fields
        .get(&ident("input"))
        .ok_or_else(|| invalid(source_path, "missing required `input` field"))?;
    if !input_field.metadata.not_exported() {
        return Err(invalid(
            source_path,
            "`input` must be marked `not_exported`",
        ));
    }

    let input_value = input_field
        .value
        .as_ref()
        .and_then(|value| value.as_record())
        .ok_or_else(|| invalid(source_path, "`input` must be a record"))?;
    let mut inputs = Vec::new();
    if let Container::Alloc(input_record) = input_value {
        inputs.reserve(input_record.fields.len());
        for (field_name, field) in &input_record.fields {
            inputs.push(parse_input_field(
                source_path,
                source,
                field_name.label(),
                field,
            )?);
        }
    }
    inputs.sort_by(|left, right| left.name.cmp(&right.name));

    let mut rust_names = BTreeSet::new();
    for input in &inputs {
        if !rust_names.insert(&input.rust_name) {
            return Err(invalid(
                source_path,
                format!(
                    "input fields collide after snake_case conversion: `{}`",
                    input.rust_name
                ),
            ));
        }
    }

    for output in ["url_parameters", "query_parameters", "request"] {
        let field = record
            .fields
            .get(&ident(output))
            .ok_or_else(|| invalid(source_path, format!("missing required `{output}` field")))?;
        if field.metadata.not_exported() {
            return Err(invalid(source_path, format!("`{output}` must be exported")));
        }
        if field
            .value
            .as_ref()
            .is_none_or(|value| value.as_record().is_none())
        {
            return Err(invalid(source_path, format!("`{output}` must be a record")));
        }
    }

    let name = Path::new(source_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| invalid(source_path, "template path has no file stem"))?
        .to_owned();
    let module_name = identifier(source_path, &operation_id.to_snake_case())?;
    let input_type_name = identifier(source_path, &format!("{}Input", name.to_pascal_case()))?;
    let render_function_name =
        identifier(source_path, &format!("render_{}", name.to_snake_case()))?;

    Ok(TemplateModel {
        metadata: TemplateMetadata {
            name,
            operation_id,
            api_version,
            input: inputs,
        },
        source_path: source_path.to_owned(),
        module_name,
        input_type_name,
        render_function_name,
    })
}

fn parse_input_field(
    source_path: &str,
    source: &str,
    name: &str,
    field: &Field,
) -> Result<InputFieldMetadata, TemplateCodegenError> {
    if name != name.trim() || name.is_empty() {
        return Err(invalid(
            source_path,
            "input field names must be non-empty and trimmed",
        ));
    }
    if !is_valid_identifier(name) {
        return Err(invalid(
            source_path,
            format!("input field `{name}` is not a valid Nickel identifier"),
        ));
    }
    let rust_name = identifier(source_path, &name.to_snake_case())?;
    let description = field
        .metadata
        .doc()
        .filter(|doc| !doc.trim().is_empty())
        .ok_or_else(|| {
            invalid(
                source_path,
                format!("input field `{name}` needs a doc string"),
            )
        })?
        .to_owned();
    let annotation = field.metadata.iter_annots().next().ok_or_else(|| {
        invalid(
            source_path,
            format!("input field `{name}` needs a type annotation"),
        )
    })?;
    let value_type = input_type(source_path, &annotation.typ)?;
    let optional = field.metadata.opt();
    let default = default_value(source_path, source, name, field)?;
    if let Some(default) = &default
        && !value_type.matches_json(default)
    {
        return Err(invalid(
            source_path,
            format!("input field `{name}` default does not match its type"),
        ));
    }

    Ok(InputFieldMetadata {
        name: name.to_owned(),
        rust_name,
        description,
        value_type,
        default,
        optional,
    })
}

impl InputType {
    fn matches_json(&self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Number => value.is_number(),
            Self::Integer => value.as_i64().is_some(),
            Self::Boolean => value.is_boolean(),
            Self::StringArray => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            Self::Enum(values) => value
                .as_str()
                .is_some_and(|item| values.iter().any(|allowed| allowed.as_str() == item)),
        }
    }
}

fn input_type(source_path: &str, typ: &Type) -> Result<InputType, TemplateCodegenError> {
    match &typ.typ {
        TypeF::String => Ok(InputType::String),
        TypeF::Number => Ok(InputType::Number),
        TypeF::Bool => Ok(InputType::Boolean),
        TypeF::Array(inner) => match &inner.typ {
            TypeF::String => Ok(InputType::StringArray),
            TypeF::Dyn
            | TypeF::Number
            | TypeF::Bool
            | TypeF::Symbol
            | TypeF::ForeignId
            | TypeF::Contract(_)
            | TypeF::Arrow(..)
            | TypeF::Var(_)
            | TypeF::Forall { .. }
            | TypeF::Enum(_)
            | TypeF::Record(_)
            | TypeF::Dict { .. }
            | TypeF::Array(_)
            | TypeF::Wildcard(_) => Err(invalid(source_path, "only `Array String` is supported")),
        },
        TypeF::Contract(_) if is_integer_contract(typ) => Ok(InputType::Integer),
        TypeF::Enum(rows) => Ok(InputType::Enum(enum_values(rows))),
        TypeF::Dyn
        | TypeF::Symbol
        | TypeF::ForeignId
        | TypeF::Contract(_)
        | TypeF::Arrow(..)
        | TypeF::Var(_)
        | TypeF::Forall { .. }
        | TypeF::Record(_)
        | TypeF::Dict { .. }
        | TypeF::Wildcard(_) => Err(invalid(
            source_path,
            format!("unsupported input type annotation `{typ}`"),
        )),
    }
}

fn is_integer_contract(typ: &Type) -> bool {
    let rendered = typ.to_string();
    rendered == "Integer" || rendered.ends_with(".Integer")
}

fn enum_values(rows: &EnumRows) -> Vec<String> {
    let mut values = Vec::new();
    let mut current = rows;
    loop {
        match &current.0 {
            EnumRowsF::Empty | EnumRowsF::TailVar(_) => break,
            EnumRowsF::Extend { row, tail } => {
                values.push(row.id.label().to_owned());
                current = tail;
            }
        }
    }
    values
}

fn default_value(
    source_path: &str,
    source: &str,
    name: &str,
    field: &Field,
) -> Result<Option<Value>, TemplateCodegenError> {
    if !matches!(field.metadata.priority(), MergePriority::Bottom) {
        return Ok(None);
    }
    if field.value.is_none() {
        return Err(invalid(
            source_path,
            format!("input field `{name}` has a default annotation but no value"),
        ));
    }
    let probe = format!("(({source}).input).{name}");
    let mut program = ProgramBuilder::new()
        .add_source_string(probe, source_path)
        .build::<CacheImpl>()
        .map_err(|error| nickel(source_path, format!("{error:?}")))?;
    let value = program
        .eval_full_for_export()
        .map_err(|error| nickel(source_path, format!("{error:?}")))?;
    serde_json::to_value(value).map(Some).map_err(|error| {
        invalid(
            source_path,
            format!("cannot serialize default for input field `{name}`: {error}"),
        )
    })
}

fn required_string(
    field: Option<&Field>,
    source_path: &str,
    name: &str,
) -> Result<String, TemplateCodegenError> {
    let field =
        field.ok_or_else(|| invalid(source_path, format!("missing required `{name}` field")))?;
    if !field.metadata.not_exported() {
        return Err(invalid(
            source_path,
            format!("`{name}` must be marked `not_exported`"),
        ));
    }
    field
        .value
        .as_ref()
        .and_then(|value| serde_json::to_value(value).ok())
        .and_then(|value| value.as_str().map(ToOwned::to_owned))
        .ok_or_else(|| invalid(source_path, format!("`{name}` must be a string")))
}

fn templates_to_rust(models: &[TemplateModel]) -> Result<String, TemplateCodegenError> {
    let mut models = models.to_vec();
    models.sort_by(|left, right| {
        (
            &left.metadata.operation_id,
            &left.metadata.api_version,
            &left.metadata.name,
        )
            .cmp(&(
                &right.metadata.operation_id,
                &right.metadata.api_version,
                &right.metadata.name,
            ))
    });
    reject_duplicates(&models)?;

    let mut modules = BTreeMap::<String, Vec<&TemplateModel>>::new();
    for model in &models {
        modules
            .entry(model.module_name.clone())
            .or_default()
            .push(model);
    }

    Ok(modules
        .values()
        .map(|items| module_rust(items))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn reject_duplicates(models: &[TemplateModel]) -> Result<(), TemplateCodegenError> {
    let mut identities = BTreeSet::new();
    let mut modules = BTreeMap::<&str, &str>::new();
    let mut names = BTreeSet::new();
    for model in models {
        let identity = (
            model.metadata.operation_id.as_str(),
            model.metadata.api_version.as_str(),
            model.metadata.name.as_str(),
        );
        if !identities.insert(identity) {
            return Err(duplicate(model));
        }
        if let Some(existing) = modules.insert(&model.module_name, &model.metadata.operation_id)
            && existing != model.metadata.operation_id
        {
            return Err(invalid(
                &model.module_name,
                "generated module is used by multiple operations",
            ));
        }
        if !names.insert((&model.module_name, &model.input_type_name))
            || !names.insert((&model.module_name, &model.render_function_name))
        {
            return Err(duplicate(model));
        }
    }
    Ok(())
}

fn duplicate(model: &TemplateModel) -> TemplateCodegenError {
    TemplateCodegenError::Duplicate {
        operation_id: model.metadata.operation_id.clone(),
        api_version: model.metadata.api_version.clone(),
        name: model.metadata.name.clone(),
    }
}

fn module_rust(models: &[&TemplateModel]) -> String {
    let module = &models[0].module_name;
    let items = models
        .iter()
        .map(|model| template_rust(model))
        .collect::<Vec<_>>()
        .join("\n");
    format!("pub mod {module} {{\n{items}\n}}\n")
}

fn template_rust(model: &TemplateModel) -> String {
    let input_name = &model.input_type_name;
    let render_name = &model.render_function_name;
    let source = rust_string(&model.source_path);
    let input_doc = rust_string(&format!("Typed input for `{}`.", model.metadata.name));
    let template_doc = rust_string(&format!(
        "Renders `{}` for operation `{}` (API version `{}`).",
        model.metadata.name, model.metadata.operation_id, model.metadata.api_version
    ));
    let fields = model
        .metadata
        .input
        .iter()
        .map(|field| input_field_rust(&model.metadata.name, field))
        .collect::<Vec<_>>()
        .join("\n");
    let defaults = model
        .metadata
        .input
        .iter()
        .filter(|field| field.default.is_some())
        .map(|field| default_function_rust(&model.metadata.name, field))
        .collect::<Vec<_>>()
        .join("\n");
    let enum_fields = model
        .metadata
        .input
        .iter()
        .filter(|field| matches!(field.value_type, InputType::Enum(_)))
        .map(|field| rust_string(&field.name))
        .collect::<Vec<_>>()
        .join(", ");

    format!(
        "#[doc = {input_doc}]\n\
         #[derive(::serde::Serialize, ::serde::Deserialize)]\n\
         #[serde(deny_unknown_fields)]\n\
         pub struct {input_name} {{\n{fields}\n}}\n\
         {defaults}\n\
         #[doc = {template_doc}]\n\
         pub fn {render_name}(\n\
             input: {input_name},\n\
         ) -> Result<crate::TemplateOutput, crate::TemplateError> {{\n\
             let input = crate::input_to_map({source}, &input)?;\n\
             crate::render_source(\n\
                 {source},\n\
                 include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", {source})),\n\
                 &[{enum_fields}],\n\
                 &input,\n\
             )\n\
         }}\n"
    )
}

fn input_field_rust(template_name: &str, field: &InputFieldMetadata) -> String {
    let rust_name = &field.rust_name;
    let rust_type = input_rust_type(field);
    let doc = rust_string(&field.description);
    let rename = if field.name != field.rust_name {
        format!("#[serde(rename = {})]\n", rust_string(&field.name))
    } else {
        String::new()
    };
    let default = field
        .default
        .as_ref()
        .map(|_| {
            format!(
                "#[serde(default = {})]\n",
                rust_string(&default_function_name(template_name, field))
            )
        })
        .unwrap_or_default();
    let skip_none = if field.optional && field.default.is_none() {
        "#[serde(skip_serializing_if = \"Option::is_none\")]\n".to_owned()
    } else {
        String::new()
    };
    format!("#[doc = {doc}]\n{rename}{default}{skip_none}pub {rust_name}: {rust_type},")
}

fn input_rust_type(field: &InputFieldMetadata) -> String {
    let inner = match field.value_type {
        InputType::String | InputType::Enum(_) => "String",
        InputType::Number => "f64",
        InputType::Integer => "i64",
        InputType::Boolean => "bool",
        InputType::StringArray => "Vec<String>",
    };
    if field.optional && field.default.is_none() {
        format!("Option<{inner}>")
    } else {
        inner.to_owned()
    }
}

fn default_function_rust(template_name: &str, field: &InputFieldMetadata) -> String {
    let function = default_function_name(template_name, field);
    let return_type = input_rust_type(field);
    let value = field
        .default
        .as_ref()
        .map(|value| default_value_rust(value, &field.value_type))
        .unwrap_or_default();
    format!("fn {function}() -> {return_type} {{ {value} }}")
}

fn default_function_name(template_name: &str, field: &InputFieldMetadata) -> String {
    format!(
        "default_{}_{}",
        template_name.to_snake_case(),
        field.rust_name
    )
}

fn default_value_rust(value: &Value, value_type: &InputType) -> String {
    match (value_type, value) {
        (InputType::Number, Value::Number(value)) => value.as_f64().unwrap_or_default().to_string(),
        (InputType::Integer, Value::Number(value)) => {
            value.as_i64().unwrap_or_default().to_string()
        }
        (InputType::Boolean, Value::Bool(value)) => value.to_string(),
        (InputType::String | InputType::Enum(_), Value::String(value)) => {
            format!("{}.to_owned()", rust_string(value))
        }
        (InputType::StringArray, Value::Array(values)) => format!(
            "vec![{}]",
            values
                .iter()
                .filter_map(Value::as_str)
                .map(|value| format!("{}.to_owned()", rust_string(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => "compile_error!(\"unsupported default value\")".to_owned(),
    }
}

fn rust_string(value: &str) -> String {
    format!("{value:?}")
}

fn identifier(path: &str, value: &str) -> Result<String, TemplateCodegenError> {
    if is_valid_identifier(value) {
        Ok(value.to_owned())
    } else {
        Err(TemplateCodegenError::Identifier {
            path: path.to_owned(),
            value: value.to_owned(),
        })
    }
}

fn is_valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first == '_' || first.is_ascii_alphabetic()) {
        return false;
    }
    if !chars.all(|character| character == '_' || character.is_ascii_alphanumeric()) {
        return false;
    }
    !matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
            | "gen"
    )
}

fn ident(name: &str) -> nickel_lang_core::identifier::LocIdent {
    nickel_lang_core::identifier::Ident::new(name).into()
}

fn nickel(path: &str, message: String) -> TemplateCodegenError {
    TemplateCodegenError::Nickel {
        path: path.to_owned(),
        message,
    }
}

fn invalid(path: &str, message: impl Into<String>) -> TemplateCodegenError {
    TemplateCodegenError::Invalid {
        path: path.to_owned(),
        message: message.into(),
    }
}

#[cfg(not(test))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    generate(
        &PathBuf::from(env::var("CARGO_MANIFEST_DIR")?),
        &PathBuf::from(env::var("OUT_DIR")?),
    )
}

fn generate(manifest_dir: &Path, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let templates_dir = manifest_dir.join("templates");
    let mut files = Vec::new();
    discover(&templates_dir, &mut files)?;
    files.sort();

    let mut models = Vec::with_capacity(files.len());
    for file in files {
        let relative = file.strip_prefix(manifest_dir)?;
        let source_path = relative.to_string_lossy().replace('\\', "/");
        let source = fs::read_to_string(&file)?;
        models.push(parse_template(&source_path, &source)?);
    }

    let generated = templates_to_rust(&models)?;
    fs::write(out_dir.join("template_module.rs"), generated)?;
    Ok(())
}

fn discover(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed={}", dir.display());
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            discover(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "ncl") {
            println!("cargo:rerun-if-changed={}", path.display());
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {
    groupId | String | doc "group id",
    limit | Number | doc "limit" | optional,
    count | std.number.Integer | doc "count" | default = 3,
    backup | Bool | doc "backup" | default = false,
    tags | Array String | doc "tags" | default = ["a"],
    tier | [| 'M0, 'M2, 'M5 |] | doc "tier" | default = 'M2,
  },
  url_parameters = { groupId = input.groupId },
  query_parameters = {},
  request = {},
}
"#;

    #[test]
    fn parses_native_nickel_metadata() {
        let model = parse_template("templates/example.ncl", SOURCE).unwrap();
        assert_eq!(model.metadata.operation_id, "createCluster");
        assert_eq!(model.metadata.api_version, "2023-02-01");
        let input = model.metadata.input;
        assert_eq!(input[0].name, "backup");
        assert_eq!(input[0].value_type, InputType::Boolean);
        assert_eq!(input[0].default, Some(serde_json::json!(false)));
        assert_eq!(input[1].value_type, InputType::Integer);
        assert_eq!(input[4].value_type, InputType::StringArray);
        assert_eq!(
            input[5].value_type,
            InputType::Enum(vec!["M0".into(), "M2".into(), "M5".into()])
        );
    }

    #[test]
    fn rejects_invalid_operation_id() {
        let source = SOURCE.replace("createCluster", "get_cluster");
        let error = parse_template("bad.ncl", &source).unwrap_err();
        assert!(error.to_string().contains("operation_id"));
    }

    #[test]
    fn rejects_missing_api_version() {
        let source = SOURCE.replace("api_version | not_exported = \"2023-02-01\",", "");
        let error = parse_template("bad.ncl", &source).unwrap_err();
        assert!(error.to_string().contains("api_version"));
    }

    #[test]
    fn rejects_missing_doc() {
        let source = SOURCE.replace(" | doc \"limit\"", "");
        let error = parse_template("bad.ncl", &source).unwrap_err();
        assert!(error.to_string().contains("doc"));
    }

    #[test]
    fn rejects_unsupported_annotation() {
        let source = SOURCE.replace("Array String", "Array Number");
        let error = parse_template("bad.ncl", &source).unwrap_err();
        assert!(error.to_string().contains("Array String"));
    }

    #[test]
    fn rejects_wrong_default_type() {
        let source = SOURCE.replace("default = 3", "default = \"three\"");
        assert!(parse_template("bad.ncl", &source).is_err());
    }

    #[test]
    fn rejects_input_fields_that_collide_after_snake_case() {
        let source = SOURCE.replace(
            "    tags | Array String | doc \"tags\" | default = [\"a\"],",
            "    tags | Array String | doc \"tags\" | default = [\"a\"],\n    fooBar | String | doc \"foo bar\",\n    foo_bar | String | doc \"foo bar\",",
        );
        let error = parse_template("collision.ncl", &source).unwrap_err();
        assert!(error.to_string().contains("snake_case"));
    }

    #[test]
    fn rejects_missing_or_unexported_outputs() {
        let missing = SOURCE.replace("  request = {},", "");
        assert!(parse_template("missing.ncl", &missing).is_err());

        let unexported = SOURCE.replace("  request = {},", "  request | not_exported = {},");
        assert!(parse_template("unexported.ncl", &unexported).is_err());

        let non_record = SOURCE.replace("  request = {},", "  request = 1,");
        assert!(parse_template("non_record.ncl", &non_record).is_err());
    }

    #[test]
    fn allows_an_empty_input_record() {
        let source = SOURCE
            .replace(
                r#"  input | not_exported = {
    groupId | String | doc "group id",
    limit | Number | doc "limit" | optional,
    count | std.number.Integer | doc "count" | default = 3,
    backup | Bool | doc "backup" | default = false,
    tags | Array String | doc "tags" | default = ["a"],
    tier | [| 'M0, 'M2, 'M5 |] | doc "tier" | default = 'M2,
  },"#,
                "  input | not_exported = {},",
            )
            .replace(
                "  url_parameters = { groupId = input.groupId },",
                "  url_parameters = {},",
            );
        let model = parse_template("empty.ncl", &source).unwrap();
        assert!(model.metadata.input.is_empty());
    }

    #[test]
    fn emits_enum_metadata_defaults_and_conversion_fields() {
        let source = SOURCE.replace(
            "    tier | [| 'M0, 'M2, 'M5 |] | doc \"tier\" | default = 'M2,",
            "    tier | [| 'M0, 'M2, 'M5 |] | doc \"tier\" | default = 'M2,\n    protocol | [| 'http, 'https |] | doc \"protocol\" | default = 'https,",
        );
        let model = parse_template("templates/example.ncl", &source).unwrap();
        let protocol = model
            .metadata
            .input
            .iter()
            .find(|field| field.name == "protocol")
            .unwrap();
        assert_eq!(
            protocol.value_type,
            InputType::Enum(vec!["http".into(), "https".into()])
        );
        assert_eq!(protocol.default, Some(serde_json::json!("https")));

        let generated = templates_to_rust(&[model]).unwrap();
        assert!(generated.contains("&[\"protocol\", \"tier\"]"));
        assert!(
            generated.contains("fn default_example_protocol() -> String { \"https\".to_owned() }")
        );
    }

    #[test]
    fn emits_typed_templates_and_render_functions() {
        let model = parse_template("templates/create_cluster/small.ncl", SOURCE).unwrap();
        let generated = templates_to_rust(&[model]).unwrap();
        assert!(generated.contains("pub mod create_cluster"));
        assert!(generated.contains("pub struct SmallInput"));
        assert!(generated.contains("pub fn render_small("));
        assert!(!generated.contains("TemplateOutput ="));
    }

    #[test]
    fn emits_multiple_templates_for_one_operation() {
        let small = parse_template("templates/create_cluster/small.ncl", SOURCE).unwrap();
        let large = parse_template("templates/create_cluster/large.ncl", SOURCE).unwrap();
        let generated = templates_to_rust(&[small, large]).unwrap();
        assert!(generated.contains("SmallInput"));
        assert!(generated.contains("LargeInput"));
        assert!(generated.contains("default_small_backup"));
        assert!(generated.contains("default_large_backup"));
        assert_eq!(generated.matches("pub mod create_cluster").count(), 1);
    }

    #[test]
    fn rejects_duplicate_identities() {
        let model = parse_template("templates/create_cluster/small.ncl", SOURCE).unwrap();
        let error = templates_to_rust(&[model.clone(), model]).unwrap_err();
        assert!(error.to_string().contains("duplicate"));
    }

    #[test]
    fn matches_all_input_types_against_json_values() {
        assert!(InputType::String.matches_json(&serde_json::json!("value")));
        assert!(InputType::Number.matches_json(&serde_json::json!(1.5)));
        assert!(InputType::Integer.matches_json(&serde_json::json!(1)));
        assert!(InputType::Boolean.matches_json(&serde_json::json!(true)));
        assert!(InputType::StringArray.matches_json(&serde_json::json!(["a"])));
        assert!(InputType::Enum(vec!["A".into()]).matches_json(&serde_json::json!("A")));
        assert!(!InputType::String.matches_json(&serde_json::json!(1)));
        assert!(!InputType::Integer.matches_json(&serde_json::json!(1.5)));
        assert!(!InputType::StringArray.matches_json(&serde_json::json!([1])));
        assert!(!InputType::Enum(vec!["A".into()]).matches_json(&serde_json::json!("B")));
    }

    #[test]
    fn validates_identifier_edges() {
        assert!(is_valid_identifier("value"));
        assert!(is_valid_identifier("_value"));
        assert!(!is_valid_identifier(""));
        assert!(!is_valid_identifier("1value"));
        assert!(!is_valid_identifier("value-name"));
        assert!(!is_valid_identifier("type"));
    }

    #[test]
    fn renders_default_literals_for_all_supported_types() {
        let number = default_value_rust(&serde_json::json!(1.5), &InputType::Number);
        assert_eq!(number, "1.5");
        let integer = default_value_rust(&serde_json::json!(2), &InputType::Integer);
        assert_eq!(integer, "2");
        let boolean = default_value_rust(&serde_json::json!(true), &InputType::Boolean);
        assert_eq!(boolean, "true");
        let string = default_value_rust(&serde_json::json!("value"), &InputType::String);
        assert_eq!(string, "\"value\".to_owned()");
        let array = default_value_rust(&serde_json::json!(["a"]), &InputType::StringArray);
        assert_eq!(array, "vec![\"a\".to_owned()]");
        let unsupported = default_value_rust(&serde_json::Value::Null, &InputType::String);
        assert!(unsupported.contains("compile_error"));
    }

    #[test]
    fn rejects_invalid_template_shapes_and_metadata() {
        let cases = [
            "1".to_owned(),
            SOURCE.replace("  operation_id | not_exported = \"createCluster\",\n", ""),
            SOURCE.replace("operation_id | not_exported", "operation_id"),
            SOURCE.replace("\"createCluster\"", "1"),
            SOURCE.replace("  api_version | not_exported = \"2023-02-01\",\n", ""),
            SOURCE.replace("api_version | not_exported", "api_version"),
            SOURCE.replace("  input | not_exported = {", "  input = {"),
            SOURCE.replace("input | not_exported = {", "input | not_exported = 1,"),
        ];
        for source in cases {
            assert!(parse_template("bad.ncl", &source).is_err());
        }
    }

    #[test]
    fn rejects_invalid_generated_type_identifier() {
        let error = parse_template("templates/1bad.ncl", SOURCE).unwrap_err();
        assert!(error.to_string().contains("identifier"));
    }

    fn single_input_template(field: &str) -> String {
        format!(
            r#"{{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  input | not_exported = {{ {field} }},
  url_parameters = {{}},
  query_parameters = {{}},
  request = {{}},
}}"#
        )
    }

    #[test]
    fn rejects_missing_or_non_record_input() {
        let missing = r#"
{
  operation_id | not_exported = "createCluster",
  api_version | not_exported = "2023-02-01",
  url_parameters = {},
  query_parameters = {},
  request = {},
}
"#;
        assert!(parse_template("missing.ncl", missing).is_err());

        let non_record = missing.replace(
            "  url_parameters",
            "  input | not_exported = 1,\n  url_parameters",
        );
        assert!(parse_template("non_record.ncl", &non_record).is_err());
    }

    #[test]
    fn rejects_template_path_without_file_stem() {
        assert!(parse_template("", SOURCE).is_err());
    }

    #[test]
    fn rejects_invalid_input_field_metadata() {
        assert!(
            parse_template(
                "bad_name.ncl",
                &single_input_template(r#""foo-bar" | String | doc "foo bar""#)
            )
            .is_err()
        );
        assert!(
            parse_template(
                "no_annotation.ncl",
                &single_input_template(r#"foo | doc "foo" | default = 1"#)
            )
            .is_err()
        );
        assert!(
            parse_template(
                "unsupported.ncl",
                &single_input_template(r#"foo | Dyn | doc "foo""#)
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_module_collisions_across_operation_ids() {
        let first = parse_template(
            "templates/a.ncl",
            &SOURCE.replace("createCluster", "getGroupAPI"),
        )
        .unwrap();
        let second = parse_template(
            "templates/b.ncl",
            &SOURCE.replace("createCluster", "getGroupApi"),
        )
        .unwrap();
        assert!(templates_to_rust(&[first, second]).is_err());
    }

    #[test]
    fn discovers_nested_templates_and_writes_module() {
        let manifest = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let nested = manifest.path().join("templates/nested");
        fs::create_dir_all(&nested).unwrap();
        fs::write(manifest.path().join("templates/a.ncl"), SOURCE).unwrap();
        fs::write(nested.join("b.ncl"), SOURCE).unwrap();
        fs::write(manifest.path().join("templates/ignored.txt"), SOURCE).unwrap();

        generate(manifest.path(), out.path()).unwrap();

        let generated = fs::read_to_string(out.path().join("template_module.rs")).unwrap();
        assert!(generated.contains("pub fn render_a("));
        assert!(generated.contains("pub fn render_b("));
        assert!(!generated.contains("render_ignored"));
    }
}
