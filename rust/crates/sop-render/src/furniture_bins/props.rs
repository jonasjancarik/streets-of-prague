//! Street furniture with its own mesh bank and printed sheets (assets/street-props and
//! assets/street-ads): citylights, advertising columns, billboards and shelter posters.
//! It shares the bins' pose buffer, layouts and camera transaction; one draw per model
//! and level of detail.
use super::*;
use sop_world::{
    furniture_placement::Kind,
    native_bins::street_props::{BYTES, MESHES, Model},
};
use wgpu::util::DeviceExt;

/// Vertices, then the indices that the ranges in `MESHES` count.
const SOURCE: &[u8; BYTES] = include_bytes!("../../../../assets/street-props.bin");
pub(super) const STRIDE: u64 = 20;
/// Two sheets of print and two of scanned surfaces, with their mips.
pub(super) const TEXTURES: u64 = sheets::PROPS;
pub(super) const BUFFER: u64 = BYTES as u64;
/// Surveyed kinds that these models replace.
pub(super) fn replaces(kind: Kind) -> bool {
    use Kind::*;
    matches!(kind, WallPostBox | AdvertisingColumn | Billboard | DoubleBillboard | LitBillboard | LitDoubleBillboard | StreetProp | Swing | SpringRider | Slide | Sandpit | BoatRider)
}
pub(super) struct Bank {
    mesh: wgpu::Buffer,
    sheets: [wgpu::Texture; 4],
    pub(super) bind: wgpu::BindGroup,
}
impl Bank {
    pub(super) fn upload(
        renderer: &Renderer,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        street: &street::Bank,
    ) -> Result<Self> {
        let sheets = [sheets::upload(renderer, 0)?, sheets::upload(renderer, 1)?, sheets::upload(renderer, 2)?, sheets::upload(renderer, 3)?];
        let bind = street.bind_sheets(renderer, layout, sampler, [&sheets[0], &sheets[1], &sheets[2], &sheets[3]]);
        let mesh = renderer.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("street props"),
            contents: SOURCE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
        });
        Ok(Self { mesh, sheets, bind })
    }
    pub(super) fn mesh(&self) -> &wgpu::Buffer {
        &self.mesh
    }
    pub(super) fn texture_bytes(&self) -> u64 {
        self.sheets.iter().map(sheets::bytes).sum()
    }
}
/// What this frame draws: a run of poses for every model and level of detail.
pub(super) struct Visible {
    pub(super) first: u32,
    counts: [[u32; 3]; MESHES.len()],
    sorted: Vec<(u16, [f32; 16])>,
    /// What the lit units throw on the pavement, the walls and whoever passes.
    pub(super) lights: Vec<crate::street_lamps::Pool>,
    /// Lit shop windows in reach: how far, which tile and which of its shops.
    shops: Vec<(f32, u16, u16)>,
}
/// At most this many lit units light their surroundings at once.
const LIGHTS: usize = 96;
/// The nearest shop windows that do, and how far off, fading out over the last stretch.
const SHOPS: usize = 160;
const SHOP_REACH: f32 = 150.;
/// Candidates for them; more than the densest tiles around the camera hold in reach.
const SHOP_ROOM: usize = 1024;
/// Half the length across the poster and half the width along it, metres, and the strength.
fn spill(model: usize) -> Option<([f32; 3], [f32; 3])> {
    use Model::*;
    const TUBES: [f32; 3] = [1., 0.97, 0.9];
    let pool = match Model::ALL[model] {
        // The battery lamps on the barriers.
        PavingWorks => return Some(([2.0, 1.7, 0.07], [1., 0.5, 0.1])),
        Citylight | DigitalCitylight | Print | ShelterCase => [3.4, 1.9, 0.34],
        LampPanel => [3.6, 2.2, 0.16],
        // A station is the brightest place on its road.
        FuelIsland => [6.2, 7.2, 0.62],
        FuelIslandShort => [5., 5.6, 0.56],
        FuelTotem => [4.5, 3., 0.20],
        GlazedColumn => [3.6, 3.6, 0.36],
        LitBillboard | LitDoubleBillboard => [6.5, 4.5, 0.22],
        _ => return None,
    };
    Some((pool, TUBES))
}
/// Models of glass alone, which cast no shadow and are drawn last.
fn pane(model: usize) -> bool {
    matches!(Model::ALL[model], Model::ShelterGlass | Model::ShelterGlassTagged | Model::ShelterGlassMarked | Model::ShelterGlassPapered | Model::ShelterRoofGlass | Model::ShelterRoofLeaves | Model::GreenhouseGlass | Model::PoolWater)
}
/// Beyond this (m) the overhead view shows only the villa fences' own walls and posts, which
/// belong to the tile. A villa quarter has thousands of bays and they must leave room.
const FENCES_ABOVE: f32 = 260.;
fn fence(model: usize) -> bool {
    (Model::FenceBrick as usize..=Model::LetterBox as usize).contains(&model)
}
/// Graves are a pixel or two beyond this, and a large cemetery has twenty thousand of them.
const GRAVES_ABOVE: f32 = 600.;
fn grave(model: usize) -> bool {
    (Model::GravesModern as usize..=Model::GraveForgotten as usize).contains(&model)
}
impl Visible {
    pub(super) fn new() -> Self {
        Self {
            first: MAX_INSTANCES as u32,
            counts: [[0; 3]; MESHES.len()],
            sorted: Vec::with_capacity(paving::CAPACITY),
            lights: Vec::with_capacity(LIGHTS + SHOPS),
            shops: Vec::with_capacity(SHOP_ROOM),
        }
    }
    pub(super) fn bytes(&self) -> usize {
        self.sorted.capacity() * size_of::<(u16, [f32; 16])>() + self.lights.capacity() * 48 + self.shops.capacity() * size_of::<(f32, u16, u16)>()
    }
}
impl Frame {
    pub(super) fn prepare_props(&mut self, camera: &CameraUniform, [seconds, dark]: [f64; 2], status: &mut Status) {
        let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection);
        let eye = glam::Vec3::from_slice(&camera.eye);
        self.props.sorted.clear();
        self.props.counts = [[0; 3]; MESHES.len()];
        self.props.lights.clear();
        let before = self.kept() + self.paving.len();
        self.props.first = (MAX_INSTANCES + before) as u32;
        let room = paving::CAPACITY - before;
        for pin in &self.next_pins {
            // At night even a completely hidden page may illuminate the pavement.
            if pin.scenery_hidden && dark <= 0.02 { continue; }
            for (p, ground) in pin.receipt.props().iter().zip(pin.receipt.sunk()) {
                if pin.receipt.shattered(p) {
                    continue;
                }
                let mesh = &MESHES[p.model as usize];
                let away = eye.distance(glam::Vec3::from_slice(&p.matrix[12..15]));
                // Before the view test: a unit behind the camera still lights the ground ahead.
                if dark > 0.02
                    && away < 260.
                    && self.props.lights.len() < LIGHTS
                    && let Some(([across, along, strength], tint)) = spill(p.model as usize)
                {
                    let glow = strength * dark.min(1.) as f32;
                    self.props.lights.push(crate::street_lamps::Pool {
                        at: [p.matrix[12], p.matrix[14], p.matrix[13], 0.],
                        shape: [p.matrix[8], p.matrix[10], across, along],
                        colour: [glow * tint[0], glow * tint[1], glow * tint[2], 0.],
                    });
                }
                if pin.scenery_hidden || (status.street && away > mesh.reach)
                    || (!status.street && away > FENCES_ABOVE && fence(p.model as usize))
                    || (!status.street && away > GRAVES_ABOVE && grave(p.model as usize))
                    || self.props.sorted.len() >= room
                    || !crate::city_cars::visible(mesh.bounds, clip * glam::Mat4::from_cols_array(&p.matrix))
                {
                    continue;
                }
                let level = if !status.street || away > mesh.middle { 2 } else { usize::from(away > mesh.near) };
                let mut m = p.matrix;
                // The unused affine row carries the design and the screens' clock.
                m[3] = f32::from(p.design);
                m[7] = seconds.rem_euclid(9. * 13.) as f32;
                [m[11], m[15]] = *ground;
                self.props.counts[p.model as usize][level] += 1;
                self.props.sorted.push((p.model as u16 * 3 + level as u16, m));
            }
        }
        self.shop_windows(eye, [seconds / 3600., dark]);
        self.props.sorted.sort_unstable_by_key(|p| p.0);
        self.paving.extend(self.props.sorted.iter().map(|p| p.1));
        status.props_visible = self.props.sorted.len() as u32;
    }
}
impl Frame {
    /// The open shops near the camera light the street in front of them.
    fn shop_windows(&mut self, eye: glam::Vec3, [hour, dark]: [f64; 2]) {
        self.props.shops.clear();
        if dark <= 0.02 {
            return;
        }
        let hour = hour.rem_euclid(24.);
        for (tile, pin) in self.next_pins.iter().enumerate() {
            for (i, s) in pin.receipt.shop_lights().iter().enumerate() {
                let away = (eye.x - s.at[0]).hypot(eye.z - s.at[1]);
                if away < SHOP_REACH && self.props.shops.len() < SHOP_ROOM && s.lit(hour) {
                    self.props.shops.push((away, tile as u16, i as u16));
                }
            }
        }
        let shops = &mut self.props.shops;
        if shops.len() > SHOPS {
            shops.select_nth_unstable_by(SHOPS, |a, b| a.0.total_cmp(&b.0));
            shops.truncate(SHOPS);
        }
        // The shadows keep a record for every light, so the order must not follow the distance.
        shops.sort_unstable_by_key(|s| (s.1, s.2));
        // With more shops than places the farthest fade before they would drop out.
        let reach = if shops.len() == SHOPS { shops.iter().fold(0., |m: f32, s| m.max(s.0)) } else { SHOP_REACH };
        for &(away, tile, i) in shops.iter() {
            let s = &self.next_pins[tile as usize].receipt.shop_lights()[i as usize];
            let glow = dark.min(1.) as f32 * ((reach - away) / (0.3 * reach)).clamp(0., 1.);
            let [deep, wide] = sop_world::native_bins::street_props::ShopLight::REACH;
            self.props.lights.push(crate::street_lamps::Pool {
                at: [s.at[0], s.at[1], s.at[2], 0.],
                shape: [s.out[0], s.out[1], deep, wide],
                colour: [s.colour[0] * glow, s.colour[1] * glow, s.colour[2] * glow, 0.],
            });
        }
    }
}
impl ReadyBins {
    pub(crate) fn prop_lights(&self) -> &[crate::street_lamps::Pool] {
        &self.frame.props.lights
    }
    pub(super) fn draw_props<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats, shadow: bool) {
        self.draw_bank(p, stats, shadow, false);
    }
    /// The glass, over the finished solid scene. The caller has set the camera's group.
    pub(crate) fn draw_panes<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        self.draw_bank(p, stats, false, true);
    }
    fn draw_bank<'a>(&'a self, p: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats, shadow: bool, panes: bool) {
        let counts = || MESHES.iter().zip(self.frame.props.counts).enumerate();
        if counts().all(|(i, (_, n))| pane(i) != panes || n == [0; 3]) {
            return;
        }
        self.bind_props(p, shadow, panes);
        let mut base = self.frame.props.first;
        for (i, (mesh, counts)) in counts() {
            for ([start, count], instances) in mesh.ranges.into_iter().zip(counts) {
                if instances == 0 || pane(i) != panes {
                    base += instances;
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
    fn every_piece_of_a_fence_leaves_the_far_overhead_view() {
        for (i, model) in Model::ALL.iter().enumerate() {
            let name = format!("{model:?}");
            let named = ["Fence", "Post", "Gate", "Wicket", "LetterBox"].iter().any(|k| name.starts_with(k)) && *model != Model::PostBox;
            assert_eq!(fence(i), named, "{name}");
        }
    }
    #[test]
    fn every_model_is_finite_within_its_bounds_and_names_a_print_or_a_material() {
        let (corners, order) = SOURCE.split_at(sop_world::native_bins::street_props::VERTICES * STRIDE as usize);
        let order: Vec<usize> = order.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).collect();
        let mut at = 0;
        for mesh in &MESHES {
            assert!(mesh.near <= mesh.middle && mesh.middle <= mesh.reach);
            for (level, [start, count]) in mesh.ranges.into_iter().enumerate() {
                assert_eq!(start, at);
                assert!(count % 3 == 0);
                // Only the middle level may be missing, and then nothing is drawn with it.
                assert!(count > 0 || (level == 1 && mesh.middle == mesh.near));
                at += count;
                for &i in &order[start as usize..(start + count) as usize] {
                    let v = &corners[i * STRIDE as usize..][..STRIDE as usize];
                    let short = |k: usize| f32::from(i16::from_le_bytes([v[k], v[k + 1]])) / 32767.;
                    assert!((0..3).all(|k| (mesh.bounds[0][k]..=mesh.bounds[1][k]).contains(&(short(2 * k) * short(6) * 32.))));
                    let up = |k: usize| f32::from(v[8 + k] as i8) / 127.;
                    assert!((up(0) * up(0) + up(1) * up(1) + up(2) * up(2) - 1.).abs() < 0.03);
                    // A print's slot, or a material. Below zero, old paint takes the hirer's colour,
                    // netting is the round one of a trampoline, a garage door is new, an
                    // inscription is worn, a brand's panel is lit and a figure is liquid crystal.
                    assert!(v[15] <= 127 || (129..=128 + 30).contains(&v[15]));
                    assert!((0. ..=1.).contains(&short(16)) && (short(18) >= 0. || [120, 121, 122, 123, 124, 125, 128 + 9, 128 + 12, 128 + 25, 128 + 28, 128 + 29].contains(&v[15])));
                }
            }
        }
        assert_eq!(at as usize, order.len());
    }
}
