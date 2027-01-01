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

#[test]
fn rejects_tags_in_the_wrong_format() {
    for template_source in [
        include_str!("../templates/updateGroupCluster_replicaset.ncl"),
        include_str!("../templates/updateGroupCluster_sharded.ncl"),
    ] {
        let template = Template::parse(template_source).expect("parse the template");
        for bad in ["env", "a=b=c", "=prod", "env="] {
            let inputs = template
                .parse_inputs(&[format!("tag={bad}")])
                .expect("parse inputs");
            let error = template
                .render(&inputs, None)
                .expect_err(&format!("tag `{bad}` should not render"));
            assert!(
                matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
                "tag `{bad}`: {error:?}"
            );
        }
    }
}

#[test]
fn rejects_duplicate_tag_keys() {
    // A tag is a set: one value per key, so repeated keys are rejected
    // rather than merged or overwritten.
    for template_source in [
        include_str!("../templates/updateGroupCluster_replicaset.ncl"),
        include_str!("../templates/updateGroupCluster_sharded.ncl"),
    ] {
        let template = Template::parse(template_source).expect("parse the template");
        let inputs = template
            .parse_inputs(&["tag=env=prod".to_owned(), "tag=env=staging".to_owned()])
            .expect("parse inputs");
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
fn renders_backup_schedule_with_policy_items() {
    // Typed parameters carry the policy transform; scalar schedule settings
    // (reference times, restore window, export) ride the command input.
    let template = Template::parse(include_str!(
        "../templates/updateGroupClusterBackupSchedule_policy.ncl"
    ))
    .expect("parse the backup schedule template");
    let inputs = template
        .parse_inputs(&[
            "policy=daily:1:days:7".to_owned(),
            "policy=weekly:6:weeks:4".to_owned(),
        ])
        .expect("parse backup schedule inputs");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": {
            "referenceHourOfDay": 0,
            "referenceMinuteOfHour": 0,
            "restoreWindowDays": 2,
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render backup schedule request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_backup_schedule_without_policy_items() {
    // Without policy flags the request carries no policies key; the API
    // rejects a schedule update without policies.
    let template = Template::parse(include_str!(
        "../templates/updateGroupClusterBackupSchedule_policy.ncl"
    ))
    .expect("parse the backup schedule template");
    let no_inputs: [&str; 0] = [];
    let inputs = template
        .parse_inputs(&no_inputs)
        .expect("no flags is valid");
    let command_input = serde_json::json!({
        "url_parameters": {
            "groupId": "32b6e34b3d91647abb20e7b8",
            "clusterName": "Cluster0",
        },
        "request": { "restoreWindowDays": 5 },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render backup schedule request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn rejects_policy_items_in_the_wrong_format() {
    let template = Template::parse(include_str!(
        "../templates/updateGroupClusterBackupSchedule_policy.ncl"
    ))
    .expect("parse the backup schedule template");
    for bad in [
        "daily:1:days",
        "daily:x:days:7",
        ":1:days:7",
        "daily:1::7",
        "daily",
    ] {
        let inputs = template
            .parse_inputs(&[format!("policy={bad}")])
            .expect("parse backup schedule inputs");
        let error = template
            .render(&inputs, None)
            .expect_err(&format!("policy `{bad}` should not render"));
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "policy `{bad}`: {error:?}"
        );
    }
}

// ---------------------------------------------------------------------
// Database users (create + update share the roles/scopes transform)

#[test]
fn renders_database_user_roles_and_scopes() {
    for template_source in [
        include_str!("../templates/createGroupDatabaseUser_roles.ncl"),
        include_str!("../templates/updateGroupDatabaseUser_roles.ncl"),
    ] {
        let template = Template::parse(template_source).expect("parse the database user template");
        let inputs = template
            .parse_inputs(&[
                "role=readWrite@admin".to_owned(),
                "role=read@reports".to_owned(),
                "scope=Cluster0@CLUSTER".to_owned(),
            ])
            .expect("parse database user inputs");
        let command_input = serde_json::json!({
            "url_parameters": { "groupId": "32b6e34b3d91647abb20e7b8", "databaseName": "admin", "username": "david" },
            "request": { "password": "pw12345" },
        });
        let output = template
            .render(&inputs, Some(&command_input))
            .expect("render database user request");

        insta::assert_json_snapshot!(output);
    }
}

#[test]
fn rejects_malformed_roles_and_scopes() {
    let template = Template::parse(include_str!(
        "../templates/createGroupDatabaseUser_roles.ncl"
    ))
    .expect("parse the database user template");
    for bad in [
        vec!["role=readWrite".to_owned()],
        vec!["role=@admin".to_owned()],
        vec!["role=read@".to_owned()],
        vec!["scope=Cluster0".to_owned()],
    ] {
        let inputs = template.parse_inputs(&bad).expect("parse inputs");
        let error = template
            .render(&inputs, None)
            .expect_err("malformed role/scope should not render");
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "{error:?}"
        );
    }
}

// ---------------------------------------------------------------------
// Alert configs (create + update share the matchers transform)

#[test]
fn renders_alert_config_matchers() {
    let template = Template::parse(include_str!(
        "../templates/createGroupAlertConfig_matchers.ncl"
    ))
    .expect("parse the alert config template");
    let inputs = template
        .parse_inputs(&["matcher=TYPE_NAME:EQUALS:PRIMARY".to_owned()])
        .expect("parse alert config inputs");
    let command_input = serde_json::json!({
        "url_parameters": { "groupId": "32b6e34b3d91647abb20e7b8" },
        "request": {
            "eventTypeName": "OUTSIDE_METRIC_THRESHOLD",
            "enabled": true,
            "metricThreshold": { "metricName": "DISK_UTIL", "operator": ">", "threshold": 90, "units": "RAW" },
        },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render alert config request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn rejects_malformed_matchers() {
    let template = Template::parse(include_str!(
        "../templates/createGroupAlertConfig_matchers.ncl"
    ))
    .expect("parse the alert config template");
    for bad in [
        "TYPE_NAME:EQUALS",
        "TYPE_NAME::PRIMARY",
        ":EQUALS:PRIMARY",
        "TYPE_NAME",
    ] {
        let inputs = template
            .parse_inputs(&[format!("matcher={bad}")])
            .expect("parse inputs");
        let error = template
            .render(&inputs, None)
            .expect_err("malformed matcher should not render");
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "matcher `{bad}`: {error:?}"
        );
    }
}

// ---------------------------------------------------------------------
// Access lists (project + org API key share the entries transform)

#[test]
fn renders_access_list_entries() {
    for (name, template_source) in [
        (
            "group",
            include_str!("../templates/createGroupAccessListEntry_entries.ncl"),
        ),
        (
            "org",
            include_str!("../templates/createOrgApiKeyAccessListEntry_entries.ncl"),
        ),
    ] {
        let template = Template::parse(template_source).expect("parse the access list template");
        let inputs = template
            .parse_inputs(&[
                "entry=192.168.1.15".to_owned(),
                "entry=192.168.1.0/24".to_owned(),
            ])
            .expect("parse access list inputs");
        let url = if name == "group" {
            serde_json::json!({ "groupId": "32b6e34b3d91647abb20e7b8" })
        } else {
            serde_json::json!({ "orgId": "32b6e34b3d91647abb20e7b8", "apiUserId": "5b65f2f4fc21895c9d97fce2" })
        };
        let command_input = serde_json::json!({
            "url_parameters": url,
            "request": { "comment": "lab machine" },
        });
        let output = template
            .render(&inputs, Some(&command_input))
            .expect("render access list request");

        insta::assert_json_snapshot!(output);
    }
}

#[test]
fn rejects_empty_entries() {
    let template = Template::parse(include_str!(
        "../templates/createGroupAccessListEntry_entries.ncl"
    ))
    .expect("parse the access list template");
    let inputs = template
        .parse_inputs(&["entry=".to_owned()])
        .expect("parse inputs");
    let error = template
        .render(&inputs, None)
        .expect_err("empty entry should not render");
    assert!(
        matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
        "{error:?}"
    );
}

// ---------------------------------------------------------------------
// Custom DB roles (create + update share the privileges transform)

#[test]
fn renders_custom_db_role_privileges() {
    let template = Template::parse(include_str!(
        "../templates/createGroupCustomDbRoleRole_privileges.ncl"
    ))
    .expect("parse the custom role template");
    let inputs = template
        .parse_inputs(&[
            "privilege=FIND@databaseName.collectionName".to_owned(),
            "privilege=INSERT@databaseName".to_owned(),
            "privilege=GET_CMD_LINE_OPTS".to_owned(),
            "inheritedRole=read@databaseName".to_owned(),
        ])
        .expect("parse custom role inputs");
    let command_input = serde_json::json!({
        "url_parameters": { "groupId": "32b6e34b3d91647abb20e7b8" },
        "request": { "roleName": "myRole" },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render custom role request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn rejects_malformed_privileges() {
    let template = Template::parse(include_str!(
        "../templates/createGroupCustomDbRoleRole_privileges.ncl"
    ))
    .expect("parse the custom role template");
    for bad in [
        vec!["privilege=@database".to_owned()],
        vec!["inheritedRole=read".to_owned()],
        vec!["inheritedRole=@database".to_owned()],
    ] {
        let inputs = template.parse_inputs(&bad).expect("parse inputs");
        let error = template
            .render(&inputs, None)
            .expect_err("malformed privilege should not render");
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "{error:?}"
        );
    }
}

// ---------------------------------------------------------------------
// Cluster create presets (mirroring the update family)

#[test]
fn renders_create_group_cluster_replicaset() {
    let template = Template::parse(include_str!(
        "../templates/createGroupCluster_replicaset.ncl"
    ))
    .expect("parse the replicaset create template");
    let inputs = template
        .parse_inputs(&[
            "provider=AWS".to_owned(),
            "region=US_EAST_1".to_owned(),
            "instanceSize=M10".to_owned(),
            "nodeCount=3".to_owned(),
            "tag=env=prod".to_owned(),
        ])
        .expect("parse replicaset inputs");
    let command_input = serde_json::json!({
        "url_parameters": { "groupId": "32b6e34b3d91647abb20e7b8" },
        "request": { "name": "Cluster0", "mongoDBMajorVersion": "8.0" },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render replicaset create request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn renders_create_group_cluster_sharded() {
    let template = Template::parse(include_str!("../templates/createGroupCluster_sharded.ncl"))
        .expect("parse the sharded create template");
    let inputs = template
        .parse_inputs(&["tag=env=prod".to_owned()])
        .expect("parse sharded inputs");
    let command_input = serde_json::json!({
        "url_parameters": { "groupId": "32b6e34b3d91647abb20e7b8" },
        "request": { "name": "Cluster0" },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render sharded create request");

    insta::assert_json_snapshot!(output);
}

// ---------------------------------------------------------------------
// Projects (tags transform + alerts-settings default)

#[test]
fn renders_create_group_tags() {
    let template = Template::parse(include_str!("../templates/createGroup_tags.ncl"))
        .expect("parse the project create template");
    let inputs = template
        .parse_inputs(&["tag=env=prod".to_owned(), "tag=team=backend".to_owned()])
        .expect("parse project inputs");
    let command_input = serde_json::json!({
        "url_parameters": { "orgId": "32b6e34b3d91647abb20e7b8" },
        "request": { "name": "myProject" },
    });
    let output = template
        .render(&inputs, Some(&command_input))
        .expect("render project create request");

    insta::assert_json_snapshot!(output);
}

#[test]
fn rejects_privileges_with_empty_or_extra_parts() {
    // Review feedback: FIND@, FIND@db., FIND@.coll, and FIND@a@b used to
    // render malformed resources instead of failing.
    let template = Template::parse(include_str!(
        "../templates/createGroupCustomDbRoleRole_privileges.ncl"
    ))
    .expect("parse the custom role template");
    for bad in ["FIND@", "FIND@db.", "FIND@.coll", "FIND@a@b", "@db.coll"] {
        let inputs = template
            .parse_inputs(&[format!("privilege={bad}")])
            .expect("parse inputs");
        let error = template
            .render(&inputs, None)
            .expect_err(&format!("privilege `{bad}` should not render"));
        assert!(
            matches!(error, atlas_cli_v2_templates::RenderError::Nickel { .. }),
            "privilege `{bad}`: {error:?}"
        );
    }
}

#[test]
fn keeps_dots_in_the_collection_name() {
    // Review feedback: collection names may contain dots; only the first dot
    // separates the database from the collection.
    let template = Template::parse(include_str!(
        "../templates/createGroupCustomDbRoleRole_privileges.ncl"
    ))
    .expect("parse the custom role template");
    let inputs = template
        .parse_inputs(&["privilege=FIND@db.fs.files".to_owned()])
        .expect("parse inputs");
    let output = template
        .render(&inputs, None)
        .expect("render custom role request");
    assert_eq!(
        output["request"]["actions"][0]["resources"][0],
        serde_json::json!({ "db": "db", "collection": "fs.files" })
    );
}

#[test]
fn access_list_object_request_merges_into_every_entry() {
    // Review feedback: an object request (auto-generated scalar flags such as
    // --comment, or a file object) used to be dropped silently; it now merges
    // into every entry.
    let template = Template::parse(include_str!(
        "../templates/createGroupAccessListEntry_entries.ncl"
    ))
    .expect("parse the access list template");
    let inputs = template
        .parse_inputs(&["entry=1.2.3.4".to_owned()])
        .expect("parse inputs");
    let file = serde_json::json!({ "request": { "comment": "lab machine" } });
    let output = template
        .render(&inputs, Some(&file))
        .expect("render access list request");
    assert_eq!(
        output["request"],
        serde_json::json!([{ "ipAddress": "1.2.3.4", "comment": "lab machine" }])
    );
}
