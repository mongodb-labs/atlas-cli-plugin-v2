use atlas_cli_v2_derive::atlas_cli;

#[atlas_cli(
    spec = "../../../../crates/atlas-cli-v2-derive/tests/ui/fixtures/spec.yaml",
    hierarchy = "../../../../crates/atlas-cli-v2-derive/tests/ui/fixtures/hierarchy.yaml",
    excluded_operation_ids = ["createGroup"],
)]
pub struct Cli {
    pub x: u8,
}

fn main() {}
