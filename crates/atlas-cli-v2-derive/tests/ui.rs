//! Compile tests for `#[atlas_cli(...)]`.
//!
//! trybuild compiles each case from its own generated crate, so
//! `CARGO_MANIFEST_DIR` is `target/tests/trybuild/atlas-cli-v2-derive` and the
//! fixtures are addressed relative to that.

#[test]
fn ui() {
    let cases = trybuild::TestCases::new();
    cases.pass("tests/ui/pass/*.rs");
    cases.compile_fail("tests/ui/fail/*.rs");
}
