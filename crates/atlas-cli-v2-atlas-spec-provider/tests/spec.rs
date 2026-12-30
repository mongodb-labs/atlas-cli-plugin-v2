//! End-to-end check that the real Atlas spec, cleaned and cached, converts
//! into a `Spec`. The models crate cannot host this test: it cannot depend on
//! the provider crate, which depends on it.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use atlas_cli_v2_atlas_spec_provider::{cache::Cache, downloader::UreqDownloader};
use openapiv3_resolve::openapiv3::OpenAPI;

/// Latest spec at the time of writing. Same pin as the cleanup tests in
/// `src/cleanup/mod.rs`, so all tests share one download and one cache entry.
const SPEC_SHA: &str = "e50dfbb28f9a661ee0ae04580a535da6575ab817";
/// Shared with the cleanup tests: outside `target/` so `cargo clean` keeps it.
const CACHE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/spec-cache");

#[test]
fn converts_the_real_cached_spec_into_a_spec() -> Result<()> {
    fs::create_dir_all(CACHE_DIR)?;
    let path = Cache::new(Box::new(UreqDownloader))
        .ensure_cached(Path::new(CACHE_DIR).to_path_buf(), SPEC_SHA.parse()?)?;

    let yaml = fs::read_to_string(&path)?;
    let openapi: OpenAPI = serde_saphyr::from_str(&yaml)?;
    let spec = atlas_cli_v2_models::spec::Spec::try_from(&openapi)?;

    // Compiling checks each schema against the 2020-12 meta-schema and follows
    // its references.
    for operation in spec.operations.values() {
        for version in operation.versions.values() {
            let bodies = version.response_bodies.values().flatten();
            for schema in version.request_body.iter().chain(bodies) {
                jsonschema::draft202012::new(schema.as_value())
                    .with_context(|| format!("invalid schema in {}", operation.operation_id))?;
            }
        }
    }

    Ok(())
}
