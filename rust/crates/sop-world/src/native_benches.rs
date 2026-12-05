//! Authentic mapped kind-zero benches. CPU receipt, standing raster and typed
//! actor provenance; no renderer or body is installed by producing this data.
use crate::{
    MapIndex,
    asset_hash::sha256,
    bounded::{Polygon, World},
    furniture_placement as furniture,
    models::{ModelIdentity, furniture_benches::PreparedBenches},
    native_bins::Catalogue,
    raster::Geo,
    streaming::{Ticket, TileId},
    tile_sources::TileSources,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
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
    pub row: u32,
    pub matrix: [f32; 16],
    pub spot: [f64; 4],
}
#[derive(Deserialize)]
struct RawTile {
    i: i32,
    j: i32,
    r#box: [f64; 4],
    #[serde(default)]
    buildings: Vec<Building>,
    solid: Option<Vec<Polygon>>,
    roads: Roads,
}
#[derive(Deserialize)]
struct Building {
    rings: Polygon,
    #[serde(default)]
    minh: Option<f64>,
    #[serde(default, rename = "noIpr")]
    no_ipr: Option<bool>,
}
#[derive(Deserialize)]
struct Roads {
    #[serde(default)]
    road: Vec<Polygon>,
    #[serde(default)]
    sett: Vec<Polygon>,
    #[serde(default)]
    dirt: Vec<Polygon>,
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
    pub fn tile(&self) -> TileId {
        self.tile
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    pub fn metadata_hash(&self) -> [u8; 32] {
        self.metadata_hash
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
            .any(|v| !detached(v.row))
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
    ensure!(
        !cancelled() && world.tiles.len() == 1 && catalogue.uses_map(&world.index),
        "bench actual map/World owner"
    );
    ensure!(
        json.len() <= 16 * 1024 * 1024 && json.len().checked_mul(16).is_some_and(|n| n < MAX_PREP),
        "bench metadata preparation bound"
    );
    crate::native_bins::json_preflight(json, 4 * 1024 * 1024)?;
    let raw: RawTile = serde_json::from_slice(json)?;
    let meta = &world.tiles[0].metadata;
    let tile = TileId(raw.i, raw.j);
    ensure!(
        tile == TileId(meta.i, meta.j) && raw.r#box == meta.r#box,
        "bench raw metadata/World identity"
    );
    let context = sources.context("bench actual effective source manifest absent")?;
    let solid_bytes = context.wire_solids(tile)?.try_fold(0usize, |n, p| {
        p.iter().try_fold(
            n + size_of::<Polygon>() + p.len() * size_of::<Vec<[f64; 2]>>(),
            |n, r| {
                n.checked_add(r.len() * 16)
                    .context("bench actual solid reservation overflow")
            },
        )
    })?;
    let solids = context.wire_solids(tile)?;
    let ipr = if meta.ipr.is_some() { raw.solid } else { None };
    let mut buildings: Vec<_> = raw
        .buildings
        .into_iter()
        .filter(|b| b.minh.unwrap_or(0.) < 3. && (ipr.is_none() || b.no_ipr == Some(true)))
        .map(|b| crate::tree_land::Building { rings: b.rings })
        .collect();
    buildings.extend(
        ipr.into_iter()
            .flatten()
            .map(|rings| crate::tree_land::Building { rings }),
    );
    buildings.extend(solids.map(|rings| crate::tree_land::Building {
        rings: rings.clone(),
    }));
    let roads: Vec<_> = raw
        .roads
        .road
        .into_iter()
        .chain(raw.roads.sett)
        .chain(raw.roads.dirt)
        .collect();
    let [x0, y0, x1, y1] = raw.r#box;
    let inside = |r: &(u32, f32, f32, f32)| {
        f64::from(r.1) >= x0 && f64::from(r.1) < x1 && f64::from(r.2) >= y0 && f64::from(r.2) < y1
    };
    let count = catalogue.bench_rows().filter(inside).count();
    ensure!(count <= MAX_INSTANCES, "complete bench tile count bound");
    let selected: Vec<_> = catalogue.bench_rows().filter(inside).collect();
    let rows: Vec<_> = selected.iter().map(|r| [0., r.1, r.2, r.3]).collect();
    let reserve = json.len() * 16
        + solid_bytes
        + MAX_INSTANCES * (16 + 16 + size_of::<Instance>() + 49 * size_of::<StandingCell>());
    ensure!(reserve < MAX_PREP, "bench complete input overlap");
    let mut height = |x, y| {
        if cancelled() {
            return Err(furniture::Error::Unready);
        }
        let z = world.ground(x, y);
        if z.is_finite() {
            Ok(z)
        } else {
            Err(furniture::Error::Unready)
        }
    };
    let out = furniture::prepare_mapped_only(
        &rows,
        &buildings,
        &roads,
        &mut height,
        furniture::Limits {
            bytes: MAX_PREP - reserve,
            spots: MAX_INSTANCES,
            ..Default::default()
        },
    )?;
    out.validate_native_data()?;
    let mut instances = Vec::new();
    instances.try_reserve_exact(out.spots().len())?;
    let mut from = 0;
    for (spot, matrix) in out
        .spots()
        .iter()
        .zip(&out.matrices()[furniture::Kind::Bench as usize])
    {
        let at = selected[from..]
            .iter()
            .position(|r| {
                f64::from(r.1) == spot.x && f64::from(r.2) == spot.y && f64::from(r.3) == spot.angle
            })
            .context("bench accepted original row order")?
            + from;
        instances.push(Instance {
            row: selected[at].0,
            matrix: *matrix,
            spot: [spot.x, spot.y, spot.z, spot.angle],
        });
        from = at + 1;
    }
    let geo = Geo {
        size: [x1 - x0, y1 - y0],
        origin: [-x0, -y0],
    };
    let [w, h] = geo.dimensions();
    let radius = ((0.95_f64.hypot(0.42) + 0.35) * 2.).ceil() as isize;
    let mut cells = Vec::new();
    cells.try_reserve_exact(instances.len() * 49)?;
    for p in &instances {
        let [px, py, _, a] = p.spot;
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
                if (c * dx + s * dy).abs() <= 0.95 + 0.15 && (-s * dx + c * dy).abs() <= 0.42 + 0.15
                {
                    cells.push(StandingCell {
                        cell: row as u32 * w as u32 + col as u32,
                        row: p.row,
                    });
                }
            }
        }
    }
    cells.sort_unstable_by_key(|v| (v.cell, v.row));
    let stamp_bytes = cells.capacity() * size_of::<StandingCell>();
    ensure!(
        reserve + out.preparation_bytes() + stamp_bytes <= MAX_PREP,
        "bench standing-cell preparation overlap"
    );
    ensure!(!cancelled(), "bench Source preparation cancelled");
    Ok(Receipt {
        world: Arc::downgrade(&world),
        catalogue,
        tile,
        digest,
        metadata_hash: sha256(json),
        geo,
        instances,
        cells,
        work: out.work() + count as u64 * 49,
        staging_bytes: reserve + out.preparation_bytes() + stamp_bytes,
    })
}
/// Immutable actor descriptor, independent of birth-page/render lifetime.
/// Scene admission authenticates it while its actual World/ticket is current.
pub struct Bench {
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
        let b = model.physical_box();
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
                && excluded.len() <= 32,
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
        let bounds = model.physical_box();
        for i in &self.instances {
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
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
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
            let receipt = Arc::new(
                prepare(
                    p.world.clone(),
                    &json,
                    Some(&context),
                    catalogue.clone(),
                    p.source_digest,
                    || false,
                )
                .unwrap(),
            );
            assert_eq!(receipt.instances().len(), count);
            assert!(receipt.owns(&p.world, &catalogue));
            if tile == TileId(2, 1) {
                assert_eq!(
                    receipt
                        .instances()
                        .iter()
                        .map(|i| i.row)
                        .collect::<Vec<_>>(),
                    [899, 907]
                );
            }
            let i = receipt.instances()[0];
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
