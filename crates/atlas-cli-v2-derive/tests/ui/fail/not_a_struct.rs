use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(spec = "../../../../crates/atlas-cli-v2-derive/tests/ui/fixtures/spec.yaml", hierarchy = "../../../../tests/ui/fixtures/hierarchy.yaml")]
fn cli() {}

fn main() {}
