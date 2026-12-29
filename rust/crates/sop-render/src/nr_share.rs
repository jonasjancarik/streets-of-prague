//! Windows Vulkan interop for the renderer and its separate Neural Rendering process.
//! The application writes the first three images, NGX writes the last. Each side
//! hands ALL four images to EXTERNAL in GENERAL, with a binary semaphore sent in
//! each direction. The pipe only acknowledges successful command submission.
//! Both peers keep the allocations alive until their last submission completes.
use anyhow::{Context, Result, ensure};
use ash::{
    khr::{external_memory_win32 as mem, external_semaphore_win32 as sem},
    vk,
};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use wgpu::{hal::api::Vulkan, *};

const MEMORY: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_WIN32;
const SEMAPHORE: vk::ExternalSemaphoreHandleTypeFlags =
    vk::ExternalSemaphoreHandleTypeFlags::OPAQUE_WIN32;
const FORMATS: [vk::Format; 4] = [
    vk::Format::R16G16B16A16_SFLOAT,
    vk::Format::R32_SFLOAT,
    vk::Format::R16G16_SFLOAT,
    vk::Format::R16G16B16A16_SFLOAT,
];
const GENERAL: vk::ImageLayout = vk::ImageLayout::GENERAL;
const EXTERNAL: u32 = vk::QUEUE_FAMILY_EXTERNAL;
const ALL: vk::PipelineStageFlags = vk::PipelineStageFlags::ALL_COMMANDS;
type Access = vk::AccessFlags;
type Layout = vk::ImageLayout;
pub struct Handles {
    pub uuid: [u8; 16],
    pub indices: [u32; 4],
    pub objects: [OwnedHandle; 6],
}
pub fn adapter_uuid(adapter: &Adapter) -> Result<[u8; 16]> {
    unsafe {
        let hal = adapter.as_hal::<Vulkan>().context("NR requires Vulkan")?;
        Ok(uuid(
            hal.shared_instance().raw_instance(),
            hal.raw_physical_device(),
        ))
    }
}
fn uuid(instance: &ash::Instance, gpu: vk::PhysicalDevice) -> [u8; 16] {
    let mut id = vk::PhysicalDeviceIDProperties::default();
    unsafe {
        instance.get_physical_device_properties2(
            gpu,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut id),
        );
    }
    id.device_uuid
}
pub fn open_device(
    adapter: &Adapter,
    descriptor: &DeviceDescriptor<'_>,
) -> Result<(Device, Queue)> {
    ensure!(
        adapter.get_info().vendor == 0x10de,
        "NR needs an NVIDIA adapter"
    );
    // SAFETY: add one supported extension. Keep wgpu's features, limits,
    // descriptors and queue unchanged. The ordinary device path stays untouched.
    unsafe {
        let hal = adapter.as_hal::<Vulkan>().context("NR requires Vulkan")?;
        ensure!(
            hal.physical_device_capabilities()
                .supports_extension(sem::NAME),
            "no Win32 semaphore support"
        );
        let opened = hal.open_with_callback(
            descriptor.required_features,
            &descriptor.required_limits,
            &descriptor.memory_hints,
            Some(Box::new(|args| {
                if !args.extensions.contains(&sem::NAME) {
                    args.extensions.push(sem::NAME);
                }
            })),
        )?;
        Ok(adapter.create_device_from_hal::<Vulkan>(opened, descriptor)?)
    }
}
fn range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}
#[derive(Default, Clone, Copy)]
struct Plane {
    image: vk::Image,
    view: vk::ImageView,
    memory: vk::DeviceMemory,
    index: u32,
}
pub struct Mailbox {
    device: Device,
    planes: [Plane; 4],
    ready: [vk::Semaphore; 2],
    size: [u32; 2],
    uuid: [u8; 16],
    family: u32,
    local: bool,
}

impl Mailbox {
    pub fn supports_size(size: [u32; 2]) -> bool {
        size.into_iter().all(|n| (1..=4096).contains(&n))
    }
    pub fn new(device: &Device, size: [u32; 2], import: Option<Handles>) -> Result<Self> {
        Self::allocate(device, size, import, false)
    }
    /// In-process NGX owns no external handles or semaphores. The images
    /// stay on this queue family throughout the lifetime of the feature.
    pub fn local(device: &Device, size: [u32; 2]) -> Result<Self> {
        Self::allocate(device, size, None, true)
    }
    fn allocate(
        device: &Device,
        size: [u32; 2],
        import: Option<Handles>,
        local: bool,
    ) -> Result<Self> {
        ensure!(Self::supports_size(size), "unsupported NR extent {size:?}");
        // SAFETY: identical create parameters, matched GPU UUID and dedicated device
        // memory. OPAQUE_WIN32 handles are owned by the caller, including on failure.
        unsafe {
            let hal = device.as_hal::<Vulkan>().context("NR requires Vulkan")?;
            let instance = hal.shared_instance().raw_instance();
            let gpu = hal.raw_physical_device();
            let dev = hal.raw_device();
            let extensions = hal.enabled_device_extensions();
            ensure!(
                local || (extensions.contains(&mem::NAME) && extensions.contains(&sem::NAME)),
                "missing Win32 Vulkan interop"
            );
            let uuid = uuid(instance, gpu);
            if let Some(h) = &import {
                ensure!(h.uuid == uuid, "NR adapter mismatch");
            }
            let mut mailbox = Self {
                local,
                device: device.clone(),
                size,
                uuid,
                family: hal.queue_family_index(),
                planes: Default::default(),
                ready: Default::default(),
            };
            let props = instance.get_physical_device_memory_properties(gpu);
            for (i, p) in mailbox.planes.iter_mut().enumerate() {
                let usage = vk::ImageUsageFlags::SAMPLED
                    | if i == 3 {
                        vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::STORAGE
                    } else if i == 0 {
                        vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::STORAGE
                    } else {
                        vk::ImageUsageFlags::TRANSFER_DST
                    };
                let mut ext = vk::ExternalMemoryImageCreateInfo::default().handle_types(MEMORY);
                let mut info = vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(FORMATS[i])
                    .extent(vk::Extent3D {
                        width: size[0],
                        height: size[1],
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .usage(usage);
                if !local {
                    info = info.push_next(&mut ext);
                }
                p.image = dev.create_image(&info, None)?;
                let req = dev.get_image_memory_requirements(p.image);
                p.index = (0..props.memory_type_count)
                    .find(|&j| {
                        req.memory_type_bits & (1 << j) != 0
                            && props.memory_types[j as usize]
                                .property_flags
                                .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                    })
                    .context("NR memory type")?;
                let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(p.image);
                let mut alloc = vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(p.index)
                    .push_next(&mut dedicated);
                let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(MEMORY);
                let mut imported =
                    vk::ImportMemoryWin32HandleInfoKHR::default().handle_type(MEMORY);
                if let Some(h) = &import {
                    ensure!(h.indices[i] == p.index, "NR memory mismatch");
                    imported.handle = h.objects[i].as_raw_handle() as isize;
                    alloc = alloc.push_next(&mut imported);
                } else if !local {
                    alloc = alloc.push_next(&mut export);
                }
                p.memory = dev.allocate_memory(&alloc, None)?;
                dev.bind_image_memory(p.image, p.memory, 0)?;
                if local || import.is_some() {
                    p.view = dev.create_image_view(
                        &vk::ImageViewCreateInfo::default()
                            .image(p.image)
                            .view_type(vk::ImageViewType::TYPE_2D)
                            .format(FORMATS[i])
                            .subresource_range(range()),
                        None,
                    )?;
                }
            }
            if local {
                return Ok(mailbox);
            }
            let api = sem::Device::new(instance, dev);
            for (i, s) in mailbox.ready.iter_mut().enumerate() {
                let mut export = vk::ExportSemaphoreCreateInfo::default().handle_types(SEMAPHORE);
                let mut info = vk::SemaphoreCreateInfo::default();
                if import.is_none() {
                    info = info.push_next(&mut export);
                }
                *s = dev.create_semaphore(&info, None)?;
                if let Some(h) = &import {
                    api.import_semaphore_win32_handle(
                        &vk::ImportSemaphoreWin32HandleInfoKHR::default()
                            .semaphore(*s)
                            .handle_type(SEMAPHORE)
                            .handle(h.objects[4 + i].as_raw_handle() as isize),
                    )?;
                }
            }
            Ok(mailbox)
        }
    }
    pub fn export(&self) -> Result<Handles> {
        ensure!(!self.local);
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().unwrap();
            let instance = hal.shared_instance().raw_instance();
            let dev = hal.raw_device();
            let api = mem::Device::new(instance, dev);
            let sync = sem::Device::new(instance, dev);
            let mut objects = Vec::with_capacity(6);
            for p in &self.planes {
                let h = api.get_memory_win32_handle(
                    &vk::MemoryGetWin32HandleInfoKHR::default()
                        .memory(p.memory)
                        .handle_type(MEMORY),
                )?;
                objects.push(OwnedHandle::from_raw_handle(h as _));
            }
            for s in self.ready {
                let h = sync.get_semaphore_win32_handle(
                    &vk::SemaphoreGetWin32HandleInfoKHR::default()
                        .semaphore(s)
                        .handle_type(SEMAPHORE),
                )?;
                objects.push(OwnedHandle::from_raw_handle(h as _));
            }
            Ok(Handles {
                uuid: self.uuid,
                indices: self.planes.map(|p| p.index),
                objects: objects.try_into().unwrap(),
            })
        }
    }
    fn barriers(
        &self,
        dev: &ash::Device,
        cmd: vk::CommandBuffer,
        from: u32,
        to: u32,
        mask: impl Fn(usize) -> (Layout, Layout, Access, Access),
    ) {
        let images: [_; 4] = std::array::from_fn(|i| {
            let (old, new, src, dst) = mask(i);
            vk::ImageMemoryBarrier::default()
                .image(self.planes[i].image)
                .old_layout(old)
                .new_layout(new)
                .src_queue_family_index(from)
                .dst_queue_family_index(to)
                .src_access_mask(src)
                .dst_access_mask(dst)
                .subresource_range(range())
        });
        unsafe {
            dev.cmd_pipeline_barrier(
                cmd,
                ALL,
                ALL,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &images,
            );
        }
    }
    fn acquire(&self, dev: &ash::Device, cmd: vk::CommandBuffer) {
        self.barriers(dev, cmd, EXTERNAL, self.family, |_| {
            (
                GENERAL,
                GENERAL,
                Access::empty(),
                Access::MEMORY_WRITE | Access::MEMORY_READ,
            )
        })
    }
    fn release(&self, dev: &ash::Device, cmd: vk::CommandBuffer) {
        self.barriers(dev, cmd, self.family, EXTERNAL, |_| {
            (
                GENERAL,
                GENERAL,
                Access::MEMORY_WRITE | Access::MEMORY_READ,
                Access::empty(),
            )
        })
    }
    pub fn send(
        &self,
        queue: &Queue,
        color: &Texture,
        depth: &Texture,
        motion: &Texture,
        first: bool,
    ) {
        self.transfer(queue, &[color, depth, motion], true, first);
    }
    pub fn receive(&self, queue: &Queue, color: &Texture) {
        self.transfer(queue, &[color], false, false);
    }
    fn transfer(&self, queue: &Queue, local: &[&Texture], send: bool, first: bool) {
        let mut transition = self.device.create_command_encoder(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let state = if send {
            TextureUses::COPY_SRC
        } else {
            TextureUses::COPY_DST
        };
        transition.transition_resources(
            std::iter::empty(),
            local.iter().copied().map(|texture| TextureTransition {
                texture,
                selector: None,
                state,
            }),
        );
        // SAFETY: local images are wgpu-owned with tracked transitions in a separate
        // encoder. Only RGBA8 <-> RGBA16F needs conversion. Depth and motion are exact.
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().unwrap();
            let dev = hal.raw_device();
            let [w, h] = self.size;
            let images: [_; 3] = std::array::from_fn(|i| {
                local
                    .get(i)
                    .map(|t| t.as_hal::<Vulkan>().unwrap().raw_handle())
                    .unwrap_or_default()
            });
            encoder.as_hal_mut::<Vulkan, _, _>(|e| {
                let cmd = e.unwrap().raw_handle();
                let ignored = vk::QUEUE_FAMILY_IGNORED;
                if !send && !self.local {
                    self.acquire(dev, cmd);
                } else if first {
                    self.barriers(dev, cmd, ignored, ignored, |_| {
                        (
                            Layout::UNDEFINED,
                            GENERAL,
                            Access::empty(),
                            Access::TRANSFER_WRITE,
                        )
                    });
                }
                let layers = vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1);
                let offsets = [
                    vk::Offset3D::default(),
                    vk::Offset3D {
                        x: w as i32,
                        y: h as i32,
                        z: 1,
                    },
                ];
                let region = vk::ImageBlit::default()
                    .src_subresource(layers)
                    .dst_subresource(layers)
                    .src_offsets(offsets)
                    .dst_offsets(offsets);
                let color = images[0];
                if send {
                    dev.cmd_blit_image(
                        cmd,
                        color,
                        Layout::TRANSFER_SRC_OPTIMAL,
                        self.planes[0].image,
                        GENERAL,
                        &[region],
                        vk::Filter::NEAREST,
                    );
                    let copy = vk::ImageCopy::default()
                        .src_subresource(layers)
                        .dst_subresource(layers)
                        .extent(vk::Extent3D {
                            width: w,
                            height: h,
                            depth: 1,
                        });
                    for i in [1, 2] {
                        let image = images[i];
                        dev.cmd_copy_image(
                            cmd,
                            image,
                            Layout::TRANSFER_SRC_OPTIMAL,
                            self.planes[i].image,
                            GENERAL,
                            &[copy],
                        );
                    }
                    if !self.local {
                        self.release(dev, cmd);
                    }
                } else {
                    dev.cmd_blit_image(
                        cmd,
                        self.planes[3].image,
                        GENERAL,
                        color,
                        Layout::TRANSFER_DST_OPTIMAL,
                        &[region],
                        vk::Filter::NEAREST,
                    );
                }
            });
            let work = [transition.finish(), encoder.finish()];
            if self.local {
                queue.submit(work);
            } else if send {
                queue.submit(work);
                // Even if a loader thread submits to this queue, the signal can
                // only be consumed AFTER the transfer has been submitted.
                queue
                    .as_hal::<Vulkan>()
                    .unwrap()
                    .add_signal_semaphore(self.ready[0], None);
                queue.submit([]);
            } else {
                // Only armed after the worker acknowledged its actual submission.
                queue
                    .as_hal::<Vulkan>()
                    .unwrap()
                    .add_wait_semaphore(self.ready[1], None, ALL);
                queue.submit(work);
            }
        }
    }

    /// The worker has a single submitter. No semaphore wait can be left pending
    /// on the host if NGX fails to record. The original game canvas stays intact.
    pub fn evaluate(
        &self,
        queue: &Queue,
        record: impl FnOnce(
            vk::CommandBuffer,
            [(vk::Image, vk::ImageView, vk::Format); 4],
        ) -> Result<()>,
    ) -> Result<()> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().unwrap();
            let dev = hal.raw_device();
            encoder.as_hal_mut::<Vulkan, _, _>(|e| -> Result<()> {
                let cmd = e.unwrap().raw_handle();
                if !self.local {
                    self.acquire(dev, cmd);
                }
                let ignored = vk::QUEUE_FAMILY_IGNORED;
                let layout = |i| {
                    if matches!(i, 1 | 2) {
                        Layout::SHADER_READ_ONLY_OPTIMAL
                    } else {
                        GENERAL
                    }
                };
                let rw = Access::SHADER_READ | Access::SHADER_WRITE;
                self.barriers(dev, cmd, ignored, ignored, |i| {
                    (
                        GENERAL,
                        layout(i),
                        if self.local {
                            Access::MEMORY_WRITE | Access::MEMORY_READ
                        } else {
                            Access::empty()
                        },
                        rw,
                    )
                });
                record(
                    cmd,
                    std::array::from_fn(|i| {
                        (self.planes[i].image, self.planes[i].view, FORMATS[i])
                    }),
                )?;
                self.barriers(dev, cmd, ignored, ignored, |i| {
                    (
                        layout(i),
                        GENERAL,
                        rw,
                        Access::MEMORY_READ | Access::MEMORY_WRITE,
                    )
                });
                if !self.local {
                    self.release(dev, cmd);
                }
                Ok(())
            })?;
            let work = encoder.finish();
            if self.local {
                queue.submit([work]);
                return Ok(());
            }
            let q = queue.as_hal::<Vulkan>().unwrap();
            q.add_wait_semaphore(self.ready[0], None, ALL);
            q.add_signal_semaphore(self.ready[1], None);
            drop(q);
            queue.submit([work]);
        }
        Ok(())
    }
}
impl Drop for Mailbox {
    fn drop(&mut self) {
        // No per-frame CPU fence. Resize/teardown still have to drain this device.
        let _ = self.device.poll(PollType::wait_indefinitely());
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().unwrap();
            let dev = hal.raw_device();
            for s in self.ready {
                dev.destroy_semaphore(s, None);
            }
            for p in &self.planes {
                dev.destroy_image_view(p.view, None);
                dev.destroy_image(p.image, None);
                dev.free_memory(p.memory, None);
            }
        }
    }
}
