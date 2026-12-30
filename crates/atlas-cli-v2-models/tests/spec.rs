use atlas_cli_v2_models::spec::{Spec, SpecTryFromError};
use atlas_cli_v2_models::versioned_mediatype::MediaType;
use openapiv3_resolve::openapiv3::OpenAPI;
use rstest::rstest;

fn convert(fixture: &str) -> Result<Spec, SpecTryFromError> {
    let path = format!(
        "{}/tests/fixtures/spec/{fixture}.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let yaml = std::fs::read_to_string(path).unwrap();
    let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();

    Spec::try_from(&openapi)
}

#[test]
fn spec_without_operations_keeps_the_xgen_sha() {
    insta::assert_json_snapshot!(convert("no_operations").unwrap());
}

#[test]
fn converts_an_atlas_style_spec_with_operations() {
    insta::assert_json_snapshot!(convert("three_operations").unwrap());
}

#[rstest]
#[case::schema_first("two_2xx_responses")]
#[case::schemaless_first("two_2xx_responses_schemaless_first")]
fn keeps_the_schema_of_a_2xx_response_that_a_schemaless_one_shares_the_media_type_of(
    #[case] fixture: &str,
) {
    let spec = convert(fixture).unwrap();
    let operation = spec.operations.values().next().unwrap();
    let version = operation.versions.values().next().unwrap();

    assert_eq!(
        version.response_bodies.keys().copied().collect::<Vec<_>>(),
        [MediaType::Json]
    );
    assert_eq!(
        version
            .response_bodies
            .values()
            .next()
            .unwrap()
            .clone()
            .map(|schema| schema.to_value()),
        Some(serde_json::json!({"type": "object"}))
    );
}

#[test]
fn rejects_a_missing_xgen_sha() {
    assert!(matches!(
        convert("missing_xgen_sha"),
        Err(SpecTryFromError::MissingXgenSha)
    ));
}

#[test]
fn rejects_an_xgen_sha_that_is_not_a_string() {
    assert!(matches!(
        convert("xgen_sha_not_a_string"),
        Err(SpecTryFromError::XgenShaNotAString)
    ));
}

#[test]
fn rejects_an_invalid_xgen_sha() {
    assert!(matches!(
        convert("xgen_sha_invalid"),
        Err(SpecTryFromError::InvalidXgenSha(_))
    ));
}

#[test]
fn rejects_an_unsupported_verb() {
    assert!(matches!(
        convert("unsupported_verb"),
        Err(SpecTryFromError::UnsupportedVerb(_))
    ));
}

#[test]
fn rejects_a_response_that_references_a_missing_component() {
    assert!(matches!(
        convert("missing_response_component"),
        Err(SpecTryFromError::Unresolvable(_))
    ));
}
