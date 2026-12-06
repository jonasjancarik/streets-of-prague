//! Native compatibility API for the single shared Source constructor receipt.
pub use sop_app::persistence::constructor::{Pending,Choice};
pub(super) use sop_app::persistence::constructor::replacement;
#[cfg(test)]
use {std::sync::Arc,sop_core::{network::GraphBudget,random::SessionRandom,vehicle::FourWheelClass},sop_app::persistence::SavePatch};
#[cfg(test)] const CHOICE_BYTES:usize=Choice::allocation_bytes();
#[cfg(test)] const INLINE_BYTES:usize=5*std::mem::size_of::<usize>();
#[cfg(test)]
#[path="constructor_tests.rs"]
mod tests;
