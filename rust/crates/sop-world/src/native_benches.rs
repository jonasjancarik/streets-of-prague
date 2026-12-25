//! Authentic mapped kind-zero benches. CPU receipt, standing raster and typed
//! actor provenance; no renderer or body is installed by producing this data.
/// Upper bound for authenticated rigid exclusions across the native pool.
/// A scene still needs one paid physical slot for every excluded row.
pub const MAX_RIGID_ROWS: usize = 160;
use crate::models::furniture_solids::Family;
use crate::{
    MapIndex,
    bounded::World,
    models::{ModelIdentity, furniture_benches::PreparedBenches},
    native_bins::Catalogue,
    raster::Geo,
    streaming::{Ticket, TileId},
    tile_sources::TileSources,
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub const MAX_INSTANCES: usize = 1024;
pub const MAX_PREP: usize = 64 * 1024 * 1024;
/// Borrowed current-source input shared by the native standing/body transaction.
#[derive(Clone,Copy)]
pub struct LiveSource<'a>{
    pub ticket:Ticket,
    pub receipt:&'a Arc<Receipt>,
    pub world:&'a Arc<World>,
}
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub family: Family,
    pub row: u32,
    pub matrix: [f32; 16],
    pub spot: [f64; 4],
}
impl Instance {
    pub fn centre(&self, model: &PreparedBenches) -> [f64;3] {
        let [lo,hi]=model.rigid_box(self.family);
        let middle=glam::DVec3::from_array(std::array::from_fn(|i|(lo[i]+hi[i])*0.5));
        let [x,y,z,angle]=self.spot;
        (glam::DQuat::from_rotation_y(angle)*middle + glam::dvec3(x,z-0.04,-y)).to_array()
    }
}
pub struct Receipt {
    world: Weak<World>,
    catalogue: Arc<Catalogue>,
    tile: TileId,
    digest: [u8; 32],
    metadata_hash: [u8; 32],
    geo: Geo,
    instances: Vec<Instance>,
    cells: Vec<StandingCell>,
    work: u64,
    staging_bytes: usize,
}
#[derive(Clone, Copy)]
struct StandingCell {
    cell: u32,
    row: u32,
}
impl Receipt {
    pub(crate) fn parking_solid(&self,x:f64,y:f64)->bool {
        let [w,h]=self.geo.dimensions();
        let Some(cell)=self.geo.index(w,h,x,y) else {return false};
        self.cells.binary_search_by_key(&(cell as u32), |v| v.cell).is_ok()
    }
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn metadata_hash(&self) -> [u8; 32] {
        self.metadata_hash
    }
    pub fn poster_edition(&self)->u8 {
        self.instances.iter().find(|p|p.family==Family::PosterCase).map_or(0,|p|{
            let round=|x:f32|((f64::from(x)+0.5).floor() as i32) as u32;
            ((round(p.matrix[12]).wrapping_mul(73856093)^round(-p.matrix[14]).wrapping_mul(19349663))%6) as u8
        })
    }
    pub fn instances(&self) -> &[Instance] {
        &self.instances
    }
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn staging_bytes(&self) -> usize {
        self.staging_bytes
    }
    pub fn owns(&self, world: &Arc<World>, catalogue: &Arc<Catalogue>) -> bool {
        self.world.ptr_eq(&Arc::downgrade(world))
            && self.world.strong_count() > 0
            && Arc::ptr_eq(&self.catalogue, catalogue)
            && catalogue.uses_map(&world.index)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.instances.capacity() * size_of::<Instance>()
            + self.cells.capacity() * size_of::<StandingCell>()
    }
    /// Source tileWorker stamping samples the actual half-metre cell centre,
    /// preserving Geo's north reversal and its0.15m pad. An OR overlay leaves
    /// every unrelated solid/base-cell contributor intact on detachment.
    pub fn standing_cell(
        &self,
        base: u8,
        x: f64,
        y: f64,
        level: i32,
        mut detached: impl FnMut(u32) -> bool,
    ) -> u8 {
        if level != 0 || base == 255 {
            return base;
        }
        let [w, h] = self.geo.dimensions();
        let Some(cell) = self.geo.index(w, h, x, y) else {
            return base;
        };
        let at = self.cells.partition_point(|v| v.cell < (cell as u32));
        if self.cells[at..]
            .iter()
            .take_while(|v| v.cell == cell as u32)
            .any(|v| v.row == u32::MAX || !detached(v.row))
        {
            return 255;
        }
        base
    }
}
/// Exact same raw owner/exclusions/height consumer as mappedSpots, retaining all
/// eligible source rows. An unsupported count refuses the whole family.
pub fn prepare(
    world: Arc<World>,
    json: &[u8],
    sources: Option<&TileSources>,
    catalogue: Arc<Catalogue>,
    digest: [u8; 32],
    cancelled: impl Fn() -> bool,
) -> Result<Receipt> {
    Ok(crate::native_bins::prepare(world,json,sources,catalogue,digest,&[],&[],&[],cancelled)?.1)
}
pub(super) fn standing_extra(kind:crate::furniture_placement::Kind, size:Option<[f64;2]>)->usize {
    if kind.flat(){return 0;}
    let [x,y]=size.unwrap_or_else(||kind.size());
    let r=((x.hypot(y)+0.35)*2.).ceil() as usize;
    ((2*r+1).pow(2)).saturating_sub(49)
}
pub(super) fn extra_bytes(n:usize)->usize{n*size_of::<StandingCell>()}
pub(crate) fn standing_reservation(n:usize)->usize {
    n*49*size_of::<StandingCell>()
}
pub(crate) fn stamp(
    source:&crate::native_bins::Receipt,
    [x0,y0,x1,y1]:[f64;4],
    instances:Vec<Instance>,
    spots:&[crate::furniture_placement::Spot],
)->Result<Receipt>{
    let geo = Geo {
        size: [x1 - x0, y1 - y0],
        origin: [-x0, -y0],
    };
    let [w, h] = geo.dimensions();
    // tileWorker marks cells shared with a permanent item fixed. The
    // sentinel cannot name a source row, even after the bench detaches.
    let fixed = source.mapped().iter().filter(|p| p.fixed_span().is_some());
    let bins = spots.iter().filter(|p| p.kind == crate::furniture_placement::Kind::Bin);
    // The bin array is built in spot order. Share its exact mapped or
    // inferred identity, retaining the original f64 pose for cell coverage.
    ensure!(bins.clone().count()==source.instances().len(),"bin standing identities");
    let count = instances.len() + fixed.clone().count() + bins.clone().count();
    ensure!(count == spots.iter().filter(|p| !p.kind.flat()).count(), "incomplete parking furniture raster");
    let mut cells = Vec::new();
    let capacity=count*49+spots.iter().map(|p|standing_extra(p.kind,p.size)).sum::<usize>();
    cells.try_reserve_exact(capacity)?;
    let benches = instances.iter().map(|p| (p.row, p.spot, p.family.kind().size()));
    for (owner, [px, py, _, a], [hx, hy]) in benches.chain(
        fixed.map(|p| (u32::MAX, p.spot, p.size))
    ).chain(bins.zip(source.instances()).map(|(p,bin)| (bin.row,[p.x,p.y,p.z,p.angle],p.kind.size()))) {
        let radius = ((hx.hypot(hy) + 0.35) * 2.).ceil() as isize;
        ensure!(radius <= 9, "standing cell reservation");
        let (c, s) = (a.cos(), a.sin());
        let [u, v] = geo.px(px, py);
        for j in -radius..=radius {
            for i in -radius..=radius {
                let (col, row) = (u.floor() as isize + i, v.floor() as isize + j);
                if col < 0 || row < 0 || col >= w as isize || row >= h as isize {
                    continue;
                }
                let dx = (col as f64 + 0.5) / 2. - geo.origin[0] - px;
                let dy = geo.size[1] - (row as f64 + 0.5) / 2. - geo.origin[1] - py;
                if (c * dx + s * dy).abs() <= hx + 0.15 && (-s * dx + c * dy).abs() <= hy + 0.15
                {
                    cells.push(StandingCell {
                        cell: row as u32 * w as u32 + col as u32,
                        row: owner,
                    });
                }
            }
        }
    }
    cells.sort_unstable_by_key(|v| (v.cell, v.row));
    ensure!(cells.capacity()<=capacity,"bench standing-cell preparation overlap");
    Ok(Receipt {
        world: Arc::downgrade(source.world()),
        catalogue: source.catalogue().clone(),
        tile:source.tile(),
        digest:source.source_digest(),
        metadata_hash:source.metadata_hash(),
        geo,
        instances,
        cells,
        work: capacity as u64,
        staging_bytes: source.staging_bytes(),
    })
}
/// Immutable actor descriptor, independent of birth-page/render lifetime.
/// Scene admission authenticates it while its actual World/ticket is current.
pub struct Bench {
    pub poster_edition:u8,
    family: Family,
    receipt: Weak<Receipt>,
    world: Weak<World>,
    catalogue: Arc<Catalogue>,
    ticket: Ticket,
    row: u32,
    digest: [u8; 32],
    model: ModelIdentity,
    spot: [f64; 4],
    half: [f64; 3],
    middle: [f64; 3],
}
#[derive(Clone, Copy)]
pub struct RigidPose<'a> {
    source: &'a Bench,
    model: [[f64; 4]; 4],
    detached: bool,
}
impl RigidPose<'_> {
    pub fn source(&self) -> &Bench {
        self.source
    }
    pub fn model(&self) -> [[f64; 4]; 4] {
        self.model
    }
    pub fn detached(&self) -> bool {
        self.detached
    }
}
impl Bench {
    pub fn from_receipt(
        receipt: &Arc<Receipt>,
        world: &Arc<World>,
        ticket: Ticket,
        row: u32,
        model: &PreparedBenches,
    ) -> Result<Arc<Self>> {
        ensure!(
            ticket.generation > 0
                && ticket.tile == receipt.tile
                && receipt.owns(world, &receipt.catalogue),
            "bench descriptor exact Source World/ticket"
        );
        let mut found = receipt.instances.iter().filter(|i| i.row == row);
        let instance = found
            .next()
            .context("bench descriptor actual eligible row absent")?;
        ensure!(found.next().is_none(), "duplicate actual bench row");
        let b = model.rigid_box(instance.family);
        let half = std::array::from_fn(|i| (b[1][i] - b[0][i]) * 0.5);
        let middle = std::array::from_fn(|i| (b[0][i] + b[1][i]) * 0.5);
        ensure!(
            half.into_iter().all(|n| n.is_finite() && n > 0. && n < 2.),
            "actual bench rigid-box bounds"
        );
        Ok(Arc::new(Self {
            receipt: Arc::downgrade(receipt),
            world: Arc::downgrade(world),
            catalogue: receipt.catalogue.clone(),
            ticket,
            row,
            family: instance.family,
            poster_edition:if instance.family==Family::PosterCase{receipt.poster_edition()}else{0},
            digest: receipt.digest,
            model: model.identity(),
            spot: instance.spot,
            half,
            middle,
        }))
    }
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn family(&self) -> Family { self.family }
    pub fn row(&self) -> u32 {
        self.row
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    pub fn half(&self) -> [f64; 3] {
        self.half
    }
    pub fn middle(&self) -> [f64; 3] {
        self.middle
    }
    pub fn spot(&self) -> [f64; 4] {
        self.spot
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        self.catalogue.uses_map(index)
    }
    pub fn owns_model(&self, model: &PreparedBenches) -> bool {
        model.owns(&self.model)
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.catalogue.uses_map(&world.index)
    }
    pub fn owns_receipt(&self, receipt: &Arc<Receipt>) -> bool {
        self.receipt.strong_count() > 0 && self.receipt.ptr_eq(&Arc::downgrade(receipt))
    }
    pub fn model_matrix(&self) -> glam::DMat4 {
        let [x, y, z, angle] = self.spot;
        glam::DMat4::from_rotation_translation(
            glam::DQuat::from_rotation_y(angle),
            glam::dvec3(x, z - 0.04, -y),
        )
    }
    pub fn centre(&self) -> [f64; 3] {
        self.model_matrix()
            .transform_point3(glam::DVec3::from_array(self.middle))
            .to_array()
    }
    pub fn rotation(&self) -> [f64; 4] {
        glam::DQuat::from_rotation_y(self.spot[3]).to_array()
    }
    pub fn pose(&self, model: [[f64; 4]; 4], detached: bool) -> Result<RigidPose<'_>> {
        let m = glam::DMat4::from_cols_array_2d(&model);
        let axes = [
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        ];
        ensure!(
            m.is_finite()
                && m.x_axis.w == 0.
                && m.y_axis.w == 0.
                && m.z_axis.w == 0.
                && m.w_axis.w == 1.
                && axes.iter().all(|v| (v.length_squared() - 1.).abs() < 1e-5)
                && axes[0].dot(axes[1]).abs() < 1e-5
                && axes[0].dot(axes[2]).abs() < 1e-5
                && axes[1].dot(axes[2]).abs() < 1e-5
                && (m.determinant() - 1.).abs() < 1e-5,
            "actual bench rigid proper rotation"
        );
        Ok(RigidPose {
            source: self,
            model,
            detached,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + size_of::<World>()
            + 2 * size_of::<usize>()
            + size_of::<Receipt>()
            + 2 * size_of::<usize>()
    }
}
/// Authenticated immutable Source rigid-box layer. Deliberately uses
/// looseFurniture.boxOf, never the detailed display triangles.
pub struct Collision {
    receipt: Weak<Receipt>,
    world: Weak<World>,
    ticket: Ticket,
    digest: [u8; 32],
    model: ModelIdentity,
    excluded: Vec<u32>,
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    rows: Vec<(u32, std::ops::Range<u32>)>,
}
impl Collision {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
    pub fn excluded(&self) -> &[u32] {
        &self.excluded
    }
    pub fn rows(&self) -> &[(u32, std::ops::Range<u32>)] {
        &self.rows
    }
    pub fn owns(
        &self,
        receipt: &Arc<Receipt>,
        world: &Arc<World>,
        model: &PreparedBenches,
    ) -> bool {
        self.receipt.ptr_eq(&Arc::downgrade(receipt))
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.world.strong_count() > 0
            && receipt.owns(world, receipt.catalogue())
            && self.ticket.tile == receipt.tile()
            && self.digest == receipt.source_digest()
            && model.owns(&self.model)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.positions.capacity() * 24
            + self.triangles.capacity() * 12
            + self.excluded.capacity() * 4
            + self.rows.capacity() * size_of::<(u32, std::ops::Range<u32>)>()
    }
}
impl Receipt {
    pub fn collision(
        self: &Arc<Self>,
        world: &Arc<World>,
        ticket: Ticket,
        model: &PreparedBenches,
        excluded: &[Arc<Bench>],
    ) -> Result<Collision> {
        ensure!(
            ticket.generation > 0
                && ticket.tile == self.tile
                && self.owns(world, &self.catalogue)
                && excluded.len() <= MAX_RIGID_ROWS,
            "bench collision actual Source owner/prop envelope"
        );
        let mut ids = Vec::new();
        ids.try_reserve_exact(excluded.len())?;
        for b in excluded {
            ensure!(
                b.ticket.tile == self.tile
                    && b.digest == self.digest
                    && Arc::ptr_eq(&b.catalogue, &self.catalogue)
                    && b.owns_model(model)
                    && self.instances.iter().any(|i| i.row == b.row),
                "bench collision exclusion requires genuine matching row"
            );
            ids.push(b.row);
        }
        ids.sort_unstable();
        ensure!(
            ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate bench static exclusion"
        );
        let count = self.instances.len() - ids.len();
        let mut positions = Vec::new();
        positions.try_reserve_exact(count * 8)?;
        let mut triangles = Vec::new();
        triangles.try_reserve_exact(count * 12)?;
        let mut rows = Vec::new();
        rows.try_reserve_exact(count)?;
        for i in &self.instances {
            let bounds = model.rigid_box(i.family);
            if ids.binary_search(&i.row).is_ok() {
                continue;
            }
            let base = positions.len() as u32;
            let start = triangles.len() as u32;
            let [x, y, z, a] = i.spot;
            let m = glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(a),
                glam::dvec3(x, z - 0.04, -y),
            );
            for corner in [
                [0, 0, 0],
                [1, 0, 0],
                [1, 1, 0],
                [0, 1, 0],
                [0, 0, 1],
                [1, 0, 1],
                [1, 1, 1],
                [0, 1, 1],
            ] {
                positions.push(
                    m.transform_point3(glam::dvec3(
                        bounds[corner[0]][0],
                        bounds[corner[1]][1],
                        bounds[corner[2]][2],
                    ))
                    .to_array(),
                );
            }
            for face in [
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 7, 3],
                [0, 4, 7],
                [1, 2, 6],
                [1, 6, 5],
                [0, 1, 5],
                [0, 5, 4],
                [3, 7, 6],
                [3, 6, 2],
            ] {
                triangles.push(face.map(|v| base + v));
            }
            rows.push((i.row, start..triangles.len() as u32));
        }
        ensure!(
            positions.len() == count * 8 && triangles.len() == count * 12,
            "complete standing bench collision layer"
        );
        Ok(Collision {
            receipt: Arc::downgrade(self),
            world: Arc::downgrade(world),
            ticket,
            digest: self.digest,
            model: model.identity(),
            excluded: ids,
            positions,
            triangles,
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetSource, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
            match self.read(p).await {
                Ok(v) => Ok(Some(v)),
                Err(e)
                    if e.downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
                {
                    Ok(None)
                }
                Err(e) => Err(e),
            }
        }
    }
    fn ready<T>(f: impl Future<Output = T>) -> T {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("local file future"),
        }
    }
    #[test]
    fn actual_home_starter_and_dense_benches_keep_all_rows_and_source_standing_cells() {
        let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/ujezd_now")));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let catalogue = Arc::new(
            Catalogue::decode(
                index.clone(),
                &ready(files.read("street-furniture.json")).unwrap(),
                &ready(files.read("lamps.bin.gz")).unwrap(),
            )
            .unwrap(),
        );
        assert_eq!(catalogue.mapped_benches(), 327);
        let context = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let model = PreparedBenches::prepare().unwrap();
        for (tile, count) in [(TileId(2, 1), 2), (TileId(1, 2), 42)] {
            let bytes = ready(TileBytes::fetch(&files, &index, tile))
                .unwrap()
                .with_source_ground();
            let p = bytes
                .build_r1(index.clone(), Some(context.clone()), None, || false)
                .unwrap();
            let json = ready(files.read(&format!("tiles/{}_{}.json", tile.0, tile.1))).unwrap();
            let (bins,seats) = crate::native_bins::prepare(
                    p.world.clone(),
                    &json,
                    Some(&context),
                    catalogue.clone(),
                    p.source_digest,
                    &[],
                    &[],
                    &[],
                    || false,
                )
                .unwrap();
            let receipt = Arc::new(seats);
            assert_eq!(receipt.instances().iter().filter(|i|i.family == Family::Bench).count(), count);
            assert!(receipt.owns(&p.world, &catalogue));
            if tile == TileId(2, 1) {
                assert_eq!(
                    receipt
                        .instances()
                        .iter()
                        .map(|i| i.row)
                        .collect::<Vec<_>>(),
                    [690,708,821,822,829,830,833,848,859,898,899,901,902,903,904,907,908]
                );
            }
            let i = *receipt.instances().iter().find(|i|i.family == Family::Bench).unwrap();
            let desc = Bench::from_receipt(
                &receipt,
                &p.world,
                Ticket {
                    tile,
                    generation: 1,
                },
                i.row,
                &model,
            )
            .unwrap();
            assert!(
                desc.owns_model(&model) && desc.owns_world(&p.world) && desc.owns_receipt(&receipt)
            );
            assert_eq!(desc.row(), i.row);
            assert!((desc.model_matrix().w_axis.y - (i.spot[2] - 0.04)).abs() < 1e-10);
            let [w, h] = receipt.geo.dimensions();
            let c = receipt
                .cells
                .iter()
                .find(|c| {
                    c.row == i.row && receipt.cells.iter().filter(|o| o.cell == c.cell).count() == 1
                })
                .unwrap();
            let (x, y) = (
                (c.cell as usize % w) as f64 * 0.5 + 0.25 - receipt.geo.origin[0],
                receipt.geo.size[1]
                    - ((c.cell as usize / w) as f64 * 0.5 + 0.25)
                    - receipt.geo.origin[1],
            );
            assert!(c.cell < (w * h) as u32);
            assert!(receipt.parking_solid(x,y));
            for bin in receipt.cells.iter().filter(|v| bins.instances().iter().any(|b| b.row==v.row)) {
                let bx=(bin.cell as usize % w) as f64 * 0.5 + 0.25 - receipt.geo.origin[0];
                let by=receipt.geo.size[1] - (bin.cell as usize / w) as f64 * 0.5 - 0.25 - receipt.geo.origin[1];
                assert!(receipt.parking_solid(bx,by));
                assert_eq!(receipt.standing_cell(0,bx,by,0,|row| row!=bin.row),255);
                let fixed=receipt.cells.iter().any(|v| v.cell==bin.cell && v.row==u32::MAX);
                assert_eq!(receipt.standing_cell(0,bx,by,0,|_|true)==255,fixed);
            }
            assert_eq!(receipt.standing_cell(17, x, y, 0, |_| false), 255);
            assert_eq!(receipt.standing_cell(17, x, y, 0, |row| row == i.row), 17);
            assert_eq!(receipt.standing_cell(255, x, y, 0, |_| true), 255);
            assert_eq!(receipt.standing_cell(17, x, y, 1, |_| false), 17);
            eprintln!(
                "Actual Source bench tile={tile:?} rows={count} retained={} staging={} work={} cells={} descriptor={} model={} catalogue={}",
                receipt.retained_bytes(),
                receipt.staging_bytes(),
                receipt.work(),
                receipt.cells.len(),
                desc.retained_bytes(),
                model.retained_bytes(),
                catalogue.retained_bytes()
            );
        }
    }
}
