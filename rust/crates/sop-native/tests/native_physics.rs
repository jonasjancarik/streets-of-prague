//! R1 CPU child, intentionally not a production Main module declaration.
#![cfg(feature = "rapier-physics")]
#[allow(dead_code)]
#[path = "../src/native_physics/mod.rs"]
mod native_physics;
