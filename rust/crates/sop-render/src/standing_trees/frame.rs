use super::*;
use sop_world::models::standing_trees::PARTS;
use std::sync::Weak;
// Overhead draws a base and a canopy for each tree. The beta B line
// already has 40,525 trees resident before the next view is published.
// Include both poses in the retained buffer and its upload reservation.
pub const MAX_PACKED: usize = 2 * 65_536;
const MAX_TILES: usize = 128;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Packed {
    pub(super) matrix: [f32; 16],
    pub(super) color_year: [f32; 4],
    pub(super) outline: [[f32; 4]; 2],
    pub(super) kind: [u32; 4],
}
const _: () = assert!(size_of::<Packed>() == 128);
#[derive(Clone, Copy)]
pub struct Input {
    pub outline:Option<CarOutline>,
    pub camera: sop_core::Camera,
    pub aspect: f32,
    pub detail: bool,
    /// Cached Source STREET_QUALITY.treeWood: .5/.75/1.
    pub wood_detail: f32,
    /// Source CANOPY_LEAVES, separate from the street-model view.
    pub canopy: bool,
    pub directional: bool,
    pub photo_focus: Option<[f64;2]>,
    pub season: [f32; 4],
    pub bare: f32,
    pub wet: f32,
    pub snow: f32,
    pub storm: f32,
    pub time: f32,
    /// Actual Source DIG(center.x,floor,center.z,radius), None certifies no active cut.
    pub cut: Option<[f32; 4]>,
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub trees: usize,
    pub packed: usize,
    pub near: usize,
    pub far: usize,
    pub kinds: [usize; 4],
    pub parts: [usize; PARTS],
    pub tiles: usize,
    pub unavailable: usize,
    pub detail: bool,
    /// Cached Source STREET_QUALITY.treeWood: .5/.75/1.
    pub wood_detail: f32,
    pub canopy: bool,
    pub canopy_shown: bool,
    pub rebuilds: u64,
    pub upload_bytes: usize,
}
struct Tile {
    world: Weak<sop_world::bounded::World>,
    mask: Vec<u8>,
    seen: bool,
    revision:u64,
    selected: [f64;2],
}
pub(super) type Chunk = (usize, std::ops::Range<u32>, Option<[[f32; 3]; 2]>);
pub(super) struct Frame {
    tiles: Vec<Tile>,
    pub packed: Vec<Packed>,
    pub ranges: [std::ops::Range<u32>; PARTS],
    /// Each map tile's rows within a part, and the box round them once the model is known.
    pub chunks: Vec<Chunk>,
    pub status: Status,
    last_direction: [f64; 2],
    last_detail: bool,
    last_canopy: bool,
    last_half: f64,
    last_active: bool,
    pub uniform: [f32; 32],
}
impl Frame {
    pub fn new() -> Result<Self> {
        let mut packed = Vec::new();
        packed.try_reserve_exact(MAX_PACKED)?;
        let mut tiles = Vec::new();
        tiles.try_reserve_exact(MAX_TILES)?;
        Ok(Self {
            tiles,
            packed,
            ranges: std::array::from_fn(|_| 0..0),
            chunks: Vec::with_capacity(MAX_TILES * PARTS),
            status: Status::default(),
            last_direction: [0.; 2],
            last_detail: false,
            last_canopy: false,
            last_half: 0.,
            last_active: false,
            uniform: [0.; 32],
        })
    }
    pub fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.tiles.capacity() * size_of::<Tile>()
            + self.tiles.len() * (size_of::<sop_world::bounded::World>() + 2 * size_of::<usize>())
            + self.tiles.iter().map(|t| t.mask.capacity()).sum::<usize>()
            + self.packed.capacity() * size_of::<Packed>()
            + self.chunks.capacity() * size_of::<Chunk>()
    }
    /// A live edit reuses only the exact accepted Source picture. Unknown,
    /// revised or retired contributors refuse before changing retained rows.
    pub fn check_canopy(&self, canopy: bool, detail: bool, visit: &mut impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>))) -> Result<()> {
        ensure!(self.canopy_ready(canopy,detail,visit)?,"standing canopy source picture is preparing");
        Ok(())
    }
    /// Full world/revision membership is readiness, not a capacity failure.
    /// A paused whole transaction can rebuild this picture before checking it;
    /// scalar edits retain the stricter already-current-picture entry point.
    pub fn canopy_ready(&self,canopy:bool,detail:bool,visit:&mut impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>)))->Result<bool>{
        let mut worlds = 0usize;
        let mut failure = false;
        let mut source_failed = false;
        visit(&mut |world| {
            source_failed |= world.standing_request==sop_world::standing_trees::Request::Requested&&world.standing_error.is_some();
            let Some(data) = &world.standing else { failure |= world.standing_request == sop_world::standing_trees::Request::Requested; return; };
            worlds += 1;
            let weak = Arc::downgrade(world);
            failure |= !self.tiles.iter().any(|t| Weak::ptr_eq(&t.world, &weak) && t.revision == data.revision() && t.mask.len() == data.instances.count());
        });
        ensure!(!source_failed,"standing Source preparation failed; current picture kept");
        if failure||worlds!=self.tiles.len()||self.status.tiles!=worlds{return Ok(false);}
        ensure!(self.status.rebuilds < u64::MAX, "standing rebuild counter");
        ensure!(packed_count(self.status.trees, self.status.kinds[3], detail, canopy)? <= MAX_PACKED, "standing complete visible instance capacity");
        Ok(true)
    }
    pub fn prepare(
        &mut self,
        input: Input,
        visit: &mut impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>)),
    ) -> Result<bool> {
        ensure!(
            input.aspect.is_finite()
                && input.aspect > 0.
                && input.camera.fov.is_finite()
                && input.camera.fov > 0.
                && input.camera.fov < 180.
                && input
                    .camera
                    .eye
                    .into_iter()
                    .chain(input.camera.target)
                    .chain(input.photo_focus.into_iter().flatten())
                    .all(f64::is_finite)
                && input
                    .season
                    .into_iter()
                    .chain([input.bare, input.wet, input.snow, input.storm, input.time])
                    .all(f32::is_finite),
            "standing actual frame inputs"
        );
        ensure!([0.5,0.75,1.].contains(&input.wood_detail), "standing Source treeWood value");
        for v in [input.bare, input.wet, input.snow, input.storm] {
            ensure!((0. ..=1.).contains(&v), "standing weather range");
        }
        if let Some(cut) = input.cut {
            ensure!(
                cut.iter().all(|v| v.is_finite()) && cut[3] > 0.,
                "standing actual cut"
            );
        }
        let dx = input.camera.target[0] - input.camera.eye[0];
        let dz = input.camera.target[2] - input.camera.eye[2];
        let dy = input.camera.target[1] - input.camera.eye[1];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        ensure!(len > 0., "standing actual camera direction");
        let direction = [dx / len, dy / len, dz / len];
        let horizontal = (dx * dx + dz * dz).sqrt();
        let active = input.directional && direction[1].abs() < 0.42 && horizontal > 0.;
        let half = (input.camera.fov.to_radians() * 0.5)
            .tan()
            .mul_add(f64::from(input.aspect), 0.)
            .atan()
            + 0.23;
        let half = half.min(std::f64::consts::FRAC_PI_2);
        let [cx,cy] = input.photo_focus.unwrap_or([input.camera.eye[0],-input.camera.eye[2]]);
        let centre = [cx,-cy];
        // Source Trees.aimTrees compares horizontal headings only. Retain
        // the accepted cone until its azimuth or horizontal FOV changes.
        let facing = if active { [dx / horizontal, dz / horizontal] } else { [0.;2] };
        let reaim = active != self.last_active || active && (
            facing[0]*self.last_direction[0]+facing[1]*self.last_direction[1] <= 0.986
            || (half-self.last_half).abs() >= 0.025);
        let [fx,fz] = if reaim { facing } else { self.last_direction };
        let (sin,cos) = if reaim {half} else {self.last_half}.sin_cos();
        let mut changed = input.detail != self.last_detail
            || input.canopy != self.last_canopy
            || self.status.tiles != self.tiles.len();
        let mut count = 0;
        let mut map: Option<std::sync::Weak<sop_world::MapIndex>> = None;
        let mut failure = None;
        for t in &mut self.tiles {
            t.seen = false;
        }
        visit(&mut |world| {
            if failure.is_some() {
                return;
            }
            let brand = Arc::downgrade(&world.index);
            if let Some(current) = &map {
                if !std::sync::Weak::ptr_eq(current, &brand) {
                    failure = Some(anyhow::anyhow!("standing mixed map owners"));
                    return;
                }
            } else {
                map = Some(brand);
            }
            let Some(data) = &world.standing else {
                return;
            };
            count += 1;
            let weak = Arc::downgrade(world);
            let pos = match self
                .tiles
                .iter()
                .position(|t| Weak::ptr_eq(&t.world, &weak))
            {
                Some(i) => i,
                None => {
                    if self.tiles.len() >= MAX_TILES {
                        failure = Some(anyhow::anyhow!("standing tile capacity"));
                        return;
                    }
                    let mut mask = Vec::new();
                    if let Err(e) = mask.try_reserve_exact(data.instances.count()) {
                        failure = Some(e.into());
                        return;
                    }
                    mask.resize(data.instances.count(), 0);
                    self.tiles.push(Tile {
                        world: weak,
                        mask,
                        seen: false,
                        revision:data.revision(),
                        selected: [f64::INFINITY;2],
                    });
                    changed = true;
                    self.tiles.len() - 1
                }
            };
            let tile = &mut self.tiles[pos];
            tile.seen = true;
            let revised=tile.revision!=data.revision();
            tile.revision=data.revision();
            changed |= revised;
            if !input.detail {
                tile.selected = [f64::INFINITY;2];
                return;
            }
            // Each tile owns its own 6 m hysteresis. Loading a neighbour
            // must not change its selection or reset the distance threshold.
            let reuse=tile.selected[0].is_finite();
            if revised || reaim || (centre[0]-tile.selected[0]).powi(2)+(centre[1]-tile.selected[1]).powi(2)>=36. {
                tile.selected=centre;
                for (i, mask) in tile.mask.iter_mut().enumerate() {
                    let m=data.matrix(i).expect("same admitted Source instance");
                    let x = f64::from(m[12]) - centre[0];
                    let z = f64::from(m[14]) - centre[1];
                    let radius = f64::from(
                        (m[0] * m[0] + m[2] * m[2])
                            .max(m[8] * m[8] + m[10] * m[10])
                            .sqrt(),
                    );
                    let d2 = x * x + z * z;
                    let keep = if reuse && *mask > 0 { 6. } else { 0. };
                    let limit = 150. + radius + keep;
                    let detailed = !active
                        || d2 <= (58. + radius).powi(2)
                        || in_street_cone([x,z],[fx,fz],sin,cos,22. + radius + keep);
                    let next=u8::from(d2 <= limit*limit && detailed);
                    changed |= next != *mask;
                    *mask=next;
                }
            }
        });
        if let Some(e) = failure {
            self.status = Status::default();
            return Err(e);
        }
        if self.tiles.iter().any(|t| !t.seen) {
            changed = true;
            self.tiles.retain(|t| t.seen);
        }
        let wind = [1.5 + 5. * input.storm, 0.6 + 2. * input.storm];
        let blow = (wind[0] * wind[0] + wind[1] * wind[1]).sqrt();
        self.uniform[..16].copy_from_slice(&[
            input.season[0],
            input.season[1],
            input.season[2],
            input.season[3],
            input.bare,
            input.wet,
            input.snow,
            f32::from(input.canopy && !input.detail),
            input.time,
            0.3 + 0.7 * input.storm,
            wind[0] / blow,
            wind[1] / blow,
            0.,
            0.,
            0.,
            0.,
        ]);
        CarOutline::write(input.outline,&mut self.uniform[16..]);
        if let Some(cut) = input.cut {
            self.uniform[12..16].copy_from_slice(&cut);
        }
        self.status.wood_detail=input.wood_detail;
        if reaim {
            self.last_direction = facing;
            self.last_half = half;
            self.last_active = active;
        }
        // A camera move can require new comparisons but select the same
        // crowns. Keep packed poses and upload only weather and lighting.
        if !changed {
            self.status.upload_bytes = FRAME_BYTES;
            return Ok(false);
        }
        let mut status = Status {
            detail: input.detail,
            wood_detail: input.wood_detail,
            canopy: input.canopy,
            canopy_shown: input.canopy && !input.detail,
            tiles: count,
            rebuilds: self
                .status
                .rebuilds
                .checked_add(1)
                .context("standing rebuild counter")?,
            ..Default::default()
        };
        visit(&mut |world| {
            if let Some(s) = &world.standing {
                status.trees += s.instances.count();
                status.kinds[0] += s.stats.broadleaf;
                status.kinds[1] += s.stats.big;
                status.kinds[2] += s.stats.shrubs;
                status.kinds[3] += s.stats.conifers;
            } else {
                status.unavailable += 1;
            }
        });
        // Count the complete Source family before replacing the accepted rows.
        // From above broadleaf crowns and shrubs have a second row; conifers never do.
        let complete = packed_count(status.trees, status.kinds[3], input.detail, input.canopy)?;
        ensure!(complete <= MAX_PACKED, "standing complete visible instance capacity");
        self.packed.clear();
        self.chunks.clear();
        for part in 0..PARTS {
            let start = self.packed.len();
            visit(&mut |world| {
                if failure.is_some() {
                    return;
                }
                let Some(data) = &world.standing else {
                    return;
                };
                let weak = Arc::downgrade(world);
                let tile = self
                    .tiles
                    .iter()
                    .find(|t| Weak::ptr_eq(&t.world, &weak))
                    .unwrap();
                let s = &data.instances;
                let broad = s.count() - s.big - s.shrubs - s.conifers;
                let before = self.packed.len() as u32;
                for (i, m) in s.matrices.iter().enumerate() {
                    let group = if i < broad {
                        0
                    } else if i < broad + s.big {
                        1
                    } else if i < s.count() - s.conifers {
                        2
                    } else {
                        3
                    };
                    let near = input.detail && tile.mask[i] > 0;
                    let selected = match part {
                        0 | 1 => group == part && !near,
                        2 => group == 2 && !input.detail,
                        3 | 11 => group == 3 && !near,
                        4 | 5 => group == part - 4 && near,
                        6 | 7 => group == part - 6 && !input.detail && input.canopy,
                        8 => group == 2 && !near && (input.canopy || input.detail),
                        9 | 10 => group == 3 && near,
                        _ => group == 2 && near,
                    };
                    if !selected {
                        continue;
                    }
                    let mut year = s.yearly[i];
                    let species = if group < 2 {
                        species::at([m[12], m[14]], year, group == 1)
                    } else {
                        let radius = m[0].hypot(m[2]).max(m[8].hypot(m[10]));
                        if group == 3 {
                            species::conifer([m[12], m[14]], radius)
                        } else {
                            species::bush([m[12], m[14]], year, radius, 1.12 * m[5])
                        }
                    };
                    let shown = match part {
                        3 | 9 => species == species::SPRUCE,
                        10 | 11 => species == species::PINE,
                        12..=14 => species == species::ARCHING + part as u32 - 12,
                        _ => true,
                    };
                    if !shown {
                        continue;
                    }
                    if group == 3 {
                        // How far its foot is below its middle: the model reaches the ground.
                        let rest = data.rest_matrix(i).expect("same admitted Source instance");
                        let ground = data.ground(i).unwrap_or(f64::from(rest[13]));
                        let stem = (f64::from(rest[13]) - ground) / f64::from(rest[5]).max(0.01);
                        year += 4. * (stem * 128.).round().clamp(0., 4095.) as f32;
                    }
                    if self.packed.len() >= MAX_PACKED {
                        failure = Some(anyhow::anyhow!(
                            "standing complete visible instance capacity"
                        ));
                        return;
                    }
                    let matrix = data.matrix(i).expect("same admitted Source instance");
                    self.packed.push(Packed {
                        matrix,
                        color_year: [
                            s.colours[i][0],
                            s.colours[i][1],
                            s.colours[i][2],
                            year,
                        ],
                        outline: [
                            s.outlines[i][..4].try_into().unwrap(),
                            s.outlines[i][4..].try_into().unwrap(),
                        ],
                        kind: [part as u32, species, data.slope(i), 0],
                    });
                    if matches!(part, 0..=3 | 8 | 11) {
                        status.far += 1;
                    } else {
                        status.near += 1;
                    }
                }
                let after = self.packed.len() as u32;
                if after > before {
                    self.chunks.push((part, before..after, None));
                }
            });
            self.ranges[part] = start as u32..self.packed.len() as u32;
            status.parts[part] = self.packed.len() - start;
        }
        if let Some(e) = failure {
            self.status = Status::default();
            return Err(e);
        }
        status.packed = self.packed.len();
        status.upload_bytes = FRAME_BYTES + self.packed.len() * size_of::<Packed>();
        self.status = status;
        self.last_detail = input.detail;
        self.last_canopy = input.canopy;
        Ok(true)
    }
}

// streetView.ts inStreetCone measures the margin normal to the side
// planes, including the region just behind the eye.
fn in_street_cone([x,z]:[f64;2],[fx,fz]:[f64;2],sin:f64,cos:f64,margin:f64)->bool {
    let ahead=x*fx+z*fz;
    let side=(z*fx-x*fz).abs();
    ahead>=-margin && side*cos-ahead*sin<=margin
}

fn packed_count(trees: usize, conifers: usize, detail: bool, canopy: bool) -> Result<usize> {
    let dressed = if canopy && !detail { trees.saturating_sub(conifers) } else { 0 };
    trees.checked_add(dressed).context("standing complete visible instance count")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
    struct Files(std::path::PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        {
            std::task::Poll::Ready(v) => v,
            _ => panic!("local file unexpectedly pending"),
        }
    }
    #[test]
    fn cone_uses_normal_distance_on_both_sides_and_at_the_rear_plane(){
        let (sin,cos)=std::f64::consts::FRAC_PI_4.sin_cos();
        for sign in [-1.,1.] {
            assert!(in_street_cone([80.,sign*110.],[1.,0.],sin,cos,22.));
            assert!(!in_street_cone([80.,sign*112.],[1.,0.],sin,cos,22.));
            assert!(!in_street_cone([-20.,sign*18.],[1.,0.],sin,cos,22.));
        }
        assert!(in_street_cone([-22.,0.],[1.,0.],sin,cos,22.));
        assert!(!in_street_cone([-22.01,0.],[1.,0.],sin,cos,22.));
    }
    #[test]
    #[ignore = "requires full Praha data via SOP_NATIVE_DATA"]
    fn lidicka_street_tree_submission_with_real_crowns() -> Result<()> {
        let files = Files(std::env::var_os("SOP_NATIVE_DATA").context("SOP_NATIVE_DATA")?.into());
        let index = Arc::new(MapIndex::decode(&std::fs::read(files.0.join("index.json"))?)?);
        let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
        let mut pages = Vec::new();
        for x in 51..=55 {
            for y in 56..=60 {
                let bytes = ready(TileBytes::fetch(&files, &index, TileId(x,y)))?
                    .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                    .with_source_ground()
                    .with_standing_request(sop_world::standing_trees::Request::Requested);
                pages.push(bytes.build_with_sources(index.clone(), Some(sources.clone()))?.world.clone());
            }
        }
        let source = PreparedTrees::prepare()?;
        let mut frame = Frame::new()?;
        let mut blocks = visibility::Blocks::new()?;
        let eye = [-4062.713431542033,17.839548645717247,-1436.0128720002058];
        let mut dir = [-7.516064048295, -1.375, 1.126401891834];
        for turn in 0..4 {
            let camera = sop_core::Camera {
                eye, target: std::array::from_fn(|i| eye[i]+dir[i]),
                up:[0.,1.,0.], fov:55., near:0.2,
            };
            let input = Input {
                camera, aspect:1.5, outline:None, detail:true, wood_detail:1.,
                canopy:true, directional:true, photo_focus:None, season:[0.;4],
                bare:0., wet:1., snow:0., storm:0., time:0., cut:None,
            };
            frame.prepare(input, &mut |v| pages.iter().for_each(v))?;
            blocks.rebuild(&frame.packed, &source);
            assert_eq!(frame.status.trees, 2001);
            let matrix = input.camera.matrix(input.aspect);
            let mut submitted = 0;
            let mut draws = 0;
            let mut total = 0;
            for (p,range) in source.parts().iter().zip(&frame.ranges) {
                if range.is_empty() { continue; }
                let triangles = if p.kind<2 {p.simple.map_or(p.count, |x|x[1])} else {p.count} / 3;
                total += triangles*range.len() as u32;
                let mut draw = |r: std::ops::Range<u32>| {
                    assert!(r.start>=range.start && r.end<=range.end);
                    draws+=1;
                    submitted+=triangles*r.len() as u32;
                };
                if !matches!(p.kind, 4 | 5) {
                    visibility::draw_ranges(&blocks, &frame.packed, range.clone(), p.bounds, &matrix, |_|false, draw);
                } else { draw(range.clone()); }
            }
            eprintln!("Lidicka turn {turn} trees={} parts={:?} triangles={total}->{submitted} draws={draws}",frame.status.trees,frame.status.parts);
            assert!(submitted > 0 && submitted < total);
            dir=[-dir[2],dir[1],dir[0]];
        }
        Ok(())
    }

    #[test]
    fn actual_standing_lod_reuse_and_weak_retirement() -> Result<()> {
        let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(std::path::PathBuf::from).unwrap_or_else(||
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
        let index = Arc::new(MapIndex::decode(&std::fs::read(
            files.0.join("index.json"),
        )?)?);
        let bytes = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))?
            .with_standing_request(sop_world::standing_trees::Request::Requested);
        let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
            index,
            None,
            &[],
            None,
            false,
            || false,
        )?;
        let world = p.world.clone();
        drop(p);
        let weak = Arc::downgrade(&world);
        let owners = Arc::strong_count(&world);
        let h = world.ground(2.7, -184.);
        let mut input = Input {
            outline:None,
            camera: sop_core::Camera {
                eye: [2.7, h + 1.75, 184.],
                target: [2.7, h + 1.75, 174.],
                up: [0., 1., 0.],
                fov: 55.,
                near: 0.1,
            },
            aspect: 1.5,
            detail: true,
            wood_detail: 1.,
            canopy: true,
            directional: true,
            photo_focus: None,
            season: [0., 0., 0., 0.],
            bare: 0.,
            wet: 0.,
            snow: 0.,
            storm: 0.,
            time: 0.,
            cut: None,
        };
        let mut frame = Frame::new()?;
        assert!(frame.prepare(input, &mut |v| v(&world))?);
        assert_eq!(frame.status.trees, 168);
        assert!(frame.status.near > 0);
        let rebuilds = frame.status.rebuilds;
        assert!(!frame.prepare(input, &mut |v| v(&world))?);
        assert_eq!(frame.status.rebuilds, rebuilds);
        assert_eq!(frame.status.upload_bytes, FRAME_BYTES);
        let original=bytemuck::cast_slice::<Packed,u8>(&frame.packed).to_vec();
        let ranges=frame.ranges.clone();
        for wood in [0.5,0.75,1.] {input.wood_detail=wood;assert!(!frame.prepare(input,&mut |v|v(&world))?);assert_eq!(frame.status.wood_detail,wood);assert_eq!(frame.ranges,ranges);assert_eq!(bytemuck::cast_slice::<Packed,u8>(&frame.packed),original);assert_eq!(frame.status.rebuilds,rebuilds);}
        assert_eq!(
            Arc::strong_count(&world),
            owners,
            "selection is not a World pin"
        );
        input.directional=false;
        input.photo_focus=Some([4000.,4000.]);
        assert!(frame.prepare(input,&mut |v|v(&world))?);
        // Nothing is near: only the far models remain.
        assert_eq!(frame.status.parts[4..6],[0,0]);
        assert_eq!(frame.status.near,0);assert_eq!(frame.status.far,frame.status.trees);
        let remote=frame.status.rebuilds;
        input.photo_focus=Some([4010.,4000.]);
        assert!(!frame.prepare(input,&mut |v|v(&world))?);
        assert_eq!(frame.status.rebuilds,remote);
        assert_eq!(frame.status.upload_bytes,FRAME_BYTES);
        input.photo_focus=Some([2.7,-184.]);
        input.camera.eye[0]+=500.;
        assert!(frame.prepare(input,&mut |v|v(&world))?);
        assert!(frame.status.parts[4]+frame.status.parts[5]>0);
        input.camera.eye[0]-=1000.;
        assert!(!frame.prepare(input,&mut |v|v(&world))?);
        input.camera.eye[0]+=500.;
        input.photo_focus=None;
        input.detail = false;
        input.directional = false;
        assert!(frame.prepare(input, &mut |v| v(&world))?);
        assert!(
            frame.status.parts[0] > 0
                && frame.status.parts[1] > 0
                && frame.status.parts[6] > 0
                && frame.status.parts[7] > 0
        );
        let count = frame.status.trees;
        let kinds = frame.status.kinds;
        let base = bytemuck::cast_slice::<Packed,u8>(&frame.packed[..frame.ranges[3].end as usize]).to_vec();
        frame.check_canopy(false,input.detail,&mut |v|v(&world))?;
        input.canopy=false;assert!(frame.prepare(input,&mut |v|v(&world))?);
        assert_eq!(frame.status.trees,count);assert_eq!(frame.status.kinds,kinds);
        assert_eq!(frame.status.packed,count);assert_eq!(frame.status.parts[6..11],[0;5]);assert_eq!(frame.status.parts[12..],[0;3]);assert_eq!(frame.status.parts[3]+frame.status.parts[11],kinds[3]);
        assert!(!frame.status.canopy_shown);assert_eq!(frame.uniform[7],0.);
        assert_eq!(bytemuck::cast_slice::<Packed,u8>(&frame.packed[..frame.ranges[3].end as usize]),base);
        let accepted=frame.status.packed;assert!(frame.check_canopy(true,input.detail,&mut |_|{}).is_err());assert_eq!(frame.status.packed,accepted);
        input.canopy=true;frame.check_canopy(true,input.detail,&mut |v|v(&world))?;
        assert!(frame.prepare(input,&mut |v|v(&world))?);assert_eq!(frame.status.packed,count*2-kinds[3]);assert!(frame.status.canopy_shown);assert_eq!(frame.uniform[7],1.);
        input.detail=true;input.canopy=false;assert!(frame.prepare(input,&mut |v|v(&world))?);
        let street=frame.status.parts;assert_eq!(street[8]+street[12..].iter().sum::<usize>(),kinds[2]);assert_eq!(street[3]+street[9..12].iter().sum::<usize>(),kinds[3]);
        input.canopy=true;assert!(frame.prepare(input,&mut |v|v(&world))?);assert_eq!(frame.status.parts,street);assert!(!frame.status.canopy_shown);
        assert!(packed_count(40_525, 0, false, true)? <= MAX_PACKED);
        assert!(packed_count(MAX_PACKED/2+1,0,false,true)?>MAX_PACKED);
        for kind in 0..PARTS{assert_eq!(super::super::casts_shadow(kind,false),kind<6||kind>8);assert_eq!(super::super::casts_shadow(kind,true),kind<6||kind>7);}
        assert_eq!(Arc::strong_count(&world),owners,"quality keeps no World pins");
        // A whole-preset roof/ground replacement has a new authentic World Arc
        // even with the same Source trees. The scalar guard correctly waits;
        // the transaction must run this same producer before publishing rows.
        let replacement=ready(TileBytes::fetch(&files,&world.index,TileId(2,1)))?
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .build_with_sources_and_coverage_and_bins_and_physics(world.index.clone(),None,&[],None,false,||false)?.world;
        assert!(!Arc::ptr_eq(&world,&replacement));
        let replacement_weak=Arc::downgrade(&replacement);
        let accepted=frame.status.packed;
        assert!(!frame.canopy_ready(false,input.detail,&mut |v|v(&replacement))?);
        assert!(frame.check_canopy(false,input.detail,&mut |v|v(&replacement)).is_err());
        assert_eq!(frame.status.packed,accepted,"pending never publishes phantom rows");
        input.canopy=false;input.wood_detail=0.75;
        assert!(frame.prepare(input,&mut |v|v(&replacement))?);
        assert!(frame.canopy_ready(input.canopy,input.detail,&mut |v|v(&replacement))?);
        assert_eq!(frame.status.trees,count);assert_eq!(frame.status.kinds,kinds);
        assert_eq!(frame.status.wood_detail,0.75);
        // Cancellation/rollback restores the accepted recipe BEFORE unfreezing.
        input.canopy=true;input.wood_detail=1.;
        assert!(!frame.canopy_ready(input.canopy,input.detail,&mut |v|v(&world))?);
        assert!(frame.prepare(input,&mut |v|v(&world))?);
        assert!(frame.canopy_ready(input.canopy,input.detail,&mut |v|v(&world))?);
        assert_eq!(frame.status.trees,count);assert_eq!(frame.status.kinds,kinds);
        drop(replacement);assert!(replacement_weak.upgrade().is_none());
        assert_eq!(Arc::strong_count(&world),owners,"replacement/rollback retain only weak picture identity");
        drop(world);
        assert!(weak.upgrade().is_none());
        assert!(frame.prepare(input, &mut |_| {})?);
        assert_eq!(frame.status.packed, 0);
        assert!(frame.tiles.is_empty());
        Ok(())
    }
}
