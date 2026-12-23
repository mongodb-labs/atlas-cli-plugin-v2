use atlas_cli_v2_models::hierarchy::OperationConfig;
use atlas_cli_v2_models::operation_id::OperationId;
use atlas_cli_v2_models::spec::Spec;
use openapiv3_resolve::openapiv3::OpenAPI;
use serde::de::DeserializeOwned;

pub(crate) fn yaml<T: DeserializeOwned>(yaml: &str) -> T {
    serde_saphyr::from_str(yaml).unwrap()
}

pub(crate) fn spec() -> Spec {
    let openapi: OpenAPI = yaml(include_str!("../tests/fixtures/spec.yaml"));
    Spec::try_from(&openapi).unwrap()
}

pub(crate) fn slot(operation_id: &str) -> OperationConfig {
    OperationConfig::from(operation_id.parse::<OperationId>().unwrap())
}
