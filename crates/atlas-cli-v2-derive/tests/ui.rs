//! Compile tests for `#[atlas_cli(...)]`.
//!
//! trybuild compiles each case from its own generated crate, so
//! `CARGO_MANIFEST_DIR` is `target/tests/trybuild/atlas-cli-v2-derive` and the
//! hierarchy fixtures are addressed relative to that. The spec is seeded into
//! the cache under trybuild's target directory, so the pass case downloads nothing.

use std::{fs, path::Path};

const SHA: &str = "d702ab1a2b3c4d5e6f708192a3b4c5d6e7f80912";

#[test]
fn ui() {
    seed_spec_cache();
    let cases = trybuild::TestCases::new();
    cases.pass("tests/ui/pass/*.rs");
    cases.compile_fail("tests/ui/fail/*.rs");
}

fn seed_spec_cache() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cache = root.join("../../target/tests/trybuild/atlas-spec");
    fs::create_dir_all(&cache).unwrap();
    fs::copy(
        root.join("tests/ui/fixtures/spec.yaml"),
        cache.join(format!("{SHA}.yaml")),
    )
    .unwrap();
}
