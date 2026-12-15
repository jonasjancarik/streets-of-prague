//! Source's distant rigid body still reads the same dents. The 80-byte
//! instance keeps its layout: only affected rows carry a DENT_STEP index.
//! Pack after both cohorts preflight, before stable class/visibility scatter.
use super::{
    Tagged,
    near::dents::{Dents, WGSL},
};
use anyhow::{Result, ensure};
const PER_LINE: usize = 16;
const WIDTH: u32 = 16 * PER_LINE as u32;
pub(super) const fn bytes(count: usize) -> usize {
    count.next_multiple_of(PER_LINE) * size_of::<Dents>()
}
pub(crate) struct Bank {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    texture: wgpu::Texture,
    rows: Vec<Dents>,
    used: usize,
}
impl Bank {
    pub fn allocate(count: usize) -> Result<Vec<Dents>> {
        let mut rows = Vec::new();
        let size = count.next_multiple_of(PER_LINE);
        rows.try_reserve_exact(size)?;
        ensure!(rows.capacity() == size, "far dent allocation");
        rows.resize(size, Dents::default());
        Ok(rows)
    }
    pub fn new(
        device: &wgpu::Device,
        rows: Vec<Dents>,
        layout: Option<wgpu::BindGroupLayout>,
    ) -> Self {
        let layout = layout.unwrap_or_else(|| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source far body impacts"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            })
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source far blow rows"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: (rows.len() / PER_LINE) as u32,
                depth_or_array_layers: 1,
            },
            format: wgpu::TextureFormat::Rgba32Uint,
            dimension: wgpu::TextureDimension::D2,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            mip_level_count: 1,
            sample_count: 1,
            view_formats: &[],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &layout,
            label: Some("Source far impacts"),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            }],
        });
        Self {
            layout,
            bind,
            texture,
            rows,
            used: 0,
        }
    }
    pub fn bytes(&self) -> usize {
        self.rows.len() * size_of::<Dents>()
    }
    pub fn grow_from(&mut self, old: &Self, queue: &wgpu::Queue) {
        self.used = old.used;
        self.rows[..self.used].copy_from_slice(&old.rows[..self.used]);
        self.write(queue, 0..self.used);
    }
    fn write(&self, queue: &wgpu::Queue, changed: std::ops::Range<usize>) -> u64 {
        if changed.is_empty() {
            return 0;
        }
        let y = changed.start / PER_LINE;
        let end = changed.end.div_ceil(PER_LINE);
        let data = bytemuck::cast_slice(&self.rows[y * PER_LINE..end * PER_LINE]);
        let mut dst = self.texture.as_image_copy();
        dst.origin.y = y as u32;
        queue.write_texture(
            dst,
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 16),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: WIDTH,
                height: (end - y) as u32,
                depth_or_array_layers: 1,
            },
        );
        data.len() as u64
    }
    pub(super) fn publish<'a>(
        &mut self,
        queue: &wgpu::Queue,
        scratch: &mut [Tagged],
        rows: impl Iterator<Item = (usize, &'a Dents)>,
    ) -> u64 {
        let dirty = pack(scratch, &mut self.rows, &mut self.used, rows);
        self.write(queue, dirty)
    }
}
fn pack<'a>(
    scratch: &mut [Tagged],
    mirror: &mut [Dents],
    used: &mut usize,
    rows: impl Iterator<Item = (usize, &'a Dents)>,
) -> std::ops::Range<usize> {
    let mut dirty = mirror.len()..0;
    let old = *used;
    *used = 0;
    for (index, (slot, dents)) in rows.enumerate() {
        // The shader uses the same integer marker as car.ts. Far paint.w
        // values 1 and 2 remain reserved for ordinary and burnt bodies.
        let burnt = scratch[slot].packed.paint[3] == 2.;
        scratch[slot].packed.paint[3] = ((index + 1) * 2048 + usize::from(burnt) * 128) as f32;
        if index >= old || bytemuck::bytes_of(&mirror[index]) != bytemuck::bytes_of(dents) {
            dirty.start = dirty.start.min(index);
            dirty.end = index + 1;
            mirror[index] = *dents;
        }
        *used = index + 1;
    }
    dirty.start.min(dirty.end)..dirty.end
}

#[test]
fn dirty_rows_follow_the_packed_marker_across_shrinks_and_reuse() {
    use super::{MAX_CANDIDATES, Packed};
    let mut vehicle = sop_core::driving::Car::from_profile(
        sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Hatch, None).unwrap(),
        0.,
        0.,
        0.,
    )
    .unwrap();
    let mut state = sop_core::damage::DentState::default();
    state.dent(3.9, 1.75, 1.8, 0.5, 2., None).unwrap();
    vehicle.restore_dents(state).unwrap();
    let dents = Dents::from_car(&vehicle);
    let mut used = 0;
    let mut mirror = Bank::allocate(MAX_CANDIDATES).unwrap();
    let original = Tagged {
        class: 0,
        visible: true,
        packed: Packed {
            model: [[0.; 4]; 4],
            paint: [1.; 4],
        },
    };
    let mut scratch = vec![original; MAX_CANDIDATES];
    for (count, expected) in [
        (17, 0..17),
        (17, 0..0),
        (1, 0..0),
        (0, 0..0),
        (MAX_CANDIDATES, 0..MAX_CANDIDATES),
    ] {
        scratch.fill(original);
        assert_eq!(
            pack(
                &mut scratch,
                &mut mirror,
                &mut used,
                (0..count).rev().map(|i| (i, &dents))
            ),
            expected
        );
        for (i, t) in scratch.iter().enumerate() {
            assert_eq!(
                t.packed.paint[3] as usize,
                if i < count { (count - i) * 2048 } else { 1 }
            );
        }
        assert_eq!(used, count);
    }
    scratch[0].packed.paint[3] = 2.;
    pack(
        &mut scratch,
        &mut mirror,
        &mut used,
        (0..MAX_CANDIDATES).rev().map(|i| (i, &dents)),
    );
    assert_eq!(
        scratch[0].packed.paint[3] as usize,
        MAX_CANDIDATES * 2048 + 128
    );
    assert_eq!(bytes(17), 32 * 256);
}
fn edit(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "far traffic damage seam: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}

// Only the production World module owns the traffic entry. Do not inject a
// car binding into the many custom materials derived from that template.
pub(crate) fn shader(mut source: String) -> Result<String> {
    edit(
        &mut source,
        "@location(5) wear_original:vec3<f32>,",
        "@location(5) wear_original:vec3<f32>,@location(6) impact:vec4<f32>,",
    )?;
    edit(
        &mut source,
        "let world=model*vec4(position,1.);var traffic_out:Output;",
        r#"
 var traffic_out:Output;
 var p=position;var n=normal;
 if paint.w>=2048. {
  let index=u32(paint.w)/2048u-1u;
  let movement=dent_move(position,index);
  p+=movement;n=dent_normal(position,normal,index);
  // Car.burn retains blows, but charBody clears the tint mask and blue glass.
  if (u32(paint.w)&128u)==0u {
   traffic_out.impact=impact_vertex(position,normal,color,painted,movement,false,index);
  }
 }
 let world=model*vec4(p,1.);"#,
    )?;
    edit(
        &mut source,
        "traffic_transform_normal(model,normal)",
        "traffic_transform_normal(model,n)",
    )?;

    edit(
        &mut source,
        "let worn=source_car_wear(i.color,i.wear_local",
        "let hit=impact_finish(i.color,i.wear_local,i.impact,true);let worn=source_car_wear(hit.rgb,i.wear_local",
    )?;
    edit(
        &mut source,
        "traffic_out.color=vec3(g,g,g*1.05);",
        "traffic_out.color=vec3(g,g,g*1.05);traffic_out.wear_original=traffic_out.color;",
    )?;
    source.push_str(&blow_shader()?);
    Ok(source)
}
pub(super) fn blow_shader() -> Result<String> {
    let mut code = WGSL.to_owned();
    edit(
        &mut code,
        "@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;",
        r#"
@group(1) @binding(0) var far_impacts:texture_2d<u32>;
fn far_blow(instance:u32,row:u32)->vec4<f32>{
 let uv=vec2<i32>(i32((instance%16u)*16u+row),i32(instance/16u));
 return bitcast<vec4<f32>>(textureLoad(far_impacts,uv,0));
}"#,
    )?;
    crate::road_pose::dent_reads(&mut code, "dents_bank[instance]", "far_blow")?;
    Ok(code)
}
