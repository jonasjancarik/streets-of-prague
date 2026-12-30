//! Native clipping inputs share the existing tram materials, owners and depth.
use super::*;
use sop_world::facade_shade::RasterProjection as Geometry;

pub(super) struct Ready {
    pub layout: wgpu::BindGroupLayout,
    pub pipeline: [crate::antialiasing::Pipeline; 2],
}
crate::antialiasing::visit::fields!(Ready; pipeline);
pub(super) struct Gpu {
    data: wgpu::Buffer,
    header: wgpu::Buffer,
    bind: wgpu::BindGroup,
    references: u32,
}
impl Gpu {
    pub fn bytes(&self) -> usize {
        (self.data.size() + self.header.size()) as usize
    }
    pub fn draw<'a>(
        &'a self,
        ready: &'a Ready,
        pass: &mut wgpu::RenderPass<'a>,
        kind: Kind,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        pass.set_pipeline(&ready.pipeline[usize::from(kind == Kind::Trambed)]);
        pass.set_bind_group(2, &self.bind, &[]);
        pass.draw(0..3, 0..self.references);
        stats.static_tram_draws += 1;
        stats.static_tram_double_draws += 1;
        stats.static_tram_rail_draws += u64::from(kind == Kind::Rail);
        stats.surface_standard_draws += u64::from(kind == Kind::Rail);
        stats.static_tram_indices += u64::from(self.references) * 3;
        stats.triangles += u64::from(self.references);
    }
}
pub(super) struct Plan {
    offsets: [u32; 4],
    counts: [u32; 4],
    pub bytes: usize,
    pub bounds: Option<[[f32; 3]; 2]>,
}
impl Plan {
    pub fn new(geometry: &Geometry) -> Result<Self> {
        ensure!(
            geometry.stored_vertices() <= crate::projection_pages::MAX_VERTICES
                && geometry.draw_indices() <= crate::projection_pages::MAX_VERTICES * 3,
            "native tram complete geometry bounds"
        );
        let patches = crate::projection_pages::Plan::new(
            geometry.patches.vertices().len(),
            geometry.patches.indices(),
        )
        .map_err(anyhow::Error::msg)?;
        let sources = geometry.sources();
        let receivers = geometry.receivers();
        let pieces = geometry.pieces();
        let references = geometry.references();
        ensure!(
            sources.len() <= 24576
                && pieces.len() <= 32768
                && references.len() <= crate::projection_pages::MAX_VERTICES,
            "native tram input counts"
        );
        let mut next = 0usize;
        for piece in pieces {
            ensure!(
                piece.first as usize == next && piece.count > 0 && piece.count <= 32,
                "native tram ordered complete receiver range"
            );
            next = next
                .checked_add(piece.count as usize)
                .context("native tram reference overflow")?;
            ensure!(
                next <= references.len(),
                "native tram receiver range domain"
            );
            geometry.source_piece(piece).map_err(anyhow::Error::msg)?;
            let rows = &references[piece.first as usize..next];
            ensure!(
                rows.iter().all(|&id| (id as usize) < receivers.len()),
                "native tram receiver domain"
            );
            ensure!(
                rows.windows(2)
                    .all(|ids| receivers[ids[0] as usize].order < receivers[ids[1] as usize].order),
                "native tram original receiver order"
            );
        }
        ensure!(next == references.len(), "native tram unowned references");
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for source in sources {
            let origin = source[0];
            for p in source {
                ensure!(
                    p.iter().all(|v| v.is_finite()) && (0. ..=1.).contains(&p[3]),
                    "native tram finite Source input"
                );
                ensure!(
                    (p[0] - origin[0]).is_finite() && (p[2] - origin[2]).is_finite(),
                    "native tram finite Source local basis"
                );
                bounds[0][0] = bounds[0][0].min(p[0]);
                bounds[1][0] = bounds[1][0].max(p[0]);
                bounds[0][2] = bounds[0][2].min(p[2]);
                bounds[1][2] = bounds[1][2].max(p[2]);
            }
        }
        for row in receivers {
            for p in row.points {
                ensure!(
                    p.iter().all(|v| v.is_finite()),
                    "native tram finite actual receiver"
                );
                bounds[0][1] = bounds[0][1].min(p[1]);
                bounds[1][1] = bounds[1][1].max(p[1]);
            }
        }
        if let Some(patch) = geometry.patches.bounds() {
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(patch[0][k]);
                bounds[1][k] = bounds[1][k].max(patch[1][k]);
            }
        }
        let counts = [
            sources.len(),
            receivers.len(),
            pieces.len(),
            references.len(),
        ]
        .map(|n| u32::try_from(n).map_err(anyhow::Error::msg));
        let [a, b, c, d] = counts;
        let counts = [a?, b?, c?, d?];
        let offsets = [
            0,
            counts[0] * 12,
            counts[0] * 12 + counts[1] * 12,
            counts[0] * 12 + counts[1] * 12 + counts[2] * 4,
        ];
        let data = (offsets[3] as usize + references.len() * 2) * 4;
        let bytes = patches
            .bytes
            .checked_add(if references.is_empty() { 0 } else { data + 32 })
            .context("native tram upload byte overflow")?;
        // Include ALL storage/metadata and exact meshes under the original
        // maximum physical projection representation, not a new GPU ceiling.
        ensure!(
            bytes
                <= crate::projection_pages::MAX_VERTICES * 16
                    + crate::projection_pages::MAX_VERTICES * 3 * 4,
            "native tram complete GPU byte bound"
        );
        let bounds =
            (!references.is_empty() || !geometry.patches.indices().is_empty()).then_some(bounds);
        ensure!(
            bounds.is_none_or(|b| b.iter().flatten().all(|v| v.is_finite())),
            "native tram projection bounds"
        );
        Ok(Self {
            offsets,
            counts,
            bytes,
            bounds,
        })
    }
}
pub(super) fn upload(r: &crate::Renderer, geometry: &Geometry, plan: &Plan) -> Result<Option<Gpu>> {
    if plan.counts[3] == 0 {
        return Ok(None);
    }
    let words = plan.offsets[3] as usize + plan.counts[3] as usize * 2;
    ensure!(
        words * 4 <= r.device.limits().max_storage_buffer_binding_size as usize,
        "native tram storage binding limit"
    );
    let data = crate::buffer_upload::create_filled(
        &r.device,
        "tram actual Source/receiver inputs",
        words * 4,
        wgpu::BufferUsages::STORAGE,
        |bytes| {
            let mut at = 0usize;
            let mut put = |word: u32| {
                bytes
                    .slice(at * 4..at * 4 + 4)
                    .copy_from_slice(&word.to_ne_bytes());
                at += 1;
            };
            for source in geometry.sources() {
                for p in source {
                    for value in p {
                        put(value.to_bits());
                    }
                }
            }
            for row in geometry.receivers() {
                for p in row.points {
                    for value in p {
                        put(value.to_bits());
                    }
                    put(0);
                }
            }
            for piece in geometry.pieces() {
                for word in [piece.source, piece.path, piece.first, piece.count] {
                    put(word);
                }
            }
            for (id, piece) in geometry.pieces().iter().enumerate() {
                for &receiver in &geometry.references()
                    [piece.first as usize..(piece.first + piece.count) as usize]
                {
                    put(u32::from(receiver));
                    put(id as u32);
                }
            }
            if at != words {
                return Err("native tram input word count".to_owned());
            }
            Ok(())
        },
    )?;
    let header = crate::buffer_upload::create(
        &r.device,
        "tram complete clipping counts",
        bytemuck::cast_slice(&[plan.offsets, plan.counts]),
        wgpu::BufferUsages::UNIFORM,
    )?;
    let ready = r.static_tram.as_ref().context("native tram kit absent")?;
    let view = ready.ground._texture.create_view(&Default::default());
    let [ra, rb, rc] = r.ground_relief_atlas()?.entries();
    let bind = r.wet_receivers()?.bind(
        &r.device,
        &ready.projection.layout,
        "tram actual bounded clipping input",
        &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ready.cut.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: ready.ground._uniform.as_entire_binding(),
            },
            ra,
            rb,
            rc,
            wgpu::BindGroupEntry {
                binding: 6,
                resource: data.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: header.as_entire_binding(),
            },
        ],
    );
    Ok(Some(Gpu {
        data,
        header,
        bind,
        references: plan.counts[3],
    }))
}
pub(super) fn shader() -> Result<String> {
    let mut code = super::shader(false)?;
    for (old, new) in [
        (
            "@fragment fn fs_tram_rail(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>",
            "fn raster_material_rail(i:Output,front:bool)->vec4<f32>",
        ),
        (
            "@fragment fn fs_tram_gravel(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>",
            "fn raster_material_gravel(i:Output,front:bool)->vec4<f32>",
        ),
    ] {
        ensure!(code.contains(old), "tram original material entry moved");
        code = code.replace(old, new);
    }
    let start = code
        .find("struct Output")
        .context("tram actual shared output")?;
    let end = start + code[start..].find("};").context("tram shared output end")?;
    code.insert_str(end,"@location(8) @interpolate(flat) projection:vec3<u32>,@location(9) @interpolate(perspective,sample) projection_local:vec3<f32>,");
    code.push_str(include_str!(
        "../../../../shaders/static_tram_projection.wgsl"
    ));
    Ok(code)
}
pub(super) fn variants(
    r: &crate::Renderer,
    samples: u32,
) -> Result<(wgpu::BindGroupLayout, impl Fn(usize) -> crate::antialiasing::Pipeline + '_)> {
    ensure!(
        r.device.limits().max_inter_stage_shader_variables >= 12,
        "native tram clipping varying capability"
    );
    let mut entries = super::layout_entries().to_vec();
    r.wet_receivers()?.extend_layout(&mut entries);
    for (binding, ty, size) in [
        (6, wgpu::BufferBindingType::Storage { read_only: true }, 4),
        (7, wgpu::BufferBindingType::Uniform, 32),
    ] {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(size),
            },
            count: None,
        });
    }
    let layout = r
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native tram clipping layout"),
            entries: &entries,
        });
    let asphalt = r
        .native_asphalt
        .as_ref()
        .context("native tram asphalt kit")?;
    let shared = r
        .shared_atmosphere
        .as_ref()
        .context("native tram shared atmosphere")?;
    let pipeline_layout = r
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native tram actual visibility"),
            bind_group_layouts: &[
                Some(&r.camera_layout),
                Some(&asphalt.layout),
                Some(&layout),
                Some(&shared.layout),
            ],
            immediate_size: 0,
        });
    let module = crate::portable_depth::create_with_quality(
        &r.device,
        wgpu::ShaderModuleDescriptor {
            label: Some("native tram original Source/receiver clipping"),
            source: wgpu::ShaderSource::Wgsl(shader()?.into()),
        },
        r.shadow_quality(),
    );
    let build = move |slot: usize| {
        let entry = ["fs_tram_projected_rail", "fs_tram_projected_gravel"][slot];
        crate::antialiasing::create(
            &r.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("native tram original Source visibility"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_tram_projected"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: -8,
                        slope_scale: -2.,
                        clamp: 0.,
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            },
        )
    };
    Ok((layout, build))
}

#[cfg(test)]
mod tests {
    #[test]
    fn actual_projected_materials_parse_and_validate_without_relaxing_derivatives() {
        let source = super::shader().unwrap();
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        for name in [
            "vs_tram_projected",
            "fs_tram_projected_rail",
            "fs_tram_projected_gravel",
        ] {
            assert!(module.entry_points.iter().any(|entry| entry.name == name));
        }
    }
}
