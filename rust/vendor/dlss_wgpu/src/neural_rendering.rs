use anyhow::{Result, ensure};
use ash::vk;
use std::{os::windows::ffi::OsStrExt, path::Path};
use wgpu::{hal::api::Vulkan, *};

#[repr(C)]
struct Image {
    image: vk::Image,
    view: vk::ImageView,
    format: vk::Format,
}
unsafe extern "C" {
    fn init_nr(
        driver: *const u16,
        data: *const u16,
        i: vk::Instance,
        gpu: vk::PhysicalDevice,
        d: vk::Device,
        gi: vk::PFN_vkGetInstanceProcAddr,
        gd: vk::PFN_vkGetDeviceProcAddr,
        use_sdk: u32,
    ) -> u32;
    fn create_nr(cmd: vk::CommandBuffer, w: u32, h: u32, preset: u32) -> u32;
    fn tune_nr(levels: *const f32);
    fn eval_nr(cmd: vk::CommandBuffer, images: *const Image, w: u32, h: u32, reset: u32) -> u32;
    fn close_nr() -> u32;
}
fn check(n: u32) -> Result<()> {
    ensure!(n == 0, "NGX/Win32 error 0x{n:08x}");
    Ok(())
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
/// Single-session Windows Vulkan experiment. The model runs in a dedicated process.
/// # Safety
/// Caller must supply the trusted driver path, an isolated process with the matching
/// runtime, and no competing NGX session. Call once only, on an NVIDIA Vulkan adapter.
pub unsafe fn probe_device(
    adapter: &Adapter,
    driver: &Path,
    data: &Path,
    w: u32,
    h: u32,
) -> Result<(Device, Queue)> {
    let preset = match std::env::var("SOP_NR_PRESET").as_deref() {
        Ok("full") => 1,
        Ok("lite") => 2,
        Err(_) => 0,
        _ => anyhow::bail!("expected full or lite"),
    };
    eprintln!("Vulkan NR preset {preset}");
    let dd = DeviceDescriptor::default();
    let (device, queue) = open_nr_device(adapter, &dd)?;
    unsafe {
        start(&device, &queue, driver, data, [w, h], preset)?;
    }
    Ok((device, queue))
}

/// Create a Vulkan device with the game's own requested limits and features.
pub fn open_nr_device(adapter: &Adapter, dd: &DeviceDescriptor<'_>) -> Result<(Device, Queue)> {
    ensure!(
        adapter.get_info().vendor == 0x10de,
        "NVIDIA adapter required"
    );
    let (device, queue) = unsafe {
        let raw = adapter
            .as_hal::<Vulkan>()
            .ok_or_else(|| anyhow::anyhow!("Vulkan required"))?;
        let capabilities = raw.physical_device_capabilities();
        for ext in [
            c"VK_NVX_binary_import",
            c"VK_NVX_image_view_handle",
            c"VK_KHR_push_descriptor",
            c"VK_KHR_buffer_device_address",
            c"VK_KHR_external_semaphore_win32",
        ] {
            ensure!(
                capabilities.supports_extension(ext),
                "missing Vulkan extension {ext:?}"
            );
        }
        let mut address =
            vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);
        let opened = raw.open_with_callback(
            dd.required_features,
            &dd.required_limits,
            &dd.memory_hints,
            Some(Box::new(|args| {
                if !args.extensions.contains(&c"VK_KHR_buffer_device_address") {
                    args.create_info.p_next = std::ptr::from_mut(&mut address).cast();
                }
                for ext in [
                    c"VK_KHR_external_semaphore_win32",
                    c"VK_NVX_binary_import",
                    c"VK_NVX_image_view_handle",
                    c"VK_KHR_push_descriptor",
                    c"VK_KHR_buffer_device_address",
                ] {
                    if !args.extensions.contains(&ext) {
                        args.extensions.push(ext);
                    }
                }
            })),
        )?;
        adapter.create_device_from_hal::<Vulkan>(opened, dd)?
    };

    Ok((device, queue))
}

/// Initialize NGX on an existing device. Presets 1 and 2 select Full and Lite.
/// # Safety
/// Caller must serialize the single process-global NGX session, verify the
/// runtime and driver before loading, and keep the device alive through close.
pub unsafe fn start(
    device: &Device,
    queue: &Queue,
    driver: &Path,
    data: &Path,
    [w, h]: [u32; 2],
    preset: u32,
) -> Result<()> {
    ensure!(preset <= 2 && w > 0 && h > 0);
    unsafe {
        let raw = device.as_hal::<Vulkan>().unwrap();
        for name in [
            c"VK_NVX_binary_import",
            c"VK_NVX_image_view_handle",
            c"VK_KHR_buffer_device_address",
            c"VK_KHR_push_descriptor",
        ] {
            ensure!(
                raw.enabled_device_extensions().contains(&name),
                "missing NGX extension: {name:?}"
            );
        }
        let shared = raw.shared_instance();
        let i = shared.raw_instance();
        check(init_nr(
            wide(driver).as_ptr(),
            wide(data).as_ptr(),
            i.handle(),
            raw.raw_physical_device(),
            raw.raw_device().handle(),
            shared.entry().static_fn().get_instance_proc_addr,
            i.fp_v1_0().get_device_proc_addr,
            u32::from(preset != 0),
        ))?;
    }
    let submit = |encoder: CommandEncoder| -> Result<()> {
        queue.submit([encoder.finish()]);
        device.poll(PollType::wait_indefinitely())?;
        Ok(())
    };
    let mut enc = device.create_command_encoder(&Default::default());
    unsafe {
        check(
            enc.as_hal_mut::<Vulkan, _, _>(|e| create_nr(e.unwrap().raw_handle(), w, h, preset)),
        )?;
    }
    submit(enc)?;
    Ok(())
}

/// # Safety
/// Use only with the live session from probe_device. Views must be initialized,
/// single-layer, single-mip, full-size color, depth, motion and destination, in order.
/// Caller retains these resources through close. All submissions wait to completion.
pub unsafe fn evaluate(
    adapter: &Adapter,
    device: &Device,
    queue: &Queue,
    views: &[TextureView],
    w: u32,
    h: u32,
) -> Result<()> {
    ensure!(views.len() == 4);
    let submit = |encoder: CommandEncoder| -> Result<()> {
        queue.submit([encoder.finish()]);
        device.poll(PollType::wait_indefinitely())?;
        Ok(())
    };
    let images: Vec<_> = views
        .iter()
        .map(|v| unsafe {
            let image = v.texture().as_hal::<Vulkan>().unwrap().raw_handle();
            let view = v.as_hal::<Vulkan>().unwrap().raw_handle();
            Image {
                image,
                view,
                format: adapter
                    .as_hal::<Vulkan>()
                    .unwrap()
                    .texture_format_as_raw(v.texture().format()),
            }
        })
        .collect();
    let mut enc = device.create_command_encoder(&Default::default());
    enc.transition_resources(
        std::iter::empty(),
        views.iter().enumerate().map(|(i, v)| TextureTransition {
            texture: v.texture(),
            selector: None,
            state: if i == 0 {
                TextureUses::STORAGE_READ_ONLY
            } else if i == 3 {
                TextureUses::STORAGE_WRITE_ONLY
            } else {
                TextureUses::RESOURCE
            },
        }),
    );
    submit(enc)?;
    let mut times = Vec::new();
    for frame in 0..31 {
        let start = std::time::Instant::now();
        let mut enc = device.create_command_encoder(&Default::default());
        unsafe {
            let result = check(enc.as_hal_mut::<Vulkan, _, _>(|e| {
                eval_nr(
                    e.unwrap().raw_handle(),
                    images.as_ptr(),
                    w,
                    h,
                    u32::from(frame == 0),
                )
            }));
            if result.is_err() {
                let _ = device.poll(PollType::wait_indefinitely());
                let _ = close_nr();
            }
            result?;
        }
        submit(enc)?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if frame == 0 {
            eprintln!("cold {ms:.3} ms");
        }
        if frame > 0 {
            times.push(ms);
        }
    }
    times.sort_by(f64::total_cmp);
    eprintln!(
        "30 synced evaluations (ms) median {:.3}, p95 {:.3}",
        (times[14] + times[15]) / 2.,
        times[28]
    );
    Ok(())
}
/// Set the four normalized NR strengths on this session's parameter block.
/// # Safety
/// Caller owns the initialized NGX session exclusively until submission.
pub unsafe fn tune(levels: [f32; 4]) {
    unsafe { tune_nr(levels.as_ptr()) }
}

/// Record one live Vulkan evaluation, with no CPU fence or extra copies.
/// # Safety
/// Use the device and extent from probe_device and a recording command buffer.
/// Input and output must be distinct RGBA16F views in GENERAL. Depth (R32F)
/// and motion (RG16F) must be in SHADER_READ_ONLY_OPTIMAL. Keep the four views
/// and images alive through GPU completion. Serialize calls and reset on cuts.
pub unsafe fn record_live(
    cmd: vk::CommandBuffer,
    resources: [(vk::Image, vk::ImageView, vk::Format); 4],
    [w, h]: [u32; 2],
    reset: bool,
) -> Result<()> {
    let images = resources.map(|(image, view, format)| Image {
        image,
        view,
        format,
    });
    unsafe { check(eval_nr(cmd, images.as_ptr(), w, h, u32::from(reset))) }
}

/// # Safety
/// Call exactly once after a successful evaluation, before destroying the device.
pub unsafe fn close() -> Result<()> {
    unsafe { check(close_nr()) }
}
