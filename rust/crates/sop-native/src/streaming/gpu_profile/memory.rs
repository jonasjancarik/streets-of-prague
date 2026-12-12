//! Native full-city cache ceilings. Sample at device binding, never in the
//! render loop. The operating system's free memory is not a reservation.
const MIB: u64 = 1024 * 1024;
const MAX: u64 = if usize::BITS >= 64 {
    4096 * MIB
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
    pub(super) cpu: usize,
    pub(super) gpu: usize,
}

impl Plan {
    #[cfg(test)]
    pub(super) fn fallback() -> Self {
        Self::choose(None, None, false)
    }
    fn choose(ram: Option<Ram>, local: Option<Local>, discrete: bool) -> Self {
        // Never add advertised shared GPU memory to physical RAM. Even
        // unidentified adapters share one pool until proven discrete.
        let shared = !discrete || local.is_none_or(|l| l.dedicated == 0);
        let mut cpu = 2048 * MIB;
        let mut gpu = 1280 * MIB;
        if let Some(r) = ram {
            let reserve = (r.total / 8).max(2048 * MIB);
            let pool = (r.total / 3).min(r.available.saturating_sub(reserve));
            if shared {
                cpu = pool * 3 / 5;
                gpu = pool - cpu;
            } else {
                cpu = pool.min(r.total / 4);
                gpu = MAX;
            }
        }
        if let Some(l) = local {
            let free = l.budget.saturating_sub(l.usage);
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
            cpu: limit(cpu),
            gpu: limit(gpu),
        }
    }
    pub(super) fn detect(adapter: Option<&wgpu::Adapter>) -> Self {
        let info = adapter.map(wgpu::Adapter::get_info);
        let plan = Self::choose(
            ram(),
            info.as_ref().and_then(local),
            info.as_ref()
                .is_some_and(|i| i.device_type == wgpu::DeviceType::DiscreteGpu),
        );
        tracing::info!(?plan, adapter=?info.as_ref().map(|i| &i.name),"native full-city memory admission");
        plan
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
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kib = |key: &str| {
        s.lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    };
    Some(Ram {
        total: kib("MemTotal:")?,
        available: kib("MemAvailable:")?,
    })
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
    fn live_memory_probe() {
        let p = Plan::detect(None);
        eprintln!("{p:?}");
        if let Some(r) = p.ram {
            assert!(r.total >= r.available);
        }
    }
}
