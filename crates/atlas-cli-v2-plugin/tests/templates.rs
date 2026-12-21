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
        Template::parse(&source).unwrap_or_else(|error| panic!("invalid template {stem}: {error}"));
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
        .render(&inputs)
        .expect("render rolling-index request");

    insta::assert_json_snapshot!(output);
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
            .render(&inputs)
            .expect_err(&format!("key `{bad}` should not render"));
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "key `{bad}`: {error:?}"
        );
    }
}

#[test]
fn renders_update_group_cluster_all_fields() {
    let template = Template::parse(include_str!(
        "../templates/updateGroupCluster_2024-10-23.ncl"
    ))
    .expect("parse the update-cluster template");
    let inputs = template
        .parse_inputs(&[
            "groupId=32b6e34b3d91647abb20e7b8".to_owned(),
            "clusterName=Cluster0".to_owned(),
            "mongoDBMajorVersion=8.0".to_owned(),
            "backupEnabled=true".to_owned(),
            "pitEnabled=false".to_owned(),
            "paused=false".to_owned(),
            "terminationProtectionEnabled=true".to_owned(),
        ])
        .expect("parse update-cluster inputs");
    let output = template
        .render(&inputs)
        .expect("render update-cluster request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_update_group_cluster_without_optional_fields() {
    // All body fields are optional: a patch carrying only the path
    // parameters is a valid no-op update.
    let template = Template::parse(include_str!(
        "../templates/updateGroupCluster_2024-10-23.ncl"
    ))
    .expect("parse the update-cluster template");
    let inputs = template
        .parse_inputs(&[
            "groupId=32b6e34b3d91647abb20e7b8".to_owned(),
            "clusterName=Cluster0".to_owned(),
        ])
        .expect("parse update-cluster inputs");
    let output = template
        .render(&inputs)
        .expect("render update-cluster request");

    insta::assert_json_snapshot!(output);
}
