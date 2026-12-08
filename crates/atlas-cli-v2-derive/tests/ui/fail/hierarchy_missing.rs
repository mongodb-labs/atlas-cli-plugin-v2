use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(spec_sha = "not-a-sha", hierarchy = "missing.yaml")]
pub struct Cli;

fn main() {}
