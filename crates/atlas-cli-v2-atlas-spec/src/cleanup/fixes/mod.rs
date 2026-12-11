//! The cleanup steps. Each fix lives in its own file and is listed in [`all`].

mod all_of_redundant_type;

use super::Fix;

pub use all_of_redundant_type::AllOfRedundantType;

/// All cleanup steps, in the order they run.
pub fn all() -> Vec<Box<dyn Fix>> {
    vec![Box::new(AllOfRedundantType)]
}
