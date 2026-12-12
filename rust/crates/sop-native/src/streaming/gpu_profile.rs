//! Full-city accounting ceilings. The fixed renderer carve, worker, shape,
//! tile and job limits are independent of available system/device memory.
mod memory;
#[derive(Clone, Copy)]
pub(super) enum Profile {
    Historical,
    FullCity(memory::Plan),
}
impl Profile {
    pub(super) fn detect(r2: bool, adapter: Option<&wgpu::Adapter>) -> Self {
        if r2 {
            Self::FullCity(memory::Plan::detect(adapter))
        } else {
            Self::Historical
        }
    }
    pub(super) fn evidence(self) -> serde_json::Value {
        match self {
            Self::Historical => serde_json::Value::Null,
            Self::FullCity(p) => serde_json::json!(p),
        }
    }
    pub(super) const fn cpu(self) -> usize {
        match self {
            Self::Historical => 768 * 1024 * 1024,
            Self::FullCity(p) => p.cpu,
        }
    }
    pub(super) const fn bytes(self) -> usize {
        match self {
            Self::Historical => 1024 * 1024 * 1024,
            Self::FullCity(p) => p.gpu,
        }
    }
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::Historical => "native_1024mib",
            Self::FullCity(_) => "native_full_city_adaptive_v1",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, Cache};
    #[test]
    fn device_rebind_keeps_both_ledgers_and_rejects_partial_updates() {
        let mut cache = Cache::<()>::new(Budget {
            cpu_bytes: 256,
            gpu_bytes: 192,
            ..Default::default()
        })
        .unwrap();
        let cpu = cache.reserve_temporary_cpu(150).unwrap();
        let queued = cache.reserve_temporary_gpu(175).unwrap();
        for (c, g) in [(149, 512), (512, 174), (0, 0)] {
            assert!(cache.set_memory_limits(c, g).is_err());
            assert_eq!((cache.cpu_limit(), cache.gpu_capacity()), (256, 192));
        }
        cache.set_memory_limits(150, 175).unwrap();
        assert!(cache.owns_temporary_cpu(&cpu) && cache.owns_temporary_gpu(&queued));
        assert!(cache.reserve_temporary_cpu(1).is_none());
        assert!(cache.reserve_temporary_gpu(1).is_none());
        cache.set_memory_limits(300, 400).unwrap();
        assert_eq!((cache.cpu_headroom(), cache.gpu_limit()), (150, 225));
        drop((cpu, queued));
        assert_eq!((cache.cpu_headroom(), cache.gpu_limit()), (300, 400));
    }

    #[test]
    fn actual_r201_shadow_overlap_retains_every_owner_inside_named_native_profile() {
        // Immutable R201 F11 capture: full current cohort, real four RGBA16F
        // 2048 lamp maps, candidate aux and target. Sun/close maps are reused.
        const CARVE: usize = 124_339_780;
        const CURRENT: usize = 905_471_832;
        const LAMPS: usize = 85_983_232;
        const AUX: usize = 4_915_760;
        const TARGET: usize = 35_534_560;
        let old = Profile::Historical;
        assert_eq!((old.tag(), old.bytes()), ("native_1024mib", 1_073_741_824));
        let historical = Cache::<()>::new(Budget {
            gpu_bytes: old.bytes() - CARVE,
            ..Default::default()
        })
        .unwrap();
        let kept = historical.reserve_temporary_gpu(CURRENT).unwrap();
        assert!(historical.reserve_temporary_gpu(LAMPS).is_none());
        assert_eq!(
            kept.bytes(),
            CURRENT,
            "refusal never refunds the accepted scene"
        );
        let profile = Profile::FullCity(memory::Plan::fallback());
        assert_eq!(
            (profile.tag(), profile.bytes()),
            ("native_full_city_adaptive_v1", 1_342_177_280)
        );
        let capacity = profile.bytes() - CARVE;
        assert_eq!(capacity, 1_217_837_500);
        let cache = Cache::<()>::new(Budget {
            gpu_bytes: capacity,
            ..Default::default()
        })
        .unwrap();
        let current = cache.reserve_temporary_gpu(CURRENT).unwrap();
        let maps = cache.reserve_temporary_gpu(LAMPS).unwrap();
        let aux = cache.reserve_temporary_gpu(AUX).unwrap();
        let target = cache.reserve_temporary_gpu(TARGET).unwrap();
        assert_eq!(cache.gpu_limit(), 185_932_116);
        assert!(cache.reserve_temporary_gpu(cache.gpu_limit() + 1).is_none());
        // An unresolved submission retains all its actual owners. Cancellation
        // only returns them after the production Queue/lost-device path drops.
        let unresolved = (maps, aux, target);
        assert_eq!(cache.gpu_limit(), capacity - CURRENT - LAMPS - AUX - TARGET);
        drop(unresolved);
        assert_eq!(cache.gpu_limit(), capacity - CURRENT);
        assert_eq!(current.bytes(), CURRENT);
        drop(current);
        assert_eq!(cache.gpu_limit(), capacity);
    }
}
