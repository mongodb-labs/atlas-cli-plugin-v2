use atlas_cli_v2_models::spec::{Spec, SpecTryFromError};
use openapiv3_resolve::{ResolvedOpenAPI, openapiv3::OpenAPI};

fn convert(fixture: &str) -> Result<Spec, SpecTryFromError> {
    let path = format!(
        "{}/tests/fixtures/spec/{fixture}.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let yaml = std::fs::read_to_string(path).unwrap();
    let openapi: OpenAPI = serde_saphyr::from_str(&yaml).unwrap();
    let resolved = ResolvedOpenAPI::try_from(&openapi).unwrap();

    Spec::try_from(&resolved)
}

#[test]
fn spec_without_operations_keeps_the_xgen_sha() {
    insta::assert_json_snapshot!(convert("no_operations").unwrap());
}

#[test]
fn converts_an_atlas_style_spec_with_operations() {
    insta::assert_json_snapshot!(convert("three_operations").unwrap());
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
