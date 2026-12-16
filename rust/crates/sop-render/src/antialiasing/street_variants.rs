//! Independent, pre-funded material variants. Assign each expensive pipeline
//! once, keeping its original slot even when different shaders compile at
//! very different rates. Every worker owns its own wgpu error scopes.
use anyhow::Result;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) const LANES: usize = 4;
#[cfg(not(target_arch = "wasm32"))]
fn split<const N: usize, T: Send + Sync, E: Send>(
    lanes: usize,
    first_group: usize,
    build: impl Fn(usize) -> T + Sync,
    worker: impl Fn(&mut dyn FnMut()) -> E + Sync,
) -> ([T; N], Vec<E>) {
    use std::sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    };
    let grouped = first_group.min(N).saturating_sub(1);
    let lanes = lanes.min(N - grouped).min(LANES);
    if lanes < 2 {
        return (std::array::from_fn(build), Vec::new());
    }
    let slots: [OnceLock<T>; N] = std::array::from_fn(|_| OnceLock::new());
    let next = AtomicUsize::new(0);
    let fill = || loop {
        let job = next.fetch_add(1, Ordering::Relaxed);
        if job >= N - grouped {
            break;
        }
        let end = job + grouped;
        let start = if job == 0 { 0 } else { end };
        for (offset, slot) in slots[start..=end].iter().enumerate() {
            assert!(slot.set(build(start + offset)).is_ok());
        }
    };
    let checks = std::thread::scope(|scope| {
        let mut jobs = Vec::with_capacity(lanes - 1);
        for _ in 1..lanes {
            let Ok(job) = std::thread::Builder::new()
                .name("sop-pipelines".into())
                .spawn_scoped(scope, || {
                    let mut drain = fill;
                    worker(&mut drain)
                })
            else {
                // All outstanding slots stay in the shared queue.
                break;
            };
            jobs.push(job);
        }
        fill();
        jobs.into_iter()
            .map(|job| job.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    (
        slots.map(|slot| slot.into_inner().expect("complete pipeline range")),
        checks,
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prepare<const N: usize, T: Send + Sync, E: Send>(
    renderer: &crate::Renderer,
    build: impl Fn(usize) -> T + Sync,
    pop: impl Fn(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E + Sync,
) -> ([T; N], Vec<E>) {
    prepare_on(&renderer.adapter, &renderer.device, build, pop)
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn lanes(adapter: &wgpu::Adapter) -> usize {
    if adapter.get_info().backend == wgpu::Backend::Dx12 {
        std::thread::available_parallelism().map_or(1, |n| n.get() / 2).min(LANES)
    } else {
        1
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn pair<A, B: Send>(main: impl FnOnce() -> A, other: impl Fn() -> B + Sync) -> (A,B) {
    std::thread::scope(|scope| {
        let job=std::thread::Builder::new().name("sop-landmarks".into()).spawn_scoped(scope,&other);
        let a=main();
        let b=match job {
            Ok(j)=>j.join().unwrap_or_else(|p|std::panic::resume_unwind(p)),
            Err(_)=>other(),
        };
        (a,b)
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prepare_on<const N: usize, T: Send + Sync, E: Send>(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    build: impl Fn(usize) -> T + Sync,
    pop: impl Fn(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E + Sync,
) -> ([T; N], Vec<E>) {
    grouped_on(adapter, device, 1, build, pop)
}

// DX12 looks up compiled stages before compiling outside the cache lock.
// Finish the opaque variant before glass requests the same VS and FS.
// Lights have independent entries and can still compile alongside them.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn body_first<const N: usize, T: Send + Sync, E: Send>(
    renderer: &crate::Renderer,
    build: impl Fn(usize) -> T + Sync,
    pop: impl Fn(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E + Sync,
) -> ([T; N], Vec<E>) {
    grouped_on(&renderer.adapter, &renderer.device, 2, build, pop)
}

#[cfg(target_arch = "wasm32")]
pub(crate) use prepare as body_first;

#[cfg(not(target_arch = "wasm32"))]
fn grouped_on<const N: usize, T: Send + Sync, E: Send>(
    adapter: &wgpu::Adapter,
    device: &wgpu::Device,
    first_group: usize,
    build: impl Fn(usize) -> T + Sync,
    pop: impl Fn(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E + Sync,
) -> ([T; N], Vec<E>) {
    split(lanes(adapter), first_group, build, |run| {
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let check = device.push_error_scope(wgpu::ErrorFilter::Validation);
        run();
        pop(check, memory)
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn prepare<const N: usize, T, E>(
    _: &crate::Renderer,
    build: impl Fn(usize) -> T,
    _: impl FnOnce(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E,
) -> ([T; N], Vec<E>) {
    (std::array::from_fn(build), Vec::new())
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn prepare_on<const N: usize, T, E>(
    _: &wgpu::Adapter,
    _: &wgpu::Device,
    build: impl Fn(usize) -> T,
    _: impl FnOnce(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E,
) -> ([T; N], Vec<E>) {
    (std::array::from_fn(build), Vec::new())
}

pub(crate) fn pop(
    check: wgpu::ErrorScopeGuard,
    memory: wgpu::ErrorScopeGuard,
) -> impl Future<Output = Result<()>> {
    // Pop synchronously on the compiling thread. Only the futures cross.
    let check = check.pop();
    let memory = memory.pop();
    async move {
        let (validation, oom) = (check.await, memory.await);
        anyhow::ensure!(
            validation.is_none() && oom.is_none(),
            "material pipeline preparation failed: {validation:?} {oom:?}"
        );
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    #[test]
    fn paired_materials_preserve_independent_results_and_order() {
        for failed in [0,1,2,3] {
            let run=|bit|if failed&bit==0 {Ok(bit)} else {Err(bit)};
            let (a,b)=super::pair(||run(1),||run(2));
            assert_eq!((a,b),(run(1),run(2)));
        }
    }

    #[test]
    fn glass_observes_completed_body_on_the_same_lane() {
        for lanes in [1, 2, 4, 8] {
            let body = std::sync::OnceLock::new();
            let (passes, workers): ([usize; 4], _) = super::split(
                lanes,
                2,
                |slot| {
                    let thread = std::thread::current().id();
                    match slot {
                        0 => body.set(thread).unwrap(),
                        1 => assert_eq!(body.get(), Some(&thread)),
                        _ => {}
                    }
                    slot
                },
                |work| work(),
            );
            assert_eq!(passes, [0, 1, 2, 3]);
            assert!(workers.len() <= 2);
        }
    }

    #[test]
    fn exact_slot_order_once_with_or_without_worker() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        for lanes in [0, 1, 2, 3, 4, 8, 24] {
            let counts = [const { AtomicUsize::new(0) }; 23];
            let (out, check): ([usize; 23], _) = super::split(
                lanes,
                1,
                |i| {
                    counts[i].fetch_add(1, Ordering::Relaxed);
                    i
                },
                |work| {
                    work();
                    19
                },
            );
            assert_eq!(out, std::array::from_fn(|i| i));
            assert!(counts.into_iter().all(|n| n.into_inner() == 1));
            assert!(check.len() <= lanes.min(4usize).saturating_sub(1));
            for value in check {
                assert!(lanes >= 2);
                assert_eq!(value, 19);
            }
        }
    }
}
