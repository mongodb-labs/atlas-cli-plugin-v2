use atlas_cli_v2_models::spec::{Spec, SpecTryFromError};
use openapiv3_resolve::{ResolvedOpenAPI, openapiv3::OpenAPI};
use rstest::rstest;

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

#[rstest]
#[case::missing_xgen_sha("missing_xgen_sha")]
#[case::xgen_sha_not_a_string("xgen_sha_not_a_string")]
#[case::xgen_sha_invalid("xgen_sha_invalid")]
#[case::unsupported_verb("unsupported_verb")]
fn invalid_spec_is_rejected(#[case] fixture: &str) {
    insta::assert_snapshot!(fixture, convert(fixture).unwrap_err());
}
