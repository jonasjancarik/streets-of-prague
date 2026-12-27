//! Sample at device binding and at bounded pressure checks. Free memory is not a reservation.
const MIB: u64 = 1024 * 1024;
const MAX: u64 = if usize::BITS >= 64 {
    8192 * MIB
} else {
    2048 * MIB
};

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
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub(crate) struct Plan {
    ram: Option<Ram>,
    local: Option<Local>,
    shared: bool,
    charged: [u64; 2],
    max_mib: u64,
    pub(super) cpu: usize,
    pub(super) gpu: usize,
}

impl Plan {
    #[cfg(test)]
    pub(super) fn fallback() -> Self {
        Self::choose(None, None, false)
    }
    #[cfg(test)]
    fn choose(ram: Option<Ram>, local: Option<Local>, discrete: bool) -> Self {
        Self::refresh(ram, local, discrete, [0, 0])
    }
    #[cfg(test)]
    fn refresh(ram: Option<Ram>, local: Option<Local>, discrete: bool, charged: [u64; 2]) -> Self {
        Self::budget(ram, local, discrete, charged, false)
    }
    fn budget(
        ram: Option<Ram>, local: Option<Local>, discrete: bool,
        charged: [u64; 2], mac_normal_pressure: bool,
    ) -> Self {
        // Never add advertised shared GPU memory to physical RAM. Even
        // unidentified adapters share one pool until proven discrete.
        let shared = !discrete || local.is_none_or(|l| l.dedicated == 0);
        let mut cpu = 2048 * MIB;
        let mut gpu = 1280 * MIB;
        if let Some(r) = ram {
            // Dedicated VRAM already has its own margin below. A reserve
            // proportional to installed RAM can leave a busy desktop with
            // less than one street worker beyond the active physics set,
            // repeatedly evicting and rebuilding the same traffic tiles.
            let reserve = (r.total / 8).max(2048 * MIB);
            let reserve = if shared { reserve } else { reserve.min(3072 * MIB) };
            // OS availability already excludes live pages. Add back at most
            // the charged share of observed usage, before applying total caps.
            let own = charged[0]
                .saturating_add(if shared { charged[1] } else { 0 })
                .min(r.total.saturating_sub(r.available));
            let pool = (r.total / 3).min(r.available.saturating_add(own).saturating_sub(reserve));
            if shared {
                // Free and file-backed pages can fall during shader compilation
                // even at normal pressure. Give unified Metal one shared floor,
                // not an extra allowance per device or a new credit per sample.
                // The Metal working-set limit and user caps still apply below.
                // Crowd decoding reserves CPU memory before the adapter exists.
                // Keep the normal-pressure floor there as well, still subject
                // to the smaller pre-adapter caps below.
                let pool = if mac_normal_pressure && local.is_none_or(|l| l.dedicated == 0) {
                    pool.max((r.total / 4).min(8192 * MIB))
                } else {
                    pool
                };
                cpu = pool * 3 / 5;
                gpu = pool - cpu;
            } else {
                cpu = pool.min(r.total / 4);
                gpu = MAX;
            }
        }
        if let Some(l) = local {
            let free = l.budget.saturating_sub(l.usage.saturating_sub(charged[1]));
            let usable = if shared { free } else { free.min(l.dedicated) };
            gpu = gpu.min(usable.saturating_sub((l.budget / 4).max(256 * MIB)));
        } else {
            gpu = gpu.min(1280 * MIB);
            cpu = cpu.min(2048 * MIB);
        }
        let limit = |n: u64| (n.min(MAX) / MIB * MIB) as usize;
        Self {
            ram,
            local,
            shared,
            charged,
            max_mib: MAX / MIB,
            cpu: limit(cpu),
            gpu: limit(gpu),
        }
    }
    pub(super) fn detect(adapter: Option<&wgpu::Adapter>) -> Self {
        Self::sample(adapter, [0, 0])
    }
    pub(super) fn sample(adapter: Option<&wgpu::Adapter>, charged: [u64; 2]) -> Self {
        let info = adapter.map(wgpu::Adapter::get_info);
        #[cfg(windows)]
        let mut plan = Self::windows_budget(
            ram(), info.as_ref().and_then(local),
            info.as_ref().is_some_and(|i| i.device_type == wgpu::DeviceType::DiscreteGpu),
            charged,
        );
        #[cfg(not(windows))]
        let mut plan = Self::budget(
            ram(),
            #[cfg(target_os = "macos")]
            adapter.and_then(metal_local),
            #[cfg(not(target_os = "macos"))]
            info.as_ref().and_then(local),
            info.as_ref()
                .is_some_and(|i| i.device_type == wgpu::DeviceType::DiscreteGpu),
            charged,
            #[cfg(target_os = "macos")]
            mac_normal_pressure(),
            #[cfg(not(target_os = "macos"))]
            false,
        );
        use sop_world::streaming::capped_bytes;
        plan.cpu = capped_bytes(plan.cpu, std::env::var("SOP_CITY_CPU_MIB").ok().as_deref());
        plan.gpu = capped_bytes(plan.gpu, std::env::var("SOP_CITY_GPU_MIB").ok().as_deref());
        plan
    }

    #[cfg(windows)]
    fn windows_budget(sample: Option<(Ram, u64)>, local: Option<Local>, discrete: bool,
                      charged: [u64; 2]) -> Self {
        let Some((mut physical, commit)) = sample else {
            return Self::budget(None, local, discrete, charged, false);
        };
        if !discrete || local.is_none_or(|gpu| gpu.dedicated == 0) {
            physical.available = physical.available.min(commit);
            return Self::budget(Some(physical), local, discrete, charged, false);
        }
        // Windows reports remaining commit separately from available RAM.
        // Retain the physical desktop reserve and the independent VRAM cap.
        // For commit leave room for two full workers plus 256 MiB. Subtract
        // a shortfall from existing credit too, so genuine pressure still
        // shrinks the cache. Neither limit borrows from the other.
        let mut plan = Self::budget(Some(physical), local, true, charged, false);
        let own = charged[0].min(physical.total.saturating_sub(physical.available));
        let limit = commit.saturating_add(own).saturating_sub(1024 * MIB);
        plan.cpu = plan.cpu.min((limit.min(MAX) / MIB * MIB) as usize);
        plan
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
    #[cfg(windows)]
    #[test]
    fn windows_commit_and_physical_reserves_are_independent() {
        let gib = 1024 * MIB;
        let gpu = Local { dedicated: 16*gib, budget: 12*gib, usage: gib };
        let sample = |free, commit, discrete| Plan::windows_budget(
            Some((Ram { total: 32*gib, available: free }, commit)),
            Some(gpu), discrete, [2*gib, 0],
        );
        let tight = sample(7*gib, 1280*MIB, true);
        assert_eq!(tight.cpu, (2304*MIB) as usize);
        assert_eq!(sample(7*gib, 512*MIB, true).cpu, (1536*MIB) as usize);
        assert_eq!(sample(2*gib, 12*gib, true).cpu, gib as usize);
        assert_eq!(sample(7*gib, 12*gib, true).cpu, (6*gib) as usize);
        assert_eq!(tight.gpu, sample(7*gib, 12*gib, true).gpu);
        let shared = sample(7*gib, 1280*MIB, false);
        assert_eq!(shared.cpu + shared.gpu, 0);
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
        assert!(plan.cpu + plan.gpu <= (3 * 1024 * MIB) as usize);
        assert_eq!(darwin_ram(total, 4096, 1024, 0, 2048).unwrap().available, 4*MIB);
        assert!(darwin_ram(total, 0, 0, 0, 0).is_none());
        assert!(darwin_ram(total, 16384, u32::MAX, 1, 1).is_none());
    }
    #[test]
    fn mac_cold_crowd_reservation_keeps_pre_adapter_caps() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 32 * gib, available: 4 * gib };
        let cold = Plan::budget(Some(ram), None, false, [0, 0], true);
        assert_eq!((cold.cpu >> 20, cold.gpu >> 20), (2048, 1280));
        let pressure = Plan::budget(Some(ram), None, false, [0, 0], false);
        assert_eq!((pressure.cpu, pressure.gpu), (0, 0));
    }
    #[test]
    fn unified_mac_floor_tracks_pressure_without_stacking_or_overriding_metal() {
        let gib = 1024 * MIB;
        let ram = Ram { total: 32 * gib, available: 5 * gib };
        let metal = metal_budget(24 * gib, 0, true);
        let normal = Plan::budget(Some(ram), metal, false, [0, 0], true);
        assert_eq!((normal.cpu >> 20, normal.gpu >> 20), (4915, 3276));
        let live = Plan::budget(Some(ram), metal, false, [3 * gib, gib], true);
        assert_eq!((live.cpu, live.gpu), (normal.cpu, normal.gpu));
        let pressure = Plan::budget(Some(ram), metal, false, [0, 0], false);
        assert!(pressure.cpu + pressure.gpu <= gib as usize);
        let busy = metal_budget(8 * gib, 5 * gib, true);
        assert_eq!(Plan::budget(Some(ram), busy, false, [0, 0], true).gpu, gib as usize);
        for size in [8, 16] {
            let small = Ram { total: size * gib, available: gib };
            let plan = Plan::budget(Some(small), metal, false, [0, 0], true);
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
        assert_eq!((d.cpu, d.gpu), (4096 << 20, 3072 << 20));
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
        assert_eq!((discrete.cpu, discrete.gpu), (8 << 30, 7 << 30));
        let shared = Plan::refresh(Some(ram), Some(local), false, [3 * gib, 2 * gib]);
        assert!((shared.cpu + shared.gpu) as u64 <= ram.total / 3);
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
        assert_eq!((tight.cpu, tight.gpu), (3 << 30, 0));
        let busy = Ram { available: 4 * gib, ..ram };
        let live = Plan::refresh(Some(busy), Some(local), true, [2 * gib, 0]);
        assert_eq!(live.cpu, 3 << 30);
        let unified = Plan::refresh(Some(busy), Some(local), false, [2 * gib, 0]);
        assert!(unified.cpu + unified.gpu <= 2 << 30);
        let depleted = Plan::refresh(Some(Ram { available: gib, ..ram }), Some(local), true, [2 * gib, 0]);
        assert_eq!(depleted.cpu, 0);
        let missing = Plan::choose(None, Some(local), true);
        assert_eq!((missing.cpu, missing.gpu), (2048 << 20, 1280 << 20));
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
                    eprintln!("{mode:?} {tier:?} {cpu} {gpu}");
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
        assert!(auto(Tier::Ultra)[1] > auto(Tier::Lowest)[1]);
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
