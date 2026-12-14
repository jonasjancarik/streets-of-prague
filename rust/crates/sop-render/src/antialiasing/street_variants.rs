//! Independent, pre-funded street and actor material variants. Return the original
//! slot order even when the second half finishes first. Each worker owns
//! its own wgpu scopes, and installation still waits for both scopes.
use anyhow::Result;

#[cfg(not(target_arch = "wasm32"))]
fn split<const N: usize, T: Send, E: Send>(
    concurrent: bool,
    build: impl Fn(usize) -> T + Sync,
    worker: impl FnOnce(&mut dyn FnMut()) -> E + Send,
) -> ([T; N], Option<E>) {
    if !concurrent || N < 2 {
        return (std::array::from_fn(build), None);
    }
    let mut second: [Option<T>; N] = std::array::from_fn(|_| None);
    let at = N / 2;
    let (mut first, errors) = std::thread::scope(|scope| {
        let make = &build;
        let tail = &mut second[at..];
        let job = std::thread::Builder::new()
            .name("sop-pipelines".into())
            .spawn_scoped(scope, move || {
                worker(&mut || {
                    for (offset, slot) in tail.iter_mut().enumerate() {
                        *slot = Some(make(at + offset));
                    }
                })
            })
            .ok();
        let limit = if job.is_some() { at } else { N };
        let first: [Option<T>; N] = std::array::from_fn(|i| (i < limit).then(|| build(i)));
        (
            first,
            job.map(|j| j.join().unwrap_or_else(|p| std::panic::resume_unwind(p))),
        )
    });
    let slots = std::array::from_fn(|i| {
        first[i]
            .take()
            .or_else(|| second[i].take())
            .expect("complete pipeline range")
    });
    (slots, errors)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prepare<const N: usize, T: Send, E: Send>(
    renderer: &crate::Renderer,
    build: impl Fn(usize) -> T + Sync,
    pop: impl FnOnce(wgpu::ErrorScopeGuard, wgpu::ErrorScopeGuard) -> E + Send,
) -> ([T; N], Option<E>) {
    let enable = renderer.adapter.get_info().backend == wgpu::Backend::Dx12
        && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 4);
    let device = &renderer.device;
    split(enable, build, move |run| {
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
) -> ([T; N], Option<E>) {
    (std::array::from_fn(build), None)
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
    fn exact_slot_order_once_with_or_without_worker() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        for enable in [false, true] {
            let counts = [const { AtomicUsize::new(0) }; 23];
            let (out, check): ([usize; 23], _) = super::split(
                enable,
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
            if let Some(value) = check {
                assert!(enable);
                assert_eq!(value, 19);
            }
        }
    }
}
