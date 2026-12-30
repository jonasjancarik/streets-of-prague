//! Optional hardware visibility for wet highlights. Reuse a single box BLAS
//! for facade ribbons and the same oriented bodies that shadow street lamps.
//! Only the TLAS changes when the street moves. No readback or history.
use super::street::{Facade, MAX_WALLS, Street};
use crate::{
    Profile,
    lamp_shadows::{BLOCKS, Block},
};
use glam::Vec2;
#[cfg(not(target_arch = "wasm32"))]
use std::borrow::Cow;
use wgpu::util::DeviceExt;

const FEATURE: wgpu::Features = wgpu::Features::EXPERIMENTAL_RAY_QUERY;
const INSTANCES: u32 = (MAX_WALLS + BLOCKS) as u32;

pub(crate) fn configure(
    adapter: &wgpu::Adapter,
    profile: Profile,
    neural: bool,
    desc: &mut wgpu::DeviceDescriptor<'_>,
) {
    if cfg!(target_arch = "wasm32") || std::env::var("SOP_WET_RAYS").as_deref() != Ok("1") {
        return;
    }
    let mut limits = desc.required_limits.clone();
    limits.max_blas_geometry_count = 1;
    // wgpu validates a non-indexed triangle input against the vertex count.
    limits.max_blas_primitive_count = 36;
    limits.max_tlas_instance_count = INSTANCES;
    limits.max_acceleration_structures_per_shader_stage = 1;
    if neural
        || !matches!(profile, Profile::Native | Profile::NativeTimed)
        || !adapter.features().contains(FEATURE)
        || !limits.check_limits(&adapter.limits())
    {
        tracing::warn!(backend=?adapter.get_info().backend, "Wet ray queries unavailable, using street visibility");
        return;
    }
    // SAFETY: explicit developer opt-in to wgpu's experimental API, including
    // the potential for implementation bugs. Only the safe, validated AS
    // builder is used. Neither raw handles nor GPU addresses cross this API.
    desc.experimental_features = unsafe { wgpu::ExperimentalFeatures::enabled() };
    desc.required_features |= FEATURE;
    desc.required_limits = limits;
    tracing::info!(backend=?adapter.get_info().backend, "Wet street ray queries requested");
}

pub(crate) fn enabled(device: &wgpu::Device) -> bool {
    device.features().contains(FEATURE)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn shader(source: Cow<'_, str>) -> Cow<'_, str> {
    const PLAIN: &str = "fn wet_visibility(origin:vec3f,ray:vec3f,radius:f32)->f32{return 1.;}";
    let Some((head, tail)) = source.split_once(PLAIN) else {
        return source;
    };
    Cow::Owned(
        [
            "enable wgpu_ray_query;\n",
            head,
            include_str!("rays.wgsl"),
            tail,
        ]
        .concat(),
    )
}

// TLAS instances take a row-major 3x4 affine transform. The local box spans
// [-1,1] along each axis. Positions use the ground shader's world x/y/z.
fn slab(centre: Vec2, axis: Vec2, width: f32, base: f32, top: f32) -> [f32; 12] {
    let cross = axis.normalize().perp() * width;
    [
        axis.x,
        0.,
        cross.x,
        centre.x,
        0.,
        (top - base) * 0.5,
        0.,
        (top + base) * 0.5,
        axis.y,
        0.,
        cross.y,
        centre.y,
    ]
}
fn facade(f: &Facade) -> [f32; 12] {
    slab((f.a + f.b) * 0.5, (f.b - f.a) * 0.5, 0.035, f.base, f.top)
}
fn body(b: &Block) -> [f32; 12] {
    let [x, z, c, s] = b.at;
    let [length, width, top, base] = b.shape;
    // Inset the silhouette from the bumpers so the emitting vehicle does
    // not extinguish its own optics. Leave a small gap below the chassis.
    let car = length < 0. && width > 0.;
    let bottom = if car {
        base + 0.12 * (top - base)
    } else {
        base
    };
    // Include a penumbra on either side of the rounded person. The shader
    // measures coverage against the original radii, inside this wider box.
    let scale = if length > 0. && width < 0. {
        1.88
    } else {
        0.94
    };
    slab(
        Vec2::new(x, z),
        Vec2::new(c, s) * (length.abs() * scale),
        width.abs() * scale,
        bottom,
        top,
    )
}

pub(crate) struct Scene {
    unit: wgpu::Blas,
    tlas: wgpu::Tlas,
    count: usize,
}

impl Scene {
    pub fn layout() -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding: 25,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::AccelerationStructure {
                vertex_return: false,
            },
            count: None,
        }
    }

    pub fn entry(&self) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry {
            binding: 25,
            resource: self.tlas.as_binding(),
        }
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let corners: [[f32; 3]; 8] = [
            [-1., -1., -1.],
            [1., -1., -1.],
            [1., 1., -1.],
            [-1., 1., -1.],
            [-1., -1., 1.],
            [1., -1., 1.],
            [1., 1., 1.],
            [-1., 1., 1.],
        ];
        let vertices = [
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7,
            3, 1, 2, 6, 1, 6, 5,
        ]
        .map(|i| corners[i]);
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Wet shadow box"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::BLAS_INPUT,
        });
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count: vertices.len() as u32,
            index_format: None,
            index_count: None,
            flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
        };
        let unit = device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some("Wet street unit box"),
                flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles {
                descriptors: vec![size.clone()],
            },
        );
        let entry = wgpu::BlasBuildEntry {
            blas: &unit,
            geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                size: &size,
                vertex_buffer: &buffer,
                first_vertex: 0,
                vertex_stride: 12,
                index_buffer: None,
                first_index: None,
                transform_buffer: None,
                transform_buffer_offset: None,
            }]),
        };
        let mut tlas = device.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("Wet street occluders"),
            max_instances: INSTANCES,
            flags: wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        // The layout is also bound on dry frames before any lights are staged.
        tlas[0] = Some(wgpu::TlasInstance::new(
            &unit,
            slab(Vec2::ZERO, Vec2::X, 1., -1., 1.),
            0,
            0,
        ));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Initialize wet street geometry"),
        });
        encoder.build_acceleration_structures([&entry], [&tlas]);
        queue.submit([encoder.finish()]);
        Self {
            unit,
            tlas,
            count: 1,
        }
    }

    pub fn rebuild(&mut self, encoder: &mut wgpu::CommandEncoder, street: &Street) {
        let mut n = 0;
        let mut changed = false;
        let walls = street.walls.iter().map(|w| (facade(w), 0));
        let actors = street.blocks.iter().flatten().map(|b| {
            // Same signed half extents as the lamp bank. People and riders
            // have rounded silhouettes. The two-wheeler frame has two negatives.
            let person = b.shape[0] > 0. && b.shape[1] < 0.;
            (body(b), u32::from(person))
        });
        for (transform, kind) in walls.chain(actors) {
            // Most walls, posts and parked cars are stationary. Keep their
            // instances across frames, even if a moving actor needs an update.
            if let Some(old) = &self.tlas[n]
                && old.mask == 255
                && old.custom_data == kind
            {
                if old.transform != transform {
                    self.tlas[n].as_mut().unwrap().transform = transform;
                    changed = true;
                }
            } else {
                self.tlas[n] = Some(wgpu::TlasInstance::new(&self.unit, transform, kind, 255));
                changed = true;
            }
            n += 1;
        }
        if !changed && n == self.count {
            return;
        }
        for i in n..self.count {
            self.tlas[i] = None;
        }
        self.count = n;
        encoder.build_acceleration_structures([], [&self.tlas]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires SOP_WET_RAYS=1 and a Vulkan ray query adapter"]
    fn wet_ray_visibility_on_device() {
        use crate::test_device::ready;
        use std::time::Duration;
        use wgpu::BufferUsages as U;
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
        options.backends = wgpu::Backends::VULKAN;
        let instance = wgpu::Instance::new(options);
        let adapter =
            ready(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
        let mut desc = wgpu::DeviceDescriptor::default();
        configure(&adapter, Profile::Native, false, &mut desc);
        let (device, queue) = ready(adapter.request_device(&desc)).unwrap();
        assert!(enabled(&device));
        let mut scene = Scene::new(&device, &queue);
        let mut street = Street::new(true).unwrap();
        let query = include_str!("rays.wgsl").replace("@group(2)", "@group(0)");
        let sample = r#"
@group(0) @binding(0) var<storage, read_write> output:array<f32,2>;
@compute @workgroup_size(2) fn test(@builtin(global_invocation_id) id:vec3u) {
    let start = vec3f(f32(id.x)*4.,0.,0.);
    output[id.x] = wet_visibility(start,vec3f(0.,2.,10.),.1);
}"#;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(
                format!("enable wgpu_ray_query;\n{query}{sample}").into(),
            ),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("test"),
            compilation_options: Default::default(),
            cache: None,
        });
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 8,
                usage,
                mapped_at_creation: false,
            })
        };
        let values = buffer(U::STORAGE | U::COPY_SRC);
        let read = buffer(U::COPY_DST | U::MAP_READ);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                scene.entry(),
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: values.as_entire_binding(),
                },
            ],
        });
        let mut visibility = |street: &Street| -> [f32; 2] {
            let mut encoder = device.create_command_encoder(&Default::default());
            scene.rebuild(&mut encoder, street);
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
            encoder.copy_buffer_to_buffer(&values, 0, &read, 0, 8);
            let index = queue.submit([encoder.finish()]);
            read.map_async(wgpu::MapMode::Read, .., |v| v.unwrap());
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(index),
                    timeout: Some(Duration::from_secs(30)),
                })
                .unwrap();
            let result = bytemuck::pod_read_unaligned(&read.slice(..).get_mapped_range().unwrap());
            read.unmap();
            result
        };
        street.walls.push(Facade {
            a: Vec2::new(-1., 5.),
            b: Vec2::new(1., 5.),
            base: 0.,
            top: 4.,
        });
        assert_eq!(visibility(&street), [0., 1.]);
        // The next frame reuses the unchanged instance list.
        assert_eq!(visibility(&street), [0., 1.]);
        // A nearer glancing edge must not unmask an opaque blocker behind it.
        street.walls.push(Facade {
            a: Vec2::new(-1., 3.),
            b: Vec2::new(0.01, 3.),
            base: 0.,
            top: 4.,
        });
        assert_eq!(visibility(&street), [0., 1.]);
        street.walls.pop();
        // Moving the wall edge across the ray must produce progressively
        // softer shadow coverage, including positions between the old taps.
        street.walls[0].b.x = 0.055;
        let a = visibility(&street)[0];
        street.walls[0].b.x = 0.03;
        let b = visibility(&street)[0];
        assert!(0. < a && a < b && b < 1., "penumbra {a}, {b}");
        street.walls.clear();
        street.blockers(&[Block::from_source([4., -5.], 0., [-1.85, 0.86], 0., 1.6).unwrap()]);
        assert_eq!(visibility(&street), [1., 0.]);
        let pedestrian = |x| Block::from_source([x, -5.], 0., [0.15, -0.22], 0., 2.).unwrap();
        street.blocks.as_mut().unwrap()[0] = pedestrian(4.);
        assert_eq!(visibility(&street), [1., 0.]);
        street.blocks.as_mut().unwrap()[0] = pedestrian(4.13);
        let edge = visibility(&street)[1];
        assert!(edge > 0. && edge < 1., "pedestrian edge {edge}");
        // A person crossing the headlight should dim it over the width
        // of the lens, even on the outside of the original silhouette.
        let mut previous = 0.;
        for i in 1..=15 {
            street.blocks.as_mut().unwrap()[0] = pedestrian(4. + f64::from(i) * 0.02);
            let shown = visibility(&street)[1];
            assert!(
                (0. ..=0.24).contains(&(shown - previous)),
                "edge {i}: {previous} to {shown}"
            );
            previous = shown;
        }
        assert_eq!(previous, 1.);
        street.blocks.as_mut().unwrap().clear();
        assert_eq!(visibility(&street), [1., 1.]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn wet_ray_shader_uses_ground_space() {
        let ground =
            |base: String| crate::source_mirror::ground_shader_variant(&base, true).unwrap();
        for source in [
            ground(crate::native_asphalt::shader().unwrap()),
            ground(crate::native_setts::shader().unwrap()),
            ground(crate::native_pavement::shader().unwrap()),
            crate::static_tram::shader(false).unwrap(),
            crate::static_tram::shader(true).unwrap(),
            crate::static_tram::charles_setts_shader().unwrap(),
        ] {
            let code = shader(source.into());
            assert_eq!(code.matches("enable wgpu_ray_query;").count(), 1);
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::RAY_QUERY,
            )
            .validate(&module)
            .unwrap();
        }
    }
    #[test]
    fn oriented_instances_use_world_coordinates_and_signed_halves() {
        let wall = Facade {
            a: Vec2::new(1., -3.),
            b: Vec2::new(5., 3.),
            base: 11.,
            top: 24.,
        };
        let m = facade(&wall);
        for (u, p, y) in [(-1., wall.a, wall.base), (1., wall.b, wall.top)] {
            assert_eq!(Vec2::new(m[0] * u + m[3], m[8] * u + m[11]), p);
            assert_eq!(m[5] * u + m[7], y);
        }
        let car = Block::from_source([4., 3.], std::f64::consts::FRAC_PI_2, [-2., 0.9], 20., 1.6)
            .unwrap();
        let m = body(&car);
        assert!(m[8] < -1.8 && m[2] > 0.8 && m[7] - m[5] > 20.);
        assert_eq!((m[3], m[11]), (4., -3.));
    }
}
