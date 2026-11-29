//! Count this thread's allocations, not timings: concurrent feature builds must
//! not turn a component work regression into an invalid performance benchmark.
use sop_world::models::Model;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {
    static ALLOCATIONS:Cell<Option<usize>>=const {Cell::new(None)};
}
struct Counted;
fn count() {
    let _ = ALLOCATIONS.try_with(|n| {
        if let Some(value) = n.get() {
            n.set(Some(value + 1));
        }
    });
}
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, layout, size) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Counted = Counted;
#[test]
fn ready_evaluators_do_not_allocate_during_reordered_pose_sampling() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    for (name, avatar) in [("figures.glb", true), ("cars.glb", false)] {
        let model = Model::decode(&std::fs::read(root.join(name)).unwrap(), avatar).unwrap();
        let mut evaluator = model.evaluator();
        let bytes = evaluator.retained_bytes();
        // First use is included: initialization belongs to evaluator(), not an
        // accidental warm-up call hidden from the allocation count.
        ALLOCATIONS.with(|n| n.set(Some(0)));
        for i in 0..2048 {
            let k = if i % 2 == 0 { i } else { 2048 - i };
            let palette = model
                .evaluate(
                    &mut evaluator,
                    k as f64 * 0.013,
                    k as f64 * 0.007,
                    (i % 5) as f32 / 4.,
                )
                .unwrap();
            std::hint::black_box(palette);
        }
        let count = ALLOCATIONS.with(|n| n.replace(None).unwrap());
        assert_eq!(
            count, 0,
            "{name}: retained sampling allocated {count} times"
        );
        assert_eq!(evaluator.retained_bytes(), bytes);
    }
}
