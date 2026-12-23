use std::fs;
use std::path::{Path, PathBuf};

use atlas_cli_v2_templates::Template;

fn template_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("templates")
}

fn builtin_templates() -> Vec<(PathBuf, String)> {
    let mut files = fs::read_dir(template_dir())
        .expect("read builtin template directory")
        .map(|entry| entry.expect("read builtin template entry").path())
        .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("ncl"))
        .collect::<Vec<_>>();
    files.sort();

    files
        .into_iter()
        .map(|path| {
            let source = fs::read_to_string(&path).expect("read builtin template source");
            (path, source)
        })
        .collect()
}

#[test]
fn parses_every_builtin_template() {
    let templates = builtin_templates();
    assert!(!templates.is_empty(), "no built-in templates found");

    for (path, source) in templates {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("template stem");
        let template = Template::parse(&source)
            .unwrap_or_else(|error| panic!("invalid template {stem}: {error}"));
        assert!(
            template.uses_command_input(),
            "template {stem} must use command_input"
        );
    }
}

#[test]
fn renders_rolling_index_defaults() {
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let inputs = template
        .parse_inputs(&[
            "key=property_type:1".to_owned(),
            "key=room_type:1".to_owned(),
        ])
        .expect("parse rolling-index inputs");
    let output = template
        .render(&inputs, None)
        .expect("render rolling-index request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_rolling_index_with_command_input() {
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let inputs = template
        .parse_inputs(&["key=property_type:1".to_owned()])
        .expect("parse rolling-index inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": {
            "db": "sample_airbnb",
            "collection": "listings",
            "options": { "sparse": false },
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render rolling-index request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn duplicate_keys_render_one_entry_each() {
    // Intentional: repeated keys for the same field each become their own
    // entry, in flag order.
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let inputs = template
        .parse_inputs(&["key=a:1".to_owned(), "key=a:2".to_owned()])
        .expect("parse rolling-index inputs");
    let output = template
        .render(&inputs, None)
        .expect("render rolling-index request");
    assert_eq!(
        output["request"]["keys"],
        serde_json::json!([{ "a": "1" }, { "a": "2" }])
    );
}

#[test]
fn rejects_keys_in_the_wrong_format() {
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    for bad in ["nocolon", "a:1:2", ":1", "a:"] {
        let inputs = template
            .parse_inputs(&[format!("key={bad}")])
            .expect("parse rolling-index inputs");
        let error = template
            .render(&inputs, None)
            .expect_err(&format!("key `{bad}` should not render"));
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "key `{bad}`: {error:?}"
        );
    }
}

#[test]
fn command_input_keys_override_flag_keys() {
    // `keys` participates at default priority, so the command input's
    // `request.keys` wins over the flag-computed keys.
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let inputs = template
        .parse_inputs(&["key=a:1".to_owned()])
        .expect("parse rolling-index inputs");
    let command_input = serde_json::json!({
        "request": { "keys": [{ "from-file": "1" }] },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render rolling-index request");
    assert_eq!(
        output["request"]["keys"],
        serde_json::json!([{ "from-file": "1" }])
    );
}

#[test]
fn keys_from_file_only_render() {
    // `key` is optional so the keys can come entirely from the command input:
    // with no --key flags, the file's `request.keys` stands.
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let no_inputs: [&str; 0] = [];
    let inputs = template
        .parse_inputs(&no_inputs)
        .expect("no flags is valid; keys may come from the file");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": {
            "db": "sample_airbnb",
            "collection": "listings",
            "keys": [{ "property_type": "1" }, { "room_type": "1" }],
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render rolling-index request");
    assert_eq!(
        output["request"]["keys"],
        serde_json::json!([{ "property_type": "1" }, { "room_type": "1" }])
    );
}

#[test]
fn keys_from_no_channel_render_without_keys() {
    // Neither flags nor file: the request carries no `keys` key at all. The
    // template cannot distinguish a real no-file render from parse-time
    // evaluation (both see empty command input sections), so failing loudly
    // here is inexpressible; the API rejects a keys-less index request.
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_keys.ncl"
    ))
    .expect("parse the rolling-index template");
    let no_inputs: [&str; 0] = [];
    let inputs = template
        .parse_inputs(&no_inputs)
        .expect("no flags is valid");
    let output = template
        .render(&inputs, None)
        .expect("render rolling-index request");
    assert!(output["request"].get("keys").is_none());
}
