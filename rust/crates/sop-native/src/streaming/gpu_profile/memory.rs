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
    fn refresh(ram: Option<Ram>, local: Option<Local>, discrete: bool, charged: [u64; 2]) -> Self {
        // Never add advertised shared GPU memory to physical RAM. Even
        // unidentified adapters share one pool until proven discrete.
        let shared = !discrete || local.is_none_or(|l| l.dedicated == 0);
        let mut cpu = 2048 * MIB;
        let mut gpu = 1280 * MIB;
        if let Some(r) = ram {
            let reserve = (r.total / 8).max(2048 * MIB);
            // OS availability already excludes live pages. Add back at most
            // the charged share of observed usage, before applying total caps.
            let own = charged[0]
                .saturating_add(if shared { charged[1] } else { 0 })
                .min(r.total.saturating_sub(r.available));
            let pool = (r.total / 3).min(r.available.saturating_add(own).saturating_sub(reserve));
            if shared {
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
        Self::refresh(
            ram(),
            info.as_ref().and_then(local),
            info.as_ref()
                .is_some_and(|i| i.device_type == wgpu::DeviceType::DiscreteGpu),
            charged,
        )
    }
}

#[cfg(windows)]
fn ram() -> Option<Ram> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: initialized, correctly sized writable structure for this call.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 || m.ullTotalPhys == 0 {
        return None;
    }
    Some(Ram {
        total: m.ullTotalPhys,
        available: m.ullAvailPhys.min(m.ullAvailPageFile),
    })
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
#[cfg(not(any(windows, target_os = "linux")))]
fn ram() -> Option<Ram> {
    None
}
#[cfg(not(any(windows, target_os = "linux")))]
fn local(_: &wgpu::AdapterInfo) -> Option<Local> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert_eq!((tight.cpu, tight.gpu), (2 << 30, 0));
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
