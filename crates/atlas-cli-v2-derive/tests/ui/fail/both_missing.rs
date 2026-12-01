use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(spec = "a.yaml", hierarchy = "b.yaml")]
pub struct Cli;

fn main() {}
