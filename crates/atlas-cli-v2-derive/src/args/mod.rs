//! The arguments of `#[atlas_cli(...)]`.

use std::collections::BTreeSet;

use darling::FromMeta;

use file_contents::FileContents;
use spec_contents::SpecContents;

mod file_contents;
mod spec_contents;
mod string_set;

#[derive(FromMeta)]
pub struct Args {
    #[darling(rename = "spec_sha")]
    pub spec: SpecContents,
    pub hierarchy: FileContents,
    #[darling(default, with = string_set::from_meta)]
    pub excluded_operation_ids: BTreeSet<String>,
}
