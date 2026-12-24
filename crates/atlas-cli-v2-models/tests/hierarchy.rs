use maplit::{btreemap, btreeset, convert_args};

use atlas_cli_v2_models::hierarchy::{Component, Crud, Entity, Hierarchy, OperationConfig};

const GOLDEN: &str = include_str!("fixtures/hierarchy.yaml");

fn entity<'a>(h: &'a Hierarchy, group: &str, entity: &str) -> &'a Entity {
    h.groups()
        .find(|(k, _)| *k == group)
        .and_then(|(_, g)| g.entities().find(|(k, _)| k.as_ref() == entity))
        .map(|(_, e)| e)
        .unwrap()
}

#[test]
fn main_entity_is_optional_per_group() {
    let h: Hierarchy = serde_saphyr::from_str(GOLDEN).unwrap();

    let main_entities: Vec<_> = h
        .groups()
        .map(|(k, g)| (k.as_str(), g.main_entity().map(AsRef::as_ref)))
        .collect();
    assert_eq!(
        main_entities,
        [
            ("Cloud Backups", None),
            ("Clusters", Some("Cluster")),
            ("Performance Advisor", None),
            ("Processes", Some("Process")),
        ]
    );
}

#[test]
fn golden_hierarchy_round_trips() {
    let h: Hierarchy = serde_saphyr::from_str(GOLDEN).unwrap();

    let yaml = serde_saphyr::to_string(&h).unwrap();

    assert_eq!(serde_saphyr::from_str::<Hierarchy>(&yaml).unwrap(), h);
}

#[test]
fn golden_hierarchy_parses() {
    let h: Hierarchy = serde_saphyr::from_str(GOLDEN).unwrap();

    let groups: Vec<_> = h.groups().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        groups,
        [
            "Cloud Backups",
            "Clusters",
            "Performance Advisor",
            "Processes"
        ]
    );

    let expected_cluster = Entity {
        description: Some("Manage cluster lifecycle and configurations.".to_string()),
        crud: Crud {
            create: Some(OperationConfig {
                operation_id: "createGroupCluster".parse().unwrap(),
                template: btreeset! {"./file1.ncl".into()},
            }),
            read: Some(OperationConfig {
                operation_id: "getGroupCluster".parse().unwrap(),
                template: btreeset! {},
            }),
            update: Some(OperationConfig {
                operation_id: "updateGroupCluster".parse().unwrap(),
                template: btreeset! {"./update-a.ncl".into(), "./update-b.ncl".into(), "./update-c.ncl".into()},
            }),
            delete: Some(OperationConfig {
                operation_id: "deleteGroupCluster".parse().unwrap(),
                template: btreeset! {},
            }),
            list: Some(OperationConfig {
                operation_id: "listClusterDetails".parse().unwrap(),
                template: btreeset! {},
            }),
        },
        actions: convert_args!(
            keys = String::from,
            btreemap!(
                "status" => OperationConfig { operation_id: "getGroupClusterStatus".parse().unwrap(), template: btreeset! {} },
                "restartPrimaries" => OperationConfig { operation_id: "restartGroupClusterPrimaries".parse().unwrap(), template: btreeset! {"./restart.ncl".into()} },
                "validateConfiguration" => OperationConfig { operation_id: "validateGroupClusterConfigurations".parse().unwrap(), template: btreeset! {} },
                "upgradeToFlexCluster" => OperationConfig { operation_id: "upgradeGroupClusterTenantUpgrade".parse().unwrap(), template: btreeset! {} },
                "listProviderRegions" => OperationConfig { operation_id: "listGroupClusterProviderRegions".parse().unwrap(), template: btreeset! {} },
            )
        ),
        components: convert_args!(
            keys = String::from,
            btreemap!(
                "MongoDBEmployeeAccess" => Component {
                    description: Some("Grant and revoke MongoDB employee access to your cluster.".to_string()),
                    actions: convert_args!(keys = String::from, btreemap!(
                        "grant" => OperationConfig { operation_id: "grantGroupClusterMongoDbEmployeeAccess".parse().unwrap(), template: btreeset! {"./grant-a.ncl".into(), "./grant-b.ncl".into()} },
                        "revoke" => OperationConfig { operation_id: "revokeGroupClusterMongoDbEmployeeAccess".parse().unwrap(), template: btreeset! {} },
                    )),
                },
                "FeatureCompatibilityVersion" => Component {
                    description: Some("Pin and unpin the MongoDB feature compatibility version.".to_string()),
                    actions: convert_args!(keys = String::from, btreemap!(
                        "pin" => OperationConfig { operation_id: "pinGroupClusterFeatureCompatibilityVersion".parse().unwrap(), template: btreeset! {} },
                        "unpin" => OperationConfig { operation_id: "unpinGroupClusterFeatureCompatibilityVersion".parse().unwrap(), template: btreeset! {} },
                    )),
                },
                "AdvancedConfigurationOptions" => Component {
                    description: Some("Read and update your cluster's advanced configuration.".to_string()),
                    actions: convert_args!(keys = String::from, btreemap!(
                        "read" => OperationConfig { operation_id: "getGroupClusterProcessArgs".parse().unwrap(), template: btreeset! {} },
                        "update" => OperationConfig { operation_id: "updateGroupClusterProcessArgs".parse().unwrap(), template: btreeset! {"./args.ncl".into()} },
                    )),
                },
                "SqlInterface" => Component {
                    description: Some("Manage the SQL interface for your cluster.".to_string()),
                    actions: convert_args!(keys = String::from, btreemap!(
                        "read" => OperationConfig { operation_id: "getGroupClusterSqlInterface".parse().unwrap(), template: btreeset! {} },
                        "update" => OperationConfig { operation_id: "updateGroupClusterSqlInterface".parse().unwrap(), template: btreeset! {} },
                    )),
                },
                "SampleDataset" => Component {
                    description: Some("Load sample data into your cluster.".to_string()),
                    actions: convert_args!(keys = String::from, btreemap!(
                        "progress" => OperationConfig { operation_id: "getGroupSampleDatasetLoad".parse().unwrap(), template: btreeset! {} },
                        "request" => OperationConfig { operation_id: "requestGroupSampleDatasetLoad".parse().unwrap(), template: btreeset! {} },
                    )),
                },
            )
        ),
    };
    assert_eq!(entity(&h, "Clusters", "Cluster"), &expected_cluster);

    let expected_slow = Entity {
        description: Some(
            "Review the slow queries the Performance Advisor identified.".to_string(),
        ),
        crud: Crud {
            list: Some(OperationConfig {
                operation_id: "listGroupProcessPerformanceAdvisorSlowQueryLogs"
                    .parse()
                    .unwrap(),
                template: btreeset! {},
            }),
            ..Crud::default()
        },
        actions: btreemap! {},
        components: btreemap! {},
    };
    assert_eq!(
        entity(&h, "Performance Advisor", "Slow Query Logs"),
        &expected_slow
    );
}
