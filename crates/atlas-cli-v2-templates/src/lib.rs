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

//! Built-in Nickel request templates for Atlas CLI v2.
//!
//! Templates are native Nickel files under `templates/`. At build time, the crate
//! validates their metadata and generates typed Rust inputs and render methods.
//! At runtime, those methods evaluate the embedded Nickel source with the supplied
//! input values.
//!
//! # Template contract
//!
//! Each template declares `operation_id`, `api_version`, and `input` as
//! `not_exported`, then exports `url_parameters`, `query_parameters`, and
//! `request`. Input fields use Nickel annotations plus `doc`, `default`, and
//! `optional` metadata.
//!
//! # Generated API
//!
//! For `templates/example/example.ncl`, the generated API is used as:
//!
//! ```rust
//! use atlas_cli_v2_templates::create_cluster::{ExampleInput, render_example};
//!
//! let input = ExampleInput {
//!     example: "example".to_owned(),
//!     group_id: "group".to_owned(),
//!     limit: None,
//!     count: 1,
//!     backup: false,
//!     tags: vec![],
//!     tier: "M2".to_owned(),
//! };
//! let output = render_example(input)?;
//! let output_json = serde_json::to_value(&output).expect("template output is JSON");
//! assert_eq!(output_json["url_parameters"]["groupId"], "group");
//! assert_eq!(output_json["request"]["example"], "example");
//! # Ok::<(), atlas_cli_v2_templates::TemplateError>(())
//! ```
//!
//! The returned [`TemplateOutput`] contains the three request components. Errors
//! in template syntax or metadata fail the build; input-dependent evaluation
//! errors are returned as [`TemplateError`].

mod error;
mod output;
mod runtime;

pub use error::TemplateError;
pub use output::TemplateOutput;

pub(crate) use runtime::{input_to_map, render_source};

include!(concat!(env!("OUT_DIR"), "/template_module.rs"));

#[cfg(test)]
#[path = "../build.rs"]
mod build;
