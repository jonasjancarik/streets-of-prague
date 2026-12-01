// Reuse the genuine owned-car CPU fixture and module inventory. No native/GPU
// scene is launched; the helper's optional actual-cache test checks planning.
include!("presentation_bodies.rs");
#[allow(dead_code)]
#[path = "../src/native_controlled_view.rs"]
mod native_controlled_view;
