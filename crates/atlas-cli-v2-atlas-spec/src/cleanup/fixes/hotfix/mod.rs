//! Temporary fixes for problems in the Atlas spec that are tracked in a ticket.
//!
//! Unlike the other fixes, a hotfix does not rewrite a construct into an equivalent
//! one. It works around a bug in the spec itself and goes away once the ticket is
//! done. Each hotfix names its ticket in its doc comment. When the ticket is
//! resolved, delete the hotfix and its entry in [`all`].

mod alibaba;

use crate::cleanup::Fix;

pub use alibaba::RemoveAlibaba;

/// All hotfixes. They run before every other fix, so those only see the spec
/// without the problem.
pub fn all() -> Vec<Box<dyn Fix>> {
    vec![Box::new(RemoveAlibaba)]
}
