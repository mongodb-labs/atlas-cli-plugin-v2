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

//! Nickel request templates for Atlas CLI v2.
//!
//! [`Template::parse`] validates a Nickel source at runtime,
//! [`Template::parse_inputs`] converts raw `key=value` strings into typed inputs, and
//! [`Template::render`] evaluates the template with those inputs plus the optional
//! JSON collected from the command's flags and file.
//!
//! # Template contract
//!
//! Each template declares `operation_id`, `api_version`, and `input` as
//! `not_exported`, then exports `url_parameters`, `query_parameters`, and
//! `request`. Input fields use Nickel annotations plus `doc`, `default`, and
//! `optional` metadata; defaults are evaluated once, at parse time, with the
//! command input as an empty record, so they must not depend on the command's
//! flags or file content. A template that wants the command's flags and file
//! content imports it as a virtual file:
//!
//! ```nickel
//! let command_input = import "nickelfs://command_input.json" in
//! { ... }
//! ```
//!
//! [`Template::render`] registers that file with the collected JSON.
//!
//! # Runtime API
//!
//! Raw inputs are matched to the fields returned by [`Template::input`] by name.
//! Repeated keys supply multiple values to `Array String` fields in occurrence order.
//! The JSON collected from the command's flags and file is passed to
//! [`Template::render`] separately and registered as the
//! `nickelfs://command_input.json` virtual file; [`serde_json::Value::Null`]
//! means it was not provided and is registered as an empty record:
//!
//! ```rust
//! use atlas_cli_v2_templates::Template;
//!
//! let source = r#"
//! {
//!   operation_id | not_exported = "createCluster",
//!   api_version | not_exported = "2023-02-01",
//!   input | not_exported = {
//!     example | String | doc "a parameter used as an example" | default = "sensible-default",
//!     groupId | String | doc "groupId this request is about",
//!   },
//!   url_parameters = { groupId = input.groupId },
//!   query_parameters = {},
//!   request = { example = input.example },
//! }
//! "#;
//! let template = Template::parse(source)?;
//! let inputs = template.parse_inputs(&[
//!     "example=example".to_owned(),
//!     "groupId=group".to_owned(),
//! ])?;
//! let output = template.render(&inputs, &serde_json::Value::Null)?;
//! assert_eq!(output["url_parameters"]["groupId"], "group");
//! assert_eq!(output["request"]["example"], "example");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`Template::parse`], [`Template::parse_inputs`], and [`Template::render`] return
//! [`ParseError`], [`InputError`], and [`RenderError`] respectively, so each public
//! function exposes only the failures it can produce. The errors retain their underlying
//! Nickel, JSON, or input parsing errors as `source` values.

mod error;
mod input;
mod runtime;
mod template;

pub use error::{
    InputError, InputFieldValidationError, InputValueError, NickelProgramError, ParseError,
    ParseValidationError, RenderError,
};
pub use input::{InputField, InputType, TemplateInput};
pub use template::Template;
