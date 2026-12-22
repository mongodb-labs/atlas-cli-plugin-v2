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
fn renders_update_group_cluster_tags_and_command_input() {
    // Typed parameters carry the tag transform; url parameters, scalar body
    // fields, and everything else ride the command input.
    let template = Template::parse(include_str!("../templates/updateGroupCluster_default.ncl"))
        .expect("parse the update-cluster template");
    let inputs = template
        .parse_inputs(&["tag=env=prod".to_owned(), "tag=team=backend".to_owned()])
        .expect("parse update-cluster inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": {
            "mongoDBMajorVersion": "8.0",
            "terminationProtectionEnabled": true,
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render update-cluster request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_update_group_cluster_without_tags() {
    // Without tag flags the request carries no tags key at all: emitting an
    // empty tags array would clear the cluster's tags.
    let template = Template::parse(include_str!("../templates/updateGroupCluster_default.ncl"))
        .expect("parse the update-cluster template");
    let no_inputs: [&str; 0] = [];
    let inputs = template
        .parse_inputs(&no_inputs)
        .expect("parse update-cluster inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": { "paused": false },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render update-cluster request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn rejects_tags_in_the_wrong_format() {
    let template = Template::parse(include_str!("../templates/updateGroupCluster_default.ncl"))
        .expect("parse the update-cluster template");
    for bad in ["env", "a=b=c", "=prod", "env="] {
        let inputs = template
            .parse_inputs(&[format!("tag={bad}")])
            .expect("parse update-cluster inputs");
        let error = template
            .render(&inputs, None)
            .expect_err(&format!("tag `{bad}` should not render"));
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "tag `{bad}`: {error:?}"
        );
    }
}

#[test]
fn rejects_duplicate_tag_keys() {
    // A tag is a set: one value per key, so repeated keys are rejected
    // rather than merged or overwritten.
    let template = Template::parse(include_str!("../templates/updateGroupCluster_default.ncl"))
        .expect("parse the update-cluster template");
    for duplicate in [
        vec!["tag=env=prod".to_owned(), "tag=env=staging".to_owned()],
        vec!["tag=env=prod".to_owned(), "tag=env=prod".to_owned()],
    ] {
        let inputs = template
            .parse_inputs(&duplicate)
            .expect("parse update-cluster inputs");
        let error = template
            .render(&inputs, None)
            .expect_err("duplicate tag keys should not render");
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "{error:?}"
        );
    }
}

#[test]
fn renders_update_group_cluster_replicaset_topology() {
    let template = Template::parse(include_str!(
        "../templates/updateGroupCluster_replicaset.ncl"
    ))
    .expect("parse the replicaset template");
    let inputs = template
        .parse_inputs(&[
            "provider=GCP".to_owned(),
            "region=EASTERN_US".to_owned(),
            "instanceSize=M30".to_owned(),
            "nodeCount=5".to_owned(),
            "tag=env=prod".to_owned(),
        ])
        .expect("parse replicaset inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": { "mongoDBMajorVersion": "8.0" },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render replicaset request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_update_group_cluster_sharded_topology() {
    let template = Template::parse(include_str!("../templates/updateGroupCluster_sharded.ncl"))
        .expect("parse the sharded template");
    let inputs = template
        .parse_inputs(&[
            "instanceSize=M30".to_owned(),
            "nodeCount=3".to_owned(),
            "tag=env=prod".to_owned(),
        ])
        .expect("parse sharded inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render sharded request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn command_input_replaces_the_preset_topology() {
    // replicationSpecs is an array, so the command input's value replaces
    // the preset's wholesale rather than deep-merging.
    let template = Template::parse(include_str!(
        "../templates/updateGroupCluster_replicaset.ncl"
    ))
    .expect("parse the replicaset template");
    let no_inputs: [&str; 0] = [];
    let inputs = template
        .parse_inputs(&no_inputs)
        .expect("parse replicaset inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": {
            "replicationSpecs": [
                { "regionConfigs": [{ "providerName": "AWS", "regionName": "US_WEST_2" }] },
            ],
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render replicaset request");
    assert_eq!(
        output["request"]["replicationSpecs"],
        serde_json::json!([
            { "regionConfigs": [{ "providerName": "AWS", "regionName": "US_WEST_2" }] },
        ])
    );
}
