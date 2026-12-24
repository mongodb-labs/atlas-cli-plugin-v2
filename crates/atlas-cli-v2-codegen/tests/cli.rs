//! Builds the IR from a spec and a hierarchy, through the public API.

use atlas_cli_v2_codegen::Config;
use atlas_cli_v2_codegen::ir::Cli;
use atlas_cli_v2_models::hierarchy::Hierarchy;
use atlas_cli_v2_models::spec::Spec;
use openapiv3_resolve::openapiv3::OpenAPI;

#[test]
fn builds_the_cli() {
    let openapi: OpenAPI = serde_saphyr::from_str(include_str!("fixtures/spec.yaml")).unwrap();
    let spec = Spec::try_from(&openapi).unwrap();
    let hierarchy: Hierarchy =
        serde_saphyr::from_str(include_str!("fixtures/hierarchy.yaml")).unwrap();
    let config = Config {
        excluded_operation_ids: ["getSystemStatus".parse().unwrap()].into(),
    };

    let cli = Cli::try_new(&spec, &hierarchy, &config).unwrap();

    insta::assert_debug_snapshot!(cli);
}
