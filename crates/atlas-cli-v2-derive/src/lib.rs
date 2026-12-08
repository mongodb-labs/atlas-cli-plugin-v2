#![forbid(unsafe_code)]
#![deny(clippy::allow_attributes, clippy::allow_attributes_without_reason)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::unimplemented,
        clippy::unreachable,
        clippy::unwrap_in_result,
        clippy::panic_in_result_fn,
        clippy::get_unwrap,
        clippy::string_slice,
        clippy::let_underscore_must_use,
        clippy::let_underscore_future,
        clippy::map_err_ignore,
        clippy::dbg_macro,
        clippy::print_stdout,
        clippy::print_stderr,
        clippy::fn_params_excessive_bools,
        clippy::struct_excessive_bools,
        clippy::wildcard_enum_match_arm,
        clippy::as_conversions
    )
)]

//! `#[atlas_cli(...)]` for the Atlas CLI.
//!
//! Dumb entry point: parse `#[atlas_cli(spec_sha = "...", hierarchy = "...")]`,
//! read the hierarchy file and the cached spec, hand them to `atlas-cli-codegen`, and append the returned
//! token stream to the annotated struct. All real logic lives in that crate.

use std::collections::BTreeSet;

use darling::{FromMeta, ast::NestedMeta};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::ItemStruct;

mod args;
mod cargo_env;
mod error_chain;
mod target_dir;

use args::Args;

#[proc_macro_attribute]
pub fn atlas_cli(args: TokenStream, input: TokenStream) -> TokenStream {
    atlas_cli_inner(args.into(), input.into())
        .unwrap_or_else(darling::Error::write_errors)
        .into()
}

fn atlas_cli_inner(args: TokenStream2, input: TokenStream2) -> darling::Result<TokenStream2> {
    let item = syn::parse2::<ItemStruct>(input)?;
    let args = Args::from_list(&NestedMeta::parse_meta_list(args)?)?;

    // TODO: remove this dummy implementation and implement the codegen crate
    let cli = CLIDummy::from_config(
        args.spec_sha.as_str(),
        args.hierarchy.as_str(),
        &CLIDummyCodegenOptions {
            excluded_operation_ids: args.excluded_operation_ids,
        },
    )
    .map_err(|error| darling::Error::custom(error).with_span(&item.ident))?;

    // TODO: remove this dummy implementation and implement the codegen crate
    let generated = atlas_cli_codegen_to_tokens(&cli);
    Ok(quote! {
        #item
        #generated
    })
}

// TODO: remove this dummy implementation and implement the codegen crate
struct CLIDummy;
impl CLIDummy {
    fn from_config(
        _spec_yaml: &str,
        _hierarchy_yaml: &str,
        _options: &CLIDummyCodegenOptions,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(CLIDummy)
    }
}

// TODO: remove this dummy implementation and implement the codegen crate
struct CLIDummyCodegenOptions {
    #[expect(unused, reason = "dummy until the codegen crate lands")]
    excluded_operation_ids: BTreeSet<String>,
}

// TODO: remove this dummy implementation and implement the codegen crate
fn atlas_cli_codegen_to_tokens(_ir: &CLIDummy) -> TokenStream2 {
    quote! {}
}
