use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(spec_sha = "not-a-sha", hierarchy = "../../../../crates/atlas-cli-v2-derive/tests/ui/fixtures/hierarchy.yaml")]
pub struct Cli;

fn main() {}
