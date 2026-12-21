//! Street furniture with its own mesh bank and printed sheets (assets/street-props and
//! assets/street-ads): citylights, advertising columns, billboards and shelter posters.
//! It shares the bins' pose buffer, layouts and camera transaction; one draw per model
//! and level of detail.
use super::*;
use sop_world::{
    furniture_placement::Kind,
    native_bins::street_props::{BYTES, MESHES, Model, VERTICES},
};
use wgpu::util::DeviceExt;

/// Vertices, then the indices that the ranges in `MESHES` count.
const SOURCE: &[u8; BYTES] = include_bytes!("../../../../assets/street-props.bin");
/// Two 2048 px sheets, with their mips.
pub(super) const TEXTURES: u64 = 2 * 22_369_620;
pub(super) const BUFFER: u64 = BYTES as u64;
/// Surveyed kinds that these models replace.
pub(super) fn replaces(kind: Kind) -> bool {
    use Kind::*;
    matches!(kind, AdvertisingColumn | Billboard | DoubleBillboard | LitBillboard | LitDoubleBillboard | StreetProp)
}
pub(super) struct Bank {
    mesh: wgpu::Buffer,
    sheets: [wgpu::Texture; 2],
    bind: wgpu::BindGroup,
}
impl Bank {
    pub(super) fn upload(
        renderer: &Renderer,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        street: &street::Bank,
    ) -> Result<Self> {
        let upload = |src: &[u8]| -> Result<wgpu::Texture> {
            let pixels = image::load_from_memory_with_format(src, image::ImageFormat::WebP)?.into_rgba8();
            ensure!(pixels.dimensions() == (2048, 2048), "street advertisement sheet");
            Ok(renderer
                .picture(pixels.as_raw(), [2048, 2048], true)?
                .prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb))
        };
        let sheets = [
            upload(include_bytes!("../../../../assets/street-ads-a.webp"))?,
            upload(include_bytes!("../../../../assets/street-ads-b.webp"))?,
        ];
        let bind = street.bind_sheets(renderer, layout, sampler, &sheets[0], &sheets[1]);
        let mesh = renderer.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("street props"),
            contents: SOURCE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        });
        Ok(Self { mesh, sheets, bind })
    }
    pub(super) fn texture_bytes(&self) -> u64 {
        self.sheets.iter().map(crate::texture_resolution::rgba_texture_bytes).sum()
    }
}
/// What this frame draws: a run of poses for every model and level of detail.
#[derive(Default)]
pub(super) struct Visible {
    first: u32,
    counts: [[u32; 2]; MESHES.len()],
    sorted: Vec<(u8, [f32; 16])>,
    /// What the lit units throw on the pavement, the walls and whoever passes.
    pub(super) lights: Vec<crate::street_lamps::Pool>,
}
/// At most this many lit units light their surroundings at once.
const LIGHTS: usize = 96;
/// Half the length across the poster and half the width along it, metres, and the strength.
fn spill(model: usize) -> Option<[f32; 3]> {
    use Model::*;
    Some(match Model::ALL[model] {
        Citylight | DigitalCitylight | Print => [3.4, 1.9, 0.34],
        LampPanel => [3.6, 2.2, 0.16],
        GlazedColumn => [3.6, 3.6, 0.36],
        LitBillboard | LitDoubleBillboard => [6.5, 4.5, 0.22],
        _ => return None,
    })
}
impl Visible {
    pub(super) fn new() -> Self {
        Self { sorted: Vec::with_capacity(paving::CAPACITY), lights: Vec::with_capacity(LIGHTS), ..Default::default() }
    }
    pub(super) fn bytes(&self) -> usize {
        self.sorted.capacity() * size_of::<(u8, [f32; 16])>() + self.lights.capacity() * 48
    }
}
impl Frame {
    pub(super) fn prepare_props(&mut self, camera: &CameraUniform, [seconds, dark]: [f64; 2], status: &mut Status) {
        let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection);
        let eye = glam::Vec3::from_slice(&camera.eye);
        self.props.sorted.clear();
        self.props.counts = Default::default();
        self.props.lights.clear();
        self.props.first = (MAX_INSTANCES + self.paving.len()) as u32;
        let room = paving::CAPACITY - self.paving.len();
        for pin in &self.next_pins {
            for p in pin.receipt.props() {
                let mesh = &MESHES[p.model as usize];
                let away = eye.distance(glam::Vec3::from_slice(&p.matrix[12..15]));
                // Before the view test: a unit behind the camera still lights the ground ahead.
                if dark > 0.02
                    && away < 260.
                    && self.props.lights.len() < LIGHTS
                    && let Some([across, along, strength]) = spill(p.model as usize)
                {
                    let glow = strength * dark.min(1.) as f32;
                    self.props.lights.push(crate::street_lamps::Pool {
                        at: [p.matrix[12], p.matrix[14], p.matrix[13], 0.],
                        shape: [p.matrix[8], p.matrix[10], across, along],
                        colour: [glow, glow * 0.97, glow * 0.9, 0.],
                    });
                }
                if (status.street && away > mesh.reach)
                    || self.props.sorted.len() >= room
                    || !crate::city_cars::visible(mesh.bounds, clip * glam::Mat4::from_cols_array(&p.matrix))
                {
                    continue;
                }
                let plain = usize::from(!status.street || away > mesh.near);
                let mut m = p.matrix;
                // The unused affine row carries the design and the screens' clock.
                m[3] = f32::from(p.design);
                m[7] = seconds.rem_euclid(9. * 13.) as f32;
                self.props.counts[p.model as usize][plain] += 1;
                self.props.sorted.push((p.model as u8 * 2 + plain as u8, m));
            }
        }
        self.props.sorted.sort_unstable_by_key(|p| p.0);
        self.paving.extend(self.props.sorted.iter().map(|p| p.1));
        status.props_visible = self.props.sorted.len() as u32;
    }
}
impl ReadyBins {
    pub(crate) fn prop_lights(&self) -> &[crate::street_lamps::Pool] {
        &self.frame.props.lights
    }
    pub(super) fn draw_props<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats, shadow: bool) {
        if self.frame.status.props_visible == 0 {
            return;
        }
        let pipeline = &self.pipelines[2];
        if shadow {
            p.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(pipeline));
        } else {
            p.set_pipeline(pipeline);
        }
        p.set_bind_group(1, &self.pose_bind, &[]);
        p.set_bind_group(2, &self.props_bank.bind, &[]);
        let split = VERTICES as u64 * 44;
        p.set_vertex_buffer(0, self.props_bank.mesh.slice(..split));
        p.set_index_buffer(self.props_bank.mesh.slice(split..), wgpu::IndexFormat::Uint32);
        let mut base = self.frame.props.first;
        for (mesh, counts) in MESHES.iter().zip(self.frame.props.counts) {
            for ([start, count], instances) in mesh.ranges.into_iter().zip(counts) {
                if instances == 0 {
                    continue;
                }
                p.draw_indexed(start..start + count, 0, base..base + instances);
                base += instances;
                stats.actor_draws += 1;
                stats.furniture_bin_draws += 1;
                stats.furniture_bin_instances += u64::from(instances);
                stats.triangles += u64::from(count / 3) * u64::from(instances);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_model_is_finite_within_its_bounds_and_names_a_print_or_a_material() {
        let (corners, order) = SOURCE.split_at(VERTICES * 44);
        let order: Vec<usize> = order.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).collect();
        let mut at = 0;
        for mesh in &MESHES {
            assert!(mesh.near <= mesh.reach);
            for [start, count] in mesh.ranges {
                assert_eq!(start, at);
                assert!(count > 0 && count % 3 == 0);
                at += count;
                for &i in &order[start as usize..(start + count) as usize] {
                    let v = &corners[i * 44..(i + 1) * 44];
                    let f: Vec<f32> = v.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
                    assert!(f.iter().all(|v| v.is_finite()));
                    assert!((0..3).all(|k| (mesh.bounds[0][k]..=mesh.bounds[1][k]).contains(&f[k])));
                    assert!((f[3] * f[3] + f[4] * f[4] + f[5] * f[5] - 1.).abs() < 0.01);
                    // Below zero, old paint takes the hirer's colour.
                    let least = if f[9] == -12. { -1.01 } else { 0. };
                    assert!((-13. ..142.).contains(&f[9]) && (least..=1.01).contains(&f[10]));
                }
            }
        }
        assert_eq!(at as usize, order.len());
    }
}
