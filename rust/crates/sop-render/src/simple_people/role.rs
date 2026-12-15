//! A static FigureKit view of an existing role pose bank. No extra GPU buffer,
//! image, actor, controller or dynamic binding is created when a claim changes.
use super::*;
use crate::road_pose::{Bank, Mode};
crate::antialiasing::visit::fields!(Proxy; pipeline);
#[derive(Clone)]
struct Proxy {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    pipeline: crate::antialiasing::Pipeline,
}
impl Proxy {
    fn new(
        r: &Renderer,
        layout: &wgpu::BindGroupLayout,
        mode: Mode,
        shape: &super::shadows::Proxy,
    ) -> Result<Self> {
        let code = transport(super::shadows::WGSL.to_owned(), mode)?;
        let shader = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("same role FigureKit fixed sun stand-in"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let layout = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("same role bank sun stand-in layout"),
                bind_group_layouts: &[Some(&r.camera_layout), Some(layout)],
                immediate_size: 0,
            });
        const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0=>Float32x3];
        let pipeline = crate::antialiasing::create_fixed(
            &r.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("same role FigureKit fixed depth sun"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_people_shadow"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 12,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            },
        );
        Ok(Self {
            vertices: shape.vertices.clone(),
            indices: shape.indices.clone(),
            pipeline,
        })
    }
    fn draw<'a>(
        &'a self,
        bind: &'a wgpu::BindGroup,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        instances: std::ops::Range<u32>,
    ) {
        let count = instances.end - instances.start;
        p.set_pipeline(&self.pipeline);
        p.set_bind_group(1, bind, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.draw_indexed(0..24, 0, instances);
        stats.actor_draws += 1;
        stats.simple_person_draws += 1;
        stats.simple_person_instances += u64::from(count);
        stats.triangles += u64::from(count) * 8;
    }
}
crate::antialiasing::visit::fields!(Role; legacy, source, proxy);
pub(crate) struct Role {
    proxy: Option<Proxy>,
    indices: wgpu::Buffer,
    parts: wgpu::Buffer,
    positions: wgpu::Texture,
    normals: wgpu::Texture,
    count: u32,
    pub rows: u32,
    bind: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    legacy: crate::sun_shadows::Pipeline,
    source: Option<crate::sun_shadows::Pipeline>,
}
pub(crate) fn shader_for(profile: Option<SourceProfile>, mode: Mode) -> Result<String> {
    transport(shader(profile)?, mode)
}
fn transport(mut s: String, mode: Mode) -> Result<String> {
    if mode == Mode::UintTexture {
        crate::road_pose::replace_one(
            &mut s,
            "@group(1) @binding(0) var<storage,read> people:array<SimplePerson>;",
            "@group(1) @binding(0) var role_people:texture_2d<u32>;",
        )?;
        crate::road_pose::replace_one(&mut s, "let p=people[index];", "let p=role_person(index);")?;
        s.push_str("\nfn role_word(at:u32)->vec4<u32>{return textureLoad(role_people,vec2<i32>(i32(at%256u),i32(at/256u)),0);}\nfn role_float(at:u32)->vec4<f32>{return bitcast<vec4<f32>>(textureLoad(role_people,vec2<i32>(i32(at%256u),i32(at/256u)),0));}\nfn role_person(index:u32)->SimplePerson{let at=index*10u;return SimplePerson(mat4x4<f32>(role_float(at),role_float(at+1u),role_float(at+2u),role_float(at+3u)),role_word(at+4u),role_float(at+5u),role_float(at+6u),role_float(at+7u),role_float(at+8u),role_float(at+9u));}\n");
    }
    Ok(s)
}
impl Role {
    pub fn new(r: &Renderer, pose: &Bank, mode: Mode) -> Result<Option<Self>> {
        let Some(p) = r.simple_people.as_ref() else {
            return Ok(None);
        };
        p.check(r)?;
        // Role draws use a runtime array of SimplePerson in the checked CityPose bank.
        // A bank from a smaller service must also fit this shared program's layout.
        let bytes = super::INSTANCE_BYTES as u64;
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("same role bank FigureKit view"),
                entries: &[mode.entry(0, bytes), texture_entry(1), texture_entry(2)],
            });
        let bind = Self::binding(r, &layout, pose, &p.positions, &p.normals);
        let profile = p.scene.as_ref().map(|s| s.profile);
        let shared = match profile {
            Some(SourceProfile::BaseLightingAtmosphereNoPost) => Some(
                &r.shared_atmosphere
                    .as_ref()
                    .context("same role coarse atmosphere")?
                    .layout,
            ),
            Some(_) => Some(
                r.shared_lighting
                    .as_ref()
                    .context("same role coarse lighting")?
                    .layout(),
            ),
            None => None,
        };
        let legacy = pipeline(
            r,
            &shader_for(None, mode)?,
            &layout,
            &p._empty_layout,
            None,
            1,
        );
        let source = profile
            .map(|profile| -> Result<crate::sun_shadows::Pipeline> {
                Ok(pipeline(
                    r,
                    &shader_for(Some(profile), mode)?,
                    &layout,
                    &p._empty_layout,
                    shared,
                    p.scene.as_ref().unwrap().samples,
                ))
            })
            .transpose()?;
        Ok(Some(Self {
            proxy: p
                .shadow
                .as_ref()
                .map(|shape| Proxy::new(r, &layout, mode, shape))
                .transpose()?,
            indices: p.indices.clone(),
            parts: p.parts.clone(),
            positions: p.positions.clone(),
            normals: p.normals.clone(),
            count: p.count,
            rows: p.frame.rows,
            bind,
            layout,
            empty: p.empty.clone(),
            legacy,
            source,
        }))
    }
    pub(crate) fn for_pose(&self, r: &Renderer, pose: &Bank) -> Self {
        Self {
            proxy: self.proxy.clone(),
            indices: self.indices.clone(),
            parts: self.parts.clone(),
            positions: self.positions.clone(),
            normals: self.normals.clone(),
            count: self.count,
            rows: self.rows,
            bind: Self::binding(r, &self.layout, pose, &self.positions, &self.normals),
            layout: self.layout.clone(),
            empty: self.empty.clone(),
            legacy: self.legacy.clone(),
            source: self.source.clone(),
        }
    }
    fn binding(
        r: &Renderer,
        layout: &wgpu::BindGroupLayout,
        pose: &Bank,
        positions: &wgpu::Texture,
        normals: &wgpu::Texture,
    ) -> wgpu::BindGroup {
        Self::binding_device(&r.device, layout, pose, positions, normals)
    }
    pub fn binding_device(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        pose: &Bank,
        positions: &wgpu::Texture,
        normals: &wgpu::Texture,
    ) -> wgpu::BindGroup {
        let position = positions.create_view(&Default::default());
        let normal = normals.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("same role pose and authenticated FigureKit VAT"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: pose.binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&position),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&normal),
                },
            ],
        })
    }
    pub fn binding_inputs(&self) -> (wgpu::BindGroupLayout, wgpu::Texture, wgpu::Texture) {
        (
            self.layout.clone(),
            self.positions.clone(),
            self.normals.clone(),
        )
    }
    pub fn install_binding(&mut self, bind: wgpu::BindGroup) {
        self.bind = bind;
    }
    pub fn check(&self, r: &Renderer) -> Result<()> {
        let p = r
            .simple_people
            .as_ref()
            .context("actual role FigureKit owner absent")?;
        p.check(r)?;
        ensure!(
            p.indices == self.indices
                && p.parts == self.parts
                && p.positions == self.positions
                && p.normals == self.normals
                && match (&p.shadow, &self.proxy) {
                    (None, None) => true,
                    (Some(shape), Some(proxy)) => {
                        shape.vertices == proxy.vertices && shape.indices == proxy.indices
                    }
                    _ => false,
                },
            "role FigureKit replaced before same-bank retirement"
        );
        Ok(())
    }
    pub fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        source: bool,
        shadow: bool,
        simple: bool,
        instances: std::ops::Range<u32>,
    ) {
        let count = instances.end - instances.start;
        if count == 0 {
            return;
        }
        if source
            && shadow
            && simple
            && let Some(proxy) = &self.proxy
        {
            proxy.draw(&self.bind, p, stats, instances);
            return;
        }
        let pipeline = if source {
            self.source.as_ref().unwrap()
        } else {
            &self.legacy
        };
        p.set_pipeline(if shadow {
            crate::sun_shadows::Pipeline::depth_ref(pipeline)
        } else {
            pipeline
        });
        p.set_bind_group(1, &self.bind, &[]);
        if source {
            p.set_bind_group(2, &self.empty, &[]);
        }
        p.set_vertex_buffer(0, self.parts.slice(..));
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..self.count, 0, instances);
        stats.actor_draws += 1;
        stats.simple_person_draws += 1;
        stats.simple_person_instances += u64::from(count);
        stats.triangles += u64::from(self.count) * u64::from(count) / 3;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coarse_role_uses_same_ten_vec4_record_on_storage_and_portable() {
        for profile in [
            None,
            Some(SourceProfile::BaseLightingNoPost),
            Some(SourceProfile::BaseLightingAtmosphereNoPost),
        ] {
            let storage = shader_for(profile, Mode::Storage).unwrap();
            assert!(storage.contains("let p=people[index]"));
            let portable = shader_for(profile, Mode::UintTexture).unwrap();
            assert!(!portable.contains("var<storage"));
            assert!(portable.contains("index*10u"));
            assert!(portable.contains("role_float(at+9u)"));
            for code in [storage, portable] {
                let module = wgpu::naga::front::wgsl::parse_str(&code)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::empty(),
                )
                .validate(&module)
                .unwrap();
            }
        }
        for mode in [Mode::Storage, Mode::UintTexture] {
            let code = transport(super::super::shadows::WGSL.to_owned(), mode).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&code)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
            assert!(
                module
                    .entry_points
                    .iter()
                    .all(|e| e.stage == wgpu::naga::ShaderStage::Vertex),
                "same stand-in is a fixed depth-only pass"
            );
        }
    }
}
