use std::collections::BTreeSet;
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

    let mut seen = BTreeSet::new();
    for (path, source) in templates {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("template stem");
        let (operation_id, api_version) =
            stem.rsplit_once('_').expect("operation id and api version");
        let template = Template::parse(&source)
            .unwrap_or_else(|error| panic!("invalid template {stem}: {error}"));

        assert_eq!(
            template.operation_id(),
            operation_id,
            "template {stem} has an unexpected operation id"
        );
        assert_eq!(
            template.api_version(),
            api_version,
            "template {stem} has an unexpected api version"
        );
        assert!(
            seen.insert(format!("{operation_id}_{api_version}")),
            "duplicate template {stem}"
        );
    }
}

#[test]
fn renders_rolling_index_defaults() {
    let template = Template::parse(include_str!(
        "../templates/createGroupClusterIndexRollingIndex_2023-01-01.ncl"
    ))
    .expect("parse the rolling-index template");
    let inputs = template
        .parse_inputs(&[
            "groupId=32b6e34b3d91647abb20e7b8".to_owned(),
            "clusterName=Cluster0".to_owned(),
            "db=sample_airbnb".to_owned(),
            "collection=listings".to_owned(),
            "keys=property_type:1".to_owned(),
            "keys=room_type:1".to_owned(),
        ])
        .expect("parse rolling-index inputs");
    let output = template
        .render(&inputs)
        .expect("render rolling-index request");

    assert_eq!(
        output["url_parameters"],
        serde_json::json!({
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        })
    );
    assert_eq!(output["query_parameters"], serde_json::json!({}));
    assert_eq!(
        output["request"],
        serde_json::json!({
            "db": "sample_airbnb",
            "collection": "listings",
            "keys": [
                { "property_type": "1" },
                { "room_type": "1" },
            ],
            "options": { "sparse": false },
        })
    );
}
