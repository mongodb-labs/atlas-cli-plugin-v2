use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(spec_sha = "not-a-sha")]
pub struct Cli;

fn main() {}
