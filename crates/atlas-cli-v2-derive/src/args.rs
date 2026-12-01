//! The arguments of `#[atlas_cli(...)]`.

// darling's `FromMeta` derive expands to `unreachable!`, which the crate denies.
#![cfg_attr(
    not(test),
    expect(clippy::unreachable, reason = "emitted by darling's derive")
)]

use std::collections::BTreeSet;

use crate::{file_contents::FileContents, string_set};
use darling::FromMeta;

#[derive(FromMeta)]
pub struct Args {
    pub spec: FileContents,
    pub hierarchy: FileContents,
    #[darling(default, with = string_set::from_meta)]
    pub excluded_operation_ids: BTreeSet<String>,
}
