//! Native cold transport. Each bank below builds exactly two pipeline
//! variants. Only pair independently funded banks on four-lane DX12 hosts.
//! Borrow the renderer until both workers return, then install on main.
use sop_render::Renderer;

pub(super) fn available(renderer: &Renderer) -> bool {
    renderer.adapter.get_info().backend == wgpu::Backend::Dx12
        && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 8)
}

pub(super) fn prepare<A, B: Send>(
    first: impl FnOnce() -> A,
    second: Option<impl Fn() -> B + Sync>,
) -> (A, Option<B>) {
    let Some(second) = second else {
        return (first(), None);
    };
    std::thread::scope(|scope| {
        let job = std::thread::Builder::new()
            .name("sop-transport".into())
            .spawn_scoped(scope, &second);
        let a = first();
        let b = match job {
            Ok(j) => j.join().unwrap_or_else(|p| std::panic::resume_unwind(p)),
            Err(_) => second(),
        };
        (a, Some(b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn both_results_join_once_even_when_either_bank_fails() {
        for left in [Ok(2), Err("primary")] {
            for right in [Ok(3), Err("companion")] {
                let calls = AtomicUsize::new(0);
                let actual = prepare(
                    || {
                        calls.fetch_add(1, Ordering::Relaxed);
                        left
                    },
                    Some(|| {
                        calls.fetch_add(2, Ordering::Relaxed);
                        right
                    }),
                );
                assert_eq!(actual, (left, Some(right)));
                assert_eq!(calls.load(Ordering::Relaxed), 3);
            }
        }
        assert_eq!(prepare(|| 5, None::<fn() -> usize>), (5, None));
    }
}
