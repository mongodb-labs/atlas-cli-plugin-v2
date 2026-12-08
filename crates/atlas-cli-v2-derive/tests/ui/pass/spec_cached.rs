use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(
    spec_sha = "d702ab1a2b3c4d5e6f708192a3b4c5d6e7f80912",
    hierarchy = "../../../../crates/atlas-cli-v2-derive/tests/ui/fixtures/hierarchy.yaml",
    excluded_operation_ids = ["createGroup"],
)]
pub struct Cli;

fn main() {}
