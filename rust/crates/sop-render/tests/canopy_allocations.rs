//! CPU transform allocations only. GPU resource lifetime is an integrated gate.
use sop_render::canopy::CanopyUniform;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static COUNT:Cell<Option<usize>>=const {Cell::new(None)};}
struct Counted;
fn count() {
    let _ = COUNT.try_with(|n| {
        if let Some(v) = n.get() {
            n.set(Some(v + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
#[test]
fn first_and_reordered_inflation_transforms_allocate_zero_times() {
    COUNT.with(|n| n.set(Some(0)));
    for i in 0..2048 {
        let phase = if i % 2 == 0 { i } else { 2048 - i };
        let inflation = (phase % 101) as f32 / 100.;
        let model = [
            [0.55 + 0.45 * inflation, 0., 0., 0.],
            [0., 0.8 + 0.2 * inflation, 0., 0.],
            [0., 0., 0.2 + 0.8 * inflation, 0.],
            [12., 43., -4., 1.],
        ];
        std::hint::black_box(CanopyUniform::new(model).unwrap());
    }
    let count = COUNT.with(|n| n.replace(None).unwrap());
    assert_eq!(count, 0);
}
