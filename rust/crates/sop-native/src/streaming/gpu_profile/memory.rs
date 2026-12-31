//! Sample at device binding and at bounded pressure checks. Free memory is not a reservation.
const MIB: u64 = 1024 * 1024;
// Only a 32-bit process has a separate address-space constraint. On
// 64-bit the OS sample / driver budget and explicit overrides set the limits.
const ADDRESS_MIB: Option<u64> = if usize::BITS < 64 { Some(2048) } else { None };
const FALLBACK_CPU: u64 = 2048 * MIB;
const FALLBACK_GPU: u64 = 1280 * MIB;
// Keep room for uploads and untracked driver allocations between samples.
const GPU_RESERVE: u64 = 256 * MIB;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub(crate) struct Ram {
    total: u64,
    available: u64,
}
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub(crate) struct Local {
    dedicated: u64,
    budget: u64,
    usage: u64,
}
/// Inputs that cannot be recovered from RAM and adapter counters. Keep them
/// with the sample, including while a smaller plan waits for live owners.
#[derive(Debug, Clone, Copy, serde::Serialize)]
struct Policy {
    version: u8,
    windows_commit_bytes: Option<u64>,
    mac_normal_pressure: bool,
    caps_mib: [Option<u64>; 2],
    // Only for adapters without a budget counter. This is the price
    // of outstanding required work, never part of measured usage.
    #[serde(skip_serializing_if = "Option::is_none")]
    gpu_request_bytes: Option<u64>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            version: 3,
            windows_commit_bytes: None,
            mac_normal_pressure: false,
            caps_mib: [None; 2],
            gpu_request_bytes: None,
        }
    }
}
impl Policy {
    fn with_caps(mut self, cpu: Option<&str>, gpu: Option<&str>) -> Self {
        self.caps_mib = [cpu, gpu].map(|input| {
            let bytes = sop_world::streaming::capped_bytes(usize::MAX, input);
            (bytes != usize::MAX).then_some(bytes as u64 / MIB)
        });
        self
    }

    fn caps(self) -> [u64; 2] {
        self.caps_mib.map(|cap| {
            cap.into_iter().chain(ADDRESS_MIB).min().map_or(u64::MAX, |mib| mib * MIB)
        })
    }
}

/// A unified adapter borrows from one physical pool. Divide only the
/// remaining headroom 60/40, returning unused shares to the other side.
/// When the pool contracts below live claims, reclaim proportionally.
fn split_pool(pool: u64, charged: [u64; 2], cpu_cap: u64, gpu_cap: u64) -> (u64, u64) {
    let c = u128::from(charged[0].min(cpu_cap));
    let g = u128::from(charged[1].min(gpu_cap));
    let available = u128::from(pool);
    let preferred = if available >= c + g {
        c + (available - c - g) * 3 / 5
    } else {
        available * c / (c + g)
    };
    let cpu = cpu_cap.min((preferred as u64).max(pool.saturating_sub(gpu_cap)));
    (cpu, gpu_cap.min(pool - cpu))
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub(crate) struct Plan {
    ram: Option<Ram>,
    local: Option<Local>,
    pub(super) shared: bool,
    charged: [u64; 2],
    max_mib: Option<u64>,
    policy: Policy,
    pub(super) cpu: usize,
    pub(super) gpu: usize,
}

impl Plan {
    #[cfg(test)]
    pub(super) fn fallback() -> Self {
        Self::choose(None, None, false)
    }
    #[cfg(all(test, target_pointer_width = "64"))]
    pub(super) fn discrete(cpu_gib: u64, gpu_gib: u64) -> Self {
        let gib = 1024 * MIB;
        Self::choose(
            Some(Ram { total: 128 * gib, available: (cpu_gib + 3) * gib }),
            Some(Local { dedicated: 48 * gib, budget: gpu_gib * gib + GPU_RESERVE, usage: 0 }),
            true,
        )
    }

    #[cfg(test)]
    fn choose(ram: Option<Ram>, local: Option<Local>, discrete: bool) -> Self {
        Self::refresh(ram, local, discrete, [0, 0])
    }
    #[cfg(test)]
    fn refresh(ram: Option<Ram>, local: Option<Local>, discrete: bool, charged: [u64; 2]) -> Self {
        Self::budget(ram, local, discrete, charged, Policy::default())
    }
    fn budget(
        ram: Option<Ram>, local: Option<Local>, discrete: bool,
        charged: [u64; 2], policy: Policy,
    ) -> Self {
        // Never add advertised shared GPU memory to physical RAM. Even
        // unidentified adapters share one pool until proven discrete.
        let shared = !discrete || local.is_none_or(|l| l.dedicated == 0);
        let [cpu_cap, gpu_cap] = policy.caps();
        let mut cpu = cpu_cap.min(FALLBACK_CPU);
        let mut gpu = gpu_cap.min(FALLBACK_GPU);
        if let Some(l) = local {
            // The driver's usage already includes resident cache allocations.
            // Never credit more than the reported usage, even with queued work.
            let free = l.budget.saturating_sub(l.usage.saturating_sub(charged[1]));
            let usable = if shared { free } else { free.min(l.dedicated) };
            let cap = if shared && ram.is_none() { gpu } else { gpu_cap };
            gpu = cap.min(usable.saturating_sub(GPU_RESERVE));
        }
        if let Some(r) = ram {
            // Allow the rest of the system, non-cache game data and new work
            // some room between probes. Bound the reserve itself so a
            // large installed capacity cannot strand usable free memory.
            let reserve = (r.total / 8).clamp(2048 * MIB, 3072 * MIB);
            let mut available = r.available;
            let mut held = charged[0];
            if shared {
                if let Some(commit) = policy.windows_commit_bytes {
                    available = available.min(commit);
                }
                held = held.saturating_add(charged[1].min(local.map_or(0, |l| l.usage)));
            }
            // A stable working set must not shrink its own allowance on
            // every probe. Only count observed usage and never add shared
            // video memory to the physical total.
            let own = held.min(r.total.saturating_sub(r.available));
            let mut pool = available.saturating_add(own).saturating_sub(reserve);
            if shared {
                // File-backed pages can depress the free count on Metal
                // during compilation. This single floor (including cold
                // startup) disappears when macOS reports memory pressure.
                if policy.mac_normal_pressure && local.is_none_or(|l| l.dedicated == 0) {
                    pool = pool.max(r.total / 4);
                }
                let mut claims = charged;
                if local.is_none() {
                    // Without a driver counter, start small. Let a required
                    // upload borrow only its actual quote from verified RAM.
                    // Never assume a fraction of RAM is dedicated VRAM, or
                    // add an unpaid quote back to the free memory reading.
                    let quote = charged[1].saturating_add(policy.gpu_request_bytes.unwrap_or(0));
                    let required = quote.saturating_add(MIB - 1) / MIB * MIB;
                    gpu = gpu_cap.min(FALLBACK_GPU.max(required));
                    let spare = pool.saturating_sub(charged[0]);
                    claims[1] = charged[1].max(required.min(spare));
                }
                (cpu, gpu) = split_pool(pool, claims, cpu_cap, gpu);
            } else {
                cpu = cpu_cap.min(pool);
                // Leave commit for two full workers plus 256 MiB.
                if let Some(commit) = policy.windows_commit_bytes {
                    cpu = cpu.min(commit.saturating_add(own).saturating_sub(1024 * MIB));
                }
            }
        }
        let whole_mib = |n: u64| (n / MIB * MIB) as usize;
        Self {
            ram, local, shared, charged, policy,
            max_mib: ADDRESS_MIB,
            cpu: whole_mib(cpu),
            gpu: whole_mib(gpu),
        }
    }

    /// Keep a replayable active plan while one independent ledger waits
    /// for a worker or a GPU queue fence. A shared pool must resize as one.
    pub(super) fn with_discrete_gpu(mut self, other: Self) -> Self {
        debug_assert!(!self.shared && !other.shared);
        self.local = other.local;
        self.charged[1] = other.charged[1];
        self.policy.caps_mib[1] = other.policy.caps_mib[1];
        self.gpu = other.gpu;
        self
    }

    pub(super) fn graphics_target(self) -> usize {
        if self.local.is_none() && self.ram.is_some() {
            self.gpu.min(FALLBACK_GPU as usize)
        } else {
            self.gpu
        }
    }

    pub(super) fn detect(adapter: Option<&wgpu::Adapter>) -> Self {
        Self::sample(adapter, [0, 0], 0)
    }
    pub(super) fn sample(adapter: Option<&wgpu::Adapter>, charged: [u64; 2], request: usize) -> Self {
        let info = adapter.map(wgpu::Adapter::get_info);
        #[cfg(windows)]
        let (physical, windows_commit_bytes) = ram().unzip();
        #[cfg(not(windows))]
        let (physical, windows_commit_bytes) = (ram(), None);
        #[cfg(target_os = "macos")]
        let local = adapter.and_then(metal_local);
        #[cfg(not(target_os = "macos"))]
        let local = info.as_ref().and_then(local);
        let policy = Policy {
            windows_commit_bytes,
            gpu_request_bytes: (physical.is_some() && local.is_none() && request != 0)
                .then_some(request as u64),
            #[cfg(target_os = "macos")]
            mac_normal_pressure: mac_normal_pressure(),
            ..Policy::default()
        }.with_caps(
            std::env::var("SOP_CITY_CPU_MIB").ok().as_deref(),
            std::env::var("SOP_CITY_GPU_MIB").ok().as_deref(),
        );
        Self::budget(
            physical,
            local,
            info.as_ref()
                .is_some_and(|i| i.device_type == wgpu::DeviceType::DiscreteGpu),
            charged,
            policy,
        )
    }
}

#[cfg(windows)]
fn ram() -> Option<(Ram, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: initialized, correctly sized writable structure for this call.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 || m.ullTotalPhys == 0 {
        return None;
    }
    Some((Ram {
        total: m.ullTotalPhys,
        available: m.ullAvailPhys,
    }, m.ullAvailPageFile))
}

#[cfg(windows)]
fn local(info: &wgpu::AdapterInfo) -> Option<Local> {
    use windows::{Win32::Graphics::Dxgi::*, core::Interface};
    if !matches!(
        info.device_type,
        wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
    ) {
        return None;
    }
    // SAFETY: all interfaces are owned COM handles. Keep adapter and factory
    // alive throughout the synchronous query into initialized local storage.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut found = None;
        for i in 0.. {
            let adapter = match factory.EnumAdapters1(i) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(_) => return None,
            };
            let desc = adapter.GetDesc1().ok()?;
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
                || (desc.VendorId, desc.DeviceId) != (info.vendor, info.device)
            {
                continue;
            }
            if found.is_some() {
                return None;
            } // Ambiguous identical boards.
            let a: IDXGIAdapter3 = adapter.cast().ok()?;
            let mut m = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut m)
                .ok()?;
            if m.Budget == 0 {
                return None;
            }
            found = Some(Local {
                dedicated: desc.DedicatedVideoMemory as u64,
                budget: m.Budget,
                usage: m.CurrentUsage,
            });
        }
        found
    }
}

#[cfg(target_os = "linux")]
fn ram() -> Option<Ram> {
    let read = |path| std::fs::read_to_string(path).ok();
    let s = read("/proc/meminfo")?;
    let strict = read("/proc/sys/vm/overcommit_memory").is_some_and(|s| s.trim() == "2");
    let group = read("/proc/self/cgroup").unwrap_or_default();
    linux_ram(&s, strict, &group, |path| std::fs::read_to_string(path).ok())
}

#[cfg(any(test,target_os="linux"))]
fn linux_ram(s:&str, strict:bool, membership:&str, read:impl Fn(&std::path::Path)->Option<String>)->Option<Ram> {
    use std::path::{Component,Path};
    let kib = |key: &str| {
        let mut words = s.lines().find_map(|line| line.strip_prefix(key))?.split_whitespace();
        let n=words.next()?.parse::<u64>().ok()?;
        (words.next()?=="kB").then_some(n)?.checked_mul(1024)
    };
    let mut total=kib("MemTotal:")?;
    let mut available=kib("MemAvailable:")?.min(total);
    if strict {
        available=available.min(kib("CommitLimit:")?.saturating_sub(kib("Committed_AS:")?));
    }
    // cgroup v2 may nest the game under a tighter slice. An unlimited child
    // still competes with siblings for its parent's remaining headroom.
    if let Some(group)=membership.lines().find_map(|line|line.strip_prefix("0::/")) {
        let relative=Path::new(group);
        if relative.components().all(|c| matches!(c,Component::Normal(_))) {
            for path in relative.ancestors().take(64) {
                let dir=Path::new("/sys/fs/cgroup").join(path);
                let value=|name:&str|read(&dir.join(name))?.trim().parse::<u64>().ok();
                let hard=value("memory.max");
                let soft=value("memory.high");
                if let Some(limit)=hard.into_iter().chain(soft).min()
                    && let Some(current)=value("memory.current")
                {
                    if let Some(max)=hard { total=total.min(max); }
                    available=available.min(limit.saturating_sub(current));
                }
            }
        }
    }
    Some(Ram{total,available:available.min(total)})
}
#[cfg(target_os = "linux")]
fn local(info: &wgpu::AdapterInfo) -> Option<Local> {
    let id = &info.device_pci_bus_id;
    if id.is_empty()
        || !id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() || c == b':' || c == b'.')
    {
        return None;
    }
    let read = |name: &str| {
        std::fs::read_to_string(format!("/sys/bus/pci/devices/{id}/{name}"))
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
    };
    let budget = read("mem_info_vram_total")?;
    (budget > 0).then_some(Local {
        dedicated: budget,
        budget,
        usage: read("mem_info_vram_used")?,
    })
}
// Apple Silicon shares the system pool. Without a verified local budget
// keep even a discrete Mac in the conservative shared path in Plan::refresh.
#[cfg(target_os = "macos")]
fn mac_normal_pressure() -> bool {
    // Sample alongside the existing VM counters. Only an explicit normal
    // reading enables the floor. Unknown, warning and critical stay conservative.
    let mut level: libc::c_int = 0;
    let mut bytes = size_of_val(&level);
    // SAFETY: provide writable storage for one integer and no new value.
    let result = unsafe {
        libc::sysctlbyname(
            c"kern.memorystatus_vm_pressure_level".as_ptr(),
            (&raw mut level).cast(), &mut bytes, std::ptr::null_mut(), 0,
        )
    };
    result == 0 && bytes == size_of_val(&level) && level == 1
}

#[cfg(target_os = "macos")]
fn ram() -> Option<Ram> {
    use mach2::{kern_return::KERN_SUCCESS, mach_init::mach_host_self,
        mach_port::mach_port_deallocate, traps::mach_task_self};
    let mut total = 0_u64;
    let mut bytes = size_of::<u64>();
    // SAFETY: hw.memsize writes a single uint64_t into the supplied storage.
    // No new value is supplied. sysconf returns the runtime VM page size.
    let result = unsafe {
        libc::sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut total).cast(),
            &mut bytes, std::ptr::null_mut(), 0)
    };
    if result != 0 || bytes != size_of::<u64>() { return None; }
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    // SAFETY: this is a C structure of integer counters. Initialize the
    // tail for earlier kernels and pass capacity in Mach integer units.
    let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = libc::HOST_VM_INFO64_COUNT;
    let status = unsafe {
        let host = mach_host_self();
        if host == 0 { return None; }
        let result = libc::host_statistics64(host, libc::HOST_VM_INFO64,
            (&raw mut vm).cast(), &mut count);
        // Release the send right on failure too. This probe repeats in play.
        mach_port_deallocate(mach_task_self(), host);
        result
    };
    // These are the first three natural_t counters, including inactive.
    if status != KERN_SUCCESS || count < 3 { return None; }
    darwin_ram(total, page, vm.free_count, vm.inactive_count, vm.external_page_count)
}

#[cfg(any(test, target_os = "macos"))]
fn darwin_ram(total: u64, page: u64, free: u32, inactive: u32, external: u32) -> Option<Ram> {
    if total == 0 || !page.is_power_of_two() { return None; }
    // Estimate reclaimable cache conservatively. Never add speculative
    // pages again, purgeable pages, compressed memory or swap.
    let pages = u64::from(free) + u64::from(inactive.min(external));
    let available = pages.checked_mul(page)?;
    (available <= total).then_some(Ram { total, available })
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn ram() -> Option<Ram> {
    None
}
#[cfg(target_os = "macos")]
fn metal_local(adapter: &wgpu::Adapter) -> Option<Local> {
    use objc2_metal::MTLDevice;
    if !objc2::available!(macos = 10.15) { return None; }
    // SAFETY: query only the active adapter while holding wgpu's guard.
    // No raw device or owned resources leave this call.
    let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Metal>() }?;
    let device = hal.raw_device();
    let budget = device.recommendedMaxWorkingSetSize();
    let usage = device.currentAllocatedSize() as u64;
    metal_budget(budget, usage, device.hasUnifiedMemory())
}

#[cfg(any(test, target_os = "macos"))]
fn metal_budget(budget: u64, usage: u64, unified: bool) -> Option<Local> {
    // The working set is a ceiling, never additional physical memory.
    (budget != 0).then_some(Local {
        dedicated: if unified { 0 } else { budget },
        budget,
        usage,
    })
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn local(_: &wgpu::AdapterInfo) -> Option<Local> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // The independent route checker consumes this exact serialized contract.
    // Exercise every platform on the same host without touching process env.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn city_memory_matches_route_fixtures() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 32 * gib, available: 7 * gib };
        let gpu = Local { dedicated: 16 * gib, budget: 12 * gib, usage: gib };
        let windows = |commit| Policy { windows_commit_bytes: Some(commit), ..Policy::default() };
        let sample = |discrete, policy| {
            Plan::budget(Some(ram), Some(gpu), discrete, [2 * gib, 0], policy)
        };
        let mac = Plan::budget(
            Some(Ram { available: 5 * gib, ..ram }), metal_budget(24 * gib, 0, true),
            false, [0, 0], Policy { mac_normal_pressure: true, ..Policy::default() },
        );
        let cases = serde_json::json!({
            "cpu_world_limit": sop_world::streaming::NATIVE_CPU_WORLDS,
            "render_world_limit": crate::native_physics_main::SOURCE_CHUNKS,
            "plans": {
                "windows": sample(true, windows(12 * gib).with_caps(Some("bad"), Some("9999"))),
                "tight": sample(true, windows(1280 * MIB)),
                "shared": sample(false, windows(5 * gib)),
                "capped": sample(true, windows(12 * gib).with_caps(Some("3072"), Some("2048"))),
                "mac": mac,
                "workstation": Plan::budget(
                    Some(Ram { total: 192 * gib, available: 104 * gib }),
                    Some(Local { dedicated: 48 * gib, budget: 42 * gib, usage: 14 * gib }),
                    true, [12 * gib, 10 * gib], windows(120 * gib).with_caps(Some("98304"), None),
                ),
                "shared_busy": Plan::refresh(
                    Some(Ram { available: 2 * gib, ..ram }), metal_budget(16 * gib, 2 * gib, true),
                    false, [6 * gib, 2 * gib],
                ),
                "shared_capped": Plan::budget(
                    Some(Ram { available: 16 * gib, ..ram }), Some(gpu), false, [2 * gib, 0],
                    windows(18 * gib).with_caps(None, Some("2048")),
                ),
                "missing_gpu": Plan::refresh(
                    Some(Ram { available: 16 * gib, ..ram }), None, false, [2 * gib, 0],
                ),
                "missing_gpu_turn": Plan::budget(
                    Some(Ram { available: 16 * gib, ..ram }), None, false,
                    [2 * gib, 1279 * MIB + 300 * 1024],
                    Policy { gpu_request_bytes: Some(14_663_796), ..Policy::default() },
                ),
            }
        });
        let fixture = include_str!("../../../../../tests/fixtures/city-memory.json");
        assert_eq!(cases, serde_json::from_str::<serde_json::Value>(fixture).unwrap());
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn windows_commit_and_physical_reserves_are_independent() {
        let gib = 1024 * MIB;
        let gpu = Local { dedicated: 16*gib, budget: 12*gib, usage: gib };
        let sample = |free, commit, discrete| Plan::budget(
            Some(Ram { total: 32*gib, available: free }),
            Some(gpu), discrete, [2*gib, 0],
            Policy { windows_commit_bytes: Some(commit), ..Policy::default() },
        );
        let tight = sample(7*gib, 1280*MIB, true);
        assert_eq!(tight.cpu, (2304*MIB) as usize);
        assert_eq!(sample(7*gib, 512*MIB, true).cpu, (1536*MIB) as usize);
        assert_eq!(sample(2*gib, 12*gib, true).cpu, gib as usize);
        assert_eq!(sample(7*gib, 12*gib, true).cpu, (6*gib) as usize);
        assert_eq!(tight.gpu, sample(7*gib, 12*gib, true).gpu);
        let shared = sample(7*gib, 1280*MIB, false);
        assert_eq!(shared.cpu + shared.gpu, 256 * MIB as usize);
        let empty = sample(7*gib, 512*MIB, false);
        assert_eq!(empty.cpu + empty.gpu, 0);
    }
    #[test]
    fn darwin_counts_native_pages_once_and_shares_with_gpu() {
        let total = 32 * 1024 * MIB;
        let ram = darwin_ram(total, 16384, 65536, 524288, 393216).unwrap();
        assert_eq!(ram.available, 7 * 1024 * MIB);
        let plan = Plan::choose(Some(ram), metal_budget(16 * 1024 * MIB, 0, true), true);
        let full = Plan::choose(Some(ram), metal_budget(4096*MIB, 4096*MIB, false), true);
        assert!(!full.shared);
        assert_eq!(full.gpu, 0);
        assert!(metal_budget(0, 0, false).is_none());
        assert!(plan.shared);
        assert!(plan.cpu + plan.gpu <= (4 * 1024 * MIB) as usize);
        assert_eq!(darwin_ram(total, 4096, 1024, 0, 2048).unwrap().available, 4*MIB);
        assert!(darwin_ram(total, 0, 0, 0, 0).is_none());
        assert!(darwin_ram(total, 16384, u32::MAX, 1, 1).is_none());
    }
    #[test]
    fn missing_adapter_limits_only_graphics_and_preserves_normal_pressure_floor() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 32 * gib, available: 4 * gib };
        let normal = Policy { mac_normal_pressure: true, ..Policy::default() };
        let cold = Plan::budget(Some(ram), None, false, [0, 0], normal);
        assert_eq!((cold.cpu >> 20, cold.gpu >> 20), (6912, 1280));
        let pressure = Plan::choose(Some(ram), None, false);
        assert!((pressure.cpu + pressure.gpu) as u64 <= gib);
    }
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn unmeasured_graphics_borrows_only_the_required_shortfall_from_ram() {
        let gib = 1024 * MIB;
        let cpu = 2 * gib;
        let held = 1279 * MIB + 300 * 1024;
        let page = 14_663_796; // Újezd, first turn at 400 m
        let ram = Ram { total: 32 * gib, available: 16 * gib };
        let build = |available, used, request, cap| {
            let policy = Policy { gpu_request_bytes: request, ..Policy::default() };
            Plan::budget(Some(Ram { available, ..ram }), None, false, [cpu, used],
                policy.with_caps(None, cap))
        };
        let initial = build(ram.available, held, None, None);
        let turn = build(ram.available, held, Some(page), None);
        assert!(initial.shared && turn.shared);
        assert_eq!(initial.gpu, 1280 << 20);
        assert_eq!(turn.gpu, 1294 << 20);
        assert_eq!(turn.graphics_target(), initial.gpu);
        assert_eq!(turn.cpu + turn.gpu, initial.cpu + initial.gpu);
        assert_eq!(turn.cpu + turn.gpu, 15 << 30);
        // Keep paid pages, refund when they retire and respect real shortages.
        assert_eq!(build(ram.available, held + page, None, None).gpu, turn.gpu);
        assert_eq!(build(ram.available, held - page, None, None).gpu, initial.gpu);
        assert_eq!(build(ram.available, held, Some(page), Some("1280")).gpu, initial.gpu);
        let low = build(3 * gib, held, Some(page), None);
        assert!(low.gpu < initial.gpu && low.cpu + low.gpu <= cpu as usize);
        // A small remaining balance can fund the complete turn even if
        // a 40% share of that balance would miss the required page.
        let tight = build(3 * gib + 1294 * MIB, held, Some(page), None);
        assert_eq!((tight.cpu as u64, tight.gpu), (cpu, turn.gpu));
        let unknown = Plan::budget(None, None, false, [cpu, held],
            Policy { gpu_request_bytes: Some(page), ..Policy::default() });
        assert_eq!(unknown.gpu, initial.gpu);
    }

    #[test]
    fn unified_mac_floor_tracks_pressure_without_stacking_or_overriding_metal() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 32 * gib, available: 5 * gib };
        let metal = metal_budget(24 * gib, 0, true);
        let policy = Policy { mac_normal_pressure: true, ..Policy::default() };
        let normal = Plan::budget(Some(ram), metal, false, [0, 0], policy);
        assert_eq!((normal.cpu >> 20, normal.gpu >> 20), (4915, 3276));
        let live = Plan::budget(Some(ram), metal, false, [3 * gib, gib], policy);
        assert_eq!((live.cpu >> 20, live.gpu >> 20), (5529, 2662));
        assert_eq!(live.cpu + live.gpu, normal.cpu + normal.gpu);
        let pressure = Plan::choose(Some(ram), metal, false);
        assert!(pressure.cpu + pressure.gpu <= (2 * gib) as usize);
        let busy = metal_budget(8 * gib, 5 * gib, true);
        assert_eq!(Plan::budget(Some(ram), busy, false, [0, 0], policy).gpu, (3 * gib - GPU_RESERVE) as usize);
        for size in [8, 16] {
            let small = Ram { total: size * gib, available: gib };
            let plan = Plan::budget(Some(small), metal, false, [0, 0], policy);
            assert!((plan.cpu + plan.gpu) as u64 <= small.total / 4);
        }
    }
    #[test]
    fn linux_commit_and_parent_limits_do_not_add_memory() {
        let data="MemTotal: 16777216 kB\nMemAvailable: 12582912 kB\nCommitLimit: 8388608 kB\nCommitted_AS: 7340032 kB";
        let gib=1024*MIB;
        let read=|path:&std::path::Path|Some(match path.to_str()?.replace('\\',"/").as_str(){
            "/sys/fs/cgroup/user/game/memory.max"=>"max".into(),
            "/sys/fs/cgroup/user/memory.max"=>(8*gib).to_string(),
            "/sys/fs/cgroup/user/memory.high"=>(7*gib).to_string(),
            "/sys/fs/cgroup/user/memory.current"=>(3*gib).to_string(),
            _=>return None,
        });
        let group="0::/user/game";
        let ram=linux_ram(data,false,group,read).unwrap();
        assert_eq!((ram.total,ram.available),(8*gib,4*gib));
        assert_eq!(linux_ram(data,true,group,read).unwrap().available,gib);
        assert_eq!(linux_ram(data,false,"0::/../other", |_|panic!()).unwrap().available,12*gib);
    }
    #[test]
    fn cache_headroom_and_shared_memory() {
        let r = Ram {
            total: 16 * 1024 * MIB,
            available: 7 * 1024 * MIB,
        };
        let l = Local {
            dedicated: 8 * 1024 * MIB,
            budget: 8 * 1024 * MIB,
            usage: 3 * 1024 * MIB,
        };
        let d = Plan::choose(Some(r), Some(l), true);
        assert_eq!((d.cpu, d.gpu), (5120 << 20, 4864 << 20));
        let i = Plan::choose(Some(r), Some(l), false);
        assert!(i.shared);
        assert_eq!((i.cpu, i.gpu), (3072 << 20, 2048 << 20));
        assert!(i.cpu + i.gpu <= (r.available - 2048 * MIB) as usize);
        let unknown = Plan::choose(None, None, true);
        assert_eq!((unknown.cpu, unknown.gpu), (2048 << 20, 1280 << 20));
        let low = Plan::choose(
            Some(Ram {
                available: MIB,
                ..r
            }),
            None,
            true,
        );
        assert_eq!((low.cpu, low.gpu), (0, 0));
        let saturated = Plan::choose(
            Some(r),
            Some(Local {
                usage: l.budget,
                ..l
            }),
            true,
        );
        assert_eq!(saturated.gpu, 0);
    }
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn pressure_recovery_and_accepted_quality() {
        use super::super::{Choice, Demand, Tier};
        let gib = 1024 * MIB;
        let ram = Ram {
            total: 32 * gib,
            available: 16 * gib,
        };
        let local = Local {
            dedicated: 16 * gib,
            budget: 12 * gib,
            usage: 4 * gib,
        };
        let discrete = Plan::refresh(Some(ram), Some(local), true, [3 * gib, 2 * gib]);
        assert_eq!((discrete.cpu, discrete.gpu), (16 << 30, 9984 << 20));
        let shared = Plan::refresh(Some(ram), Some(local), false, [3 * gib, 2 * gib]);
        assert!((shared.cpu + shared.gpu) as u64 <= ram.available + 5 * gib - 3072 * MIB);
        assert!(shared.cpu + shared.gpu > (ram.total / 3) as usize);
        let tight = Plan::refresh(
            Some(Ram {
                available: 3 * gib,
                ..ram
            }),
            Some(Local {
                usage: 11 * gib,
                ..local
            }),
            true,
            [3 * gib, 2 * gib],
        );
        // With 3 GiB free, the existing charge fits but cannot grow.
        assert_eq!((tight.cpu, tight.gpu), (3 << 30, 2816 << 20));
        let busy = Ram { available: 4 * gib, ..ram };
        let live = Plan::refresh(Some(busy), Some(local), true, [2 * gib, 0]);
        assert_eq!(live.cpu, 3 << 30);
        let unified = Plan::refresh(Some(busy), Some(local), false, [2 * gib, 0]);
        assert!(unified.cpu + unified.gpu <= 3 << 30);
        let depleted = Plan::refresh(Some(Ram { available: gib, ..ram }), Some(local), true, [2 * gib, 0]);
        assert_eq!(depleted.cpu, 0);
        let missing = Plan::choose(None, Some(local), true);
        assert_eq!((missing.cpu, missing.gpu), (2048 << 20, 7936 << 20));
        for plan in [discrete, shared, tight, missing, Plan::fallback()] {
            for (tier, choice) in [
                (Tier::Lowest, Choice::Lowest),
                (Tier::Low, Choice::Low),
                (Tier::Medium, Choice::Medium),
                (Tier::High, Choice::High),
                (Tier::Ultra, Choice::Ultra),
            ] {
                let s = tier.settings();
                for mode in [choice, Choice::Auto, Choice::Custom] {
                    let targets =
                        |chip| Demand::accepted(mode, &s, s.half_textures, chip).targets(plan);
                    let [cpu, gpu] = targets(0);
                    assert!(cpu <= plan.cpu && gpu <= plan.gpu);
                    if mode == Choice::Custom {
                        assert_eq!(targets(1), [cpu.min(2 << 30), gpu.min(2 << 30)]);
                    } else {
                        assert_eq!(targets(1), targets(0));
                    }
                    assert_eq!(targets(0), [plan.cpu, plan.gpu]);
                }
            }
        }
        let auto =
            |t: Tier| Demand::accepted(Choice::Auto, &t.settings(), false, 0).targets(discrete);
        let mut wide = Tier::Ultra.settings();
        wide.view = 1000.;
        let targets = Demand::accepted(Choice::Custom, &wide, false, 0).targets(discrete);
        assert!(targets.iter().all(|n| *n > 4 << 30));
        assert_eq!(
            auto(Tier::Ultra),
            Demand::accepted(Choice::Ultra, &Tier::Ultra.settings(), false, 0).targets(discrete)
        );
        assert_eq!(auto(Tier::Ultra), auto(Tier::Lowest));
    }
    #[test]
    fn unified_headroom_follows_use_and_obeys_both_caps() {
        // With spare room, neither a CPU-heavy nor a GPU-heavy working
        // set needs to evict just because it has crossed a fixed share.
        assert_eq!(split_pool(100, [84, 6], 100, 100), (90, 10));
        assert_eq!(split_pool(100, [4, 86], 100, 100), (10, 90));
        assert_eq!(split_pool(100, [4, 6], 10, 100), (10, 90));
        assert_eq!(split_pool(100, [4, 6], 100, 10), (90, 10));
        assert_eq!(split_pool(100, [84, 6], 10, 10), (10, 10));
        assert_eq!(split_pool(45, [20, 70], 100, 100), (10, 35));
        for n in [0, 1, 41, 128, u64::MAX] {
            for c in [0, 41, u64::MAX] {
                for g in [0, 17, u64::MAX] {
                    let (cpu, gpu) = split_pool(n, [u64::MAX, u64::MAX], c, g);
                    assert!(cpu <= c && gpu <= g);
                    assert_eq!(cpu + gpu, n.min(c.saturating_add(g)));
                }
            }
        }
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn stable_usage_does_not_eat_its_own_headroom_or_multiply_credit() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 128 * gib, available: 80 * gib };
        let local = Local { dedicated: 48 * gib, budget: 40 * gib, usage: 2 * gib };
        let first = Plan::choose(Some(ram), Some(local), true);
        let live = Plan::refresh(
            Some(Ram { available: ram.available - 32 * gib, ..ram }),
            Some(Local { usage: local.usage + 14 * gib, ..local }), true, [32 * gib, 14 * gib],
        );
        assert_eq!((live.cpu, live.gpu), (first.cpu, first.gpu));
        assert!(live.cpu > 64 << 30 && live.gpu > 32 << 30);
        let over = Plan::refresh(Some(ram), Some(local), true, [u64::MAX; 2]);
        assert_eq!(over.cpu as u64, ram.total - 3072 * MIB);
        assert_eq!(over.gpu as u64, local.budget - GPU_RESERVE);
        for bad in ["", "-1", "0", "9999999999999999999", "2.5"] {
            assert_eq!(Policy::default().with_caps(Some(bad), None).caps_mib, [None; 2]);
        }
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn large_shared_host_uses_free_ram_even_when_one_eighth_exceeds_it() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 256 * gib, available: 20 * gib };
        let local = metal_budget(60 * gib, 0, true);
        let plan = Plan::choose(Some(ram), local, false);
        assert!(plan.cpu > 8 << 30);
        assert!((plan.cpu + plan.gpu) as u64 <= 17 * gib);
    }

    #[test]
    fn live_memory_probe() {
        let p = Plan::detect(None);
        eprintln!("{p:?}");
        if let Some(r) = p.ram {
            assert!(r.total >= r.available);
        }
    }
}
