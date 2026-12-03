//! Source glass contribution in the ordinary static Scene. Both immutable
//! shapes are cold-prepared by the SAME R1 worker; no per-step cook/body arena.
use super::*;
use rapier3d_f64::{
    math::Vector,
    prelude::{Collider, ColliderBuilder, ColliderHandle, SharedShape},
};
pub const CAPACITY: usize = 64; // SAME total static collider envelope, not extra slots.
pub(super) struct Cold {
    pub pane: u32,
    pub collider_index: Option<usize>,
    pub keepers: Option<SharedShape>,
    pub whole_bytes: usize,
    pub keeper_bytes: usize,
}
pub(super) struct Record {
    pub pane: u32,
    pub handle: Option<ColliderHandle>,
    pub keepers: Option<SharedShape>,
    pub whole_bytes: usize,
    pub keeper_bytes: usize,
}
#[derive(Default)]
pub(super) struct Invoice {
    pub layers: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub construction: usize,
    pub raw_positions: usize,
    pub metadata: usize,
}
pub(super) fn invoice(world: &World) -> Result<Invoice, CookError> {
    let mut out = Invoice::default();
    let Some(source) = &world.shelters else {
        return Ok(out);
    };
    if !source.owns(world) {
        return Err(CookError::Identity);
    }
    if source.panes().len() > CAPACITY {
        return Err(CookError::Limit);
    }
    out.metadata = source.panes().len()
        * (std::mem::size_of::<Cold>() + std::mem::size_of::<Record>())
        + 2 * std::mem::size_of::<Vec<Record>>();
    for (i, pane) in source.panes().iter().enumerate() {
        let (v, t) = source
            .collision_counts(i, false)
            .ok_or(CookError::Identity)?;
        if t == 0 {
            continue;
        }
        out.layers += 1;
        for keepers in [false, true] {
            if keepers && !pane.breakable() {
                continue;
            }
            let (v, t) = if keepers {
                source
                    .collision_counts(i, true)
                    .ok_or(CookError::Identity)?
            } else {
                (v, t)
            };
            if t == 0 {
                continue;
            }
            out.vertices = out.vertices.checked_add(v).ok_or(CookError::Limit)?;
            out.triangles = out.triangles.checked_add(t).ok_or(CookError::Limit)?;
            out.construction = out
                .construction
                .checked_add(cook::layer_construction_bytes(v, t)?)
                .ok_or(CookError::Limit)?;
            out.raw_positions = out
                .raw_positions
                .checked_add(v.checked_mul(24).ok_or(CookError::Limit)?)
                .ok_or(CookError::Limit)?;
        }
    }
    if out.layers > CAPACITY {
        return Err(CookError::Limit);
    }
    Ok(out)
}
pub(super) fn cook(
    world: &World,
    stats: &mut CookStats,
    colliders: &mut Vec<Collider>,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<Cold>, CookError> {
    let mut rows = Vec::new();
    let Some(source) = &world.shelters else {
        return Ok(rows);
    };
    invoice(world)?;
    let n = source.panes().len();
    rows.try_reserve_exact(n).map_err(|_| CookError::Limit)?;
    for (i, pane) in source.panes().iter().enumerate() {
        if cancelled() {
            return Err(CookError::Cancelled);
        }
        let mut build = |keepers| -> Result<Option<(Collider, usize)>, CookError> {
            let recipe = source.collision(i, keepers).map_err(|_| CookError::Shape)?;
            if recipe.triangles.is_empty() {
                return Ok(None);
            }
            let vertices = recipe
                .positions
                .into_iter()
                .map(Vector::from_array)
                .collect();
            let collider = ColliderBuilder::trimesh(vertices, recipe.triangles)
                .map_err(|_| CookError::Shape)?
                .friction(0.7)
                .restitution(0.25)
                .build();
            let bytes =
                cook::retained_mesh_bytes(collider.shape().as_trimesh().ok_or(CookError::Shape)?)?;
            stats.shape_reservation_bytes = stats
                .shape_reservation_bytes
                .checked_add(bytes)
                .ok_or(CookError::Limit)?;
            if stats.shape_reservation_bytes > stats.construction_reservation_bytes {
                return Err(CookError::Limit);
            }
            Ok(Some((collider, bytes)))
        };
        let whole = build(false)?;
        let kept = if pane.breakable() { build(true)? } else { None };
        let (keepers, keeper_bytes) =
            kept.map_or((None, 0), |(c, b)| (Some(c.shared_shape().clone()), b));
        let (collider_index, whole_bytes) = whole.map_or((None, 0), |(whole, bytes)| {
            let index = colliders.len();
            colliders.push(whole);
            (Some(index), bytes)
        });
        rows.push(Cold {
            pane: i as u32,
            collider_index,
            keepers,
            whole_bytes,
            keeper_bytes,
        });
    }
    Ok(rows)
}
pub struct Shatter {
    world: std::sync::Weak<World>,
    pub ticket: Ticket,
    pub pane: u32,
    pub by: Option<sop_core::city_identity::CityActorId>,
    pub speed: f64,
    pub point: [f64; 3],
    pub velocity: [f64; 2],
    pub crumbs: u16,
}
impl Shatter {
    pub fn world(&self) -> Option<Arc<World>> {
        self.world.upgrade()
    }
}
pub struct Batch {
    sequence: Option<u64>,
    records: [Option<Shatter>; CAPACITY],
}
impl Default for Batch {
    fn default() -> Self {
        Self {
            sequence: None,
            records: std::array::from_fn(|_| None),
        }
    }
}
impl Batch {
    pub fn sequence(&self) -> Option<u64> {
        self.sequence
    }
    pub fn records(&self) -> impl Iterator<Item = &Shatter> {
        self.records.iter().flatten()
    }
}
impl Scene {
    /// Extra typed slots and one escaping event table. The live table and Chunk
    /// Vec headers are already included by existing measured Scene/R2 layouts.
    pub fn shelter_record_capacity_bytes() -> usize {
        CAPACITY * std::mem::size_of::<Record>() + std::mem::size_of::<Batch>()
    }
    pub fn take_shelter_shatters(&mut self, epoch: u64) -> Result<Batch, Error> {
        self.check_epoch(epoch)?;
        Ok(std::mem::take(&mut self.shelter_events))
    }
    pub fn shelter_status(&self) -> serde_json::Value {
        serde_json::json!({"records_bound":Self::shelter_record_capacity_bytes(),"panes":self.chunks.iter().flat_map(|c|c.panes.iter().map(move|p|{let s=c.world.shelters.as_ref().unwrap();let pane=&s.panes()[p.pane as usize];serde_json::json!({"ticket":c.ticket,"digest":c.digest,"row":pane.row,"osm":pane.id,"pane":p.pane,"broken":pane.broken(),"collider":p.handle.map(|h|h.into_raw_parts()),"whole_bytes":p.whole_bytes,"keeper_bytes":p.keeper_bytes})})).collect::<Vec<_>>()})
    }
    /// Source SAT/PAD witness on the ACTUAL admitted body. The .08 momentum
    /// loss is a single Rapier impulse, followed by glass withdrawal BEFORE the
    /// sole solve. Core velocity/movement authority is never written here.
    pub(super) fn shatter_shelters_body(
        &mut self,
        car: &mut sop_core::driving::Car,
        by: Option<sop_core::city_identity::CityActorId>,
        body: Body,
    ) -> Result<(), Error> {
        // Native R2 uses the admitted body's real vertical extent below; a
        // logical car has no independent bridge/overboard movement authority.
        let actual = self
            .backend
            .world
            .bodies
            .get(body.body)
            .ok_or(Error::ForeignSource)?;
        if !actual.is_dynamic() {
            return Err(Error::ForeignSource);
        }
        let position = actual.translation();
        let axis = actual.rotation() * Vector::X;
        let heading = (-axis.z).atan2(axis.x);
        let (x, y) = (position.x, -position.z);
        let d = car.dimensions();
        let aabb = self
            .backend
            .world
            .colliders
            .get(body.collider)
            .ok_or(Error::ForeignSource)?
            .compute_aabb();
        for chunk in &mut self.chunks {
            let Some(source) = &chunk.world.shelters else {
                if !chunk.panes.is_empty() {
                    return Err(Error::ForeignSource);
                }
                continue;
            };
            for record in &mut chunk.panes {
                let pane = source
                    .panes()
                    .get(record.pane as usize)
                    .ok_or(Error::ForeignSource)?;
                if pane.broken()
                    || !pane.breakable()
                    || (pane.shape.x - x).abs() > pane.shape.length + 6.
                    || (pane.shape.y - y).abs() > pane.shape.length + 6.
                    || aabb.maxs.y < pane.base
                    || aabb.mins.y > pane.base + 2.6
                {
                    continue;
                }
                let Some([nx, ny]) = pane
                    .shape
                    .touch([x, y, heading, d.length / 2., d.width / 2.])
                else {
                    continue;
                };
                let normal = Vector::new(nx, 0., -ny);
                let actual = &self.backend.world.bodies[body.body];
                let speed = actual.linvel().dot(normal);
                if speed <= 3. {
                    continue;
                }
                let slot = self
                    .shelter_events
                    .records
                    .iter_mut()
                    .find(|p| p.is_none())
                    .ok_or(Error::Limit)?;
                let old = record.handle;
                if old.is_some_and(|h| !chunk.colliders.contains(&h) || record.whole_bytes == 0)
                    || old.is_none() && (record.whole_bytes != 0 || record.keepers.is_some())
                {
                    return Err(Error::ForeignSource);
                }
                let point = [
                    x + nx * (d.length / 2. + 0.3),
                    pane.base,
                    -(y + ny * (d.length / 2. + 0.3)),
                ];
                car.knock_dent(
                    x + nx * d.length / 2.,
                    y + ny * d.length / 2.,
                    speed * 0.3,
                    None,
                )
                .map_err(|_| Error::Invalid)?;
                let mass = actual.mass();
                self.backend.world.bodies[body.body]
                    .apply_impulse(-normal * (speed * 0.08 * mass), true);
                if let Some(old) = old {
                    self.backend.remove_static(old);
                    chunk.colliders.retain(|h| *h != old);
                }
                record.handle = record.keepers.take().map(|shape| {
                    self.backend.insert_static(
                        ColliderBuilder::new(shape)
                            .friction(0.7)
                            .restitution(0.25)
                            .build(),
                    )
                });
                if let Some(h) = record.handle {
                    chunk.colliders.push(h);
                }
                chunk.bytes = chunk
                    .bytes
                    .checked_sub(record.whole_bytes)
                    .ok_or(Error::Backend)?;
                record.whole_bytes = 0;
                if !source.shatter(record.pane as usize) {
                    return Err(Error::ForeignSource);
                }
                let v = self.backend.world.bodies[body.body].linvel();
                *slot = Some(Shatter {
                    world: Arc::downgrade(&chunk.world),
                    ticket: chunk.ticket,
                    pane: record.pane,
                    by,
                    speed: speed.max(6.),
                    point,
                    velocity: [v.x, -v.z],
                    crumbs: (40. + pane.shape.length * 25.).min(160.).round() as u16,
                });
                self.shelter_events.sequence = Some(self.steps + 1);
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::play::Ground;
    use sop_world::{AssetSource, MapIndex, tile_job::TileBytes, tile_sources::TileSources};
    use std::{
        future::Future,
        path::PathBuf,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
    }
    fn ready<T>(f: impl Future<Output = T>) -> T {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("actual local Source file"),
        }
    }
    #[test]
    fn actual_andel_shelter_glass_single_authority_and_source_replacement() {
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let tile = TileId(51, 57);
        let prepare = || {
            let mut bytes = ready(TileBytes::fetch(&files, &index, tile)).unwrap();
            ready(bytes.fetch_shell(
                &files,
                &index,
                sop_world::building_shell::Request::Requested,
            ));
            bytes
                .build_r1(index.clone(), Some(context.clone()), None, || false)
                .unwrap()
        };
        let prepared = prepare();
        let source = prepared.world.shelters.as_ref().unwrap();
        let pane = source
            .panes()
            .iter()
            .position(|p| p.id.as_ref() == "way/914807287")
            .unwrap();
        assert!(source.panes()[pane].breakable());
        assert!(
            prepared
                .facade_chunks
                .iter()
                .any(|c| matches!(c.family, sop_world::facade_route::FacadeFamily::Shelter)),
            "ordinary Source opaque roof/posts/lightbox published"
        );
        let receipt = prepared.physics.as_ref().unwrap().as_ref().unwrap();
        let cold = invoice(&prepared.world).unwrap();
        let cooked = Cooked::prepare(receipt, CookLimits::default(), || false).unwrap();
        let stats = cooked.stats();
        eprintln!(
            "actual Andel shelter source={} panes={} pane_layers={} full+keeper V={} T={} construction={} conversion={} final_shapes={} records={} live_batch={} gpu_chips={}",
            source.retained_bytes(),
            source.panes().len(),
            cold.layers,
            cold.vertices,
            cold.triangles,
            cold.construction,
            stats.converted_input_bytes,
            stats.shape_reservation_bytes,
            Scene::shelter_record_capacity_bytes(),
            std::mem::size_of::<Batch>(),
            sop_world::stop_shelters::chips::MAX_VERTICES
                * std::mem::size_of::<sop_world::stop_shelters::chips::Vertex>()
        );
        let bins = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(1, index.clone(), bins, Limits::default()).unwrap();
        let ticket = Ticket {
            tile,
            generation: 1,
        };
        scene.expect(1, ticket).unwrap();
        scene.install(1, ticket, cooked).unwrap();
        let p = &source.panes()[pane];
        let shape = p.shape;
        let n = [-shape.s, shape.c];
        let mut car = sop_core::driving::Car::new(
            shape.x - n[0] * 3.1,
            shape.y - n[1] * 3.1,
            n[1].atan2(n[0]),
        );
        let mut support = sop_core::support::Support::default();
        support.track(&*prepared.world, car.x, car.y);
        let matrix = sop_core::presentation::car_transform(&car, &support, &*prepared.world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        let hatch = hatch::Hatch::insert(&mut scene.backend, &car, matrix).unwrap();
        let body = Body {
            body: hatch.body(),
            collider: hatch.collider(),
        };
        let normal = Vector::new(n[0], 0., -n[1]);
        scene.backend.world.bodies[body.body].set_linvel(normal * 3., true);
        scene.shatter_shelters_body(&mut car, None, body).unwrap();
        assert!(!p.broken(), "Source strict >3 threshold");
        let roof = prepared.world.rooftop_at(shape.x, shape.y);
        let old_handle = scene.chunks[0]
            .panes
            .iter()
            .find(|r| r.pane == pane as u32)
            .unwrap()
            .handle
            .unwrap();
        let before = scene.status().shape_reservation_bytes;
        let damage = car.damage;
        let cells = (0..60)
            .flat_map(|i| {
                (0..24).map(move |j| {
                    [
                        shape.x - 6. + i as f64 * 0.2,
                        shape.y - 2.4 + j as f64 * 0.2,
                    ]
                })
            })
            .map(|p| {
                (
                    p,
                    prepared
                        .world
                        .cell_at(p[0], p[1], 0, prepared.world.ground(p[0], p[1])),
                )
            })
            .collect::<Vec<_>>();
        scene.backend.world.bodies[body.body].set_linvel(normal * 8., true);
        scene.shatter_shelters_body(&mut car, None, body).unwrap();
        assert!(p.broken());
        assert!(!scene.backend.world.colliders.contains(old_handle));
        assert!(
            (scene.backend.world.bodies[body.body].linvel().dot(normal) - 7.36).abs() < 1e-10,
            "one Source .08 impulse on actual body"
        );
        assert_eq!(
            car.damage, damage,
            "Source shelter adds dent, not health damage"
        );
        assert_eq!(
            prepared.world.rooftop_at(shape.x, shape.y),
            roof,
            "real roof persists"
        );
        assert!(
            cells.iter().any(|(p, old)| *old == 255
                && prepared
                    .world
                    .cell_at(p[0], p[1], 0, prepared.world.ground(p[0], p[1]))
                    != 255),
            "only glass grid contribution withdrawn"
        );
        assert!(
            source.collision_counts(pane, true).unwrap().1 > 0,
            "post/lightbox/roof keepers remain"
        );
        let v = scene.backend.world.bodies[body.body].linvel().to_array();
        scene.shatter_shelters_body(&mut car, None, body).unwrap();
        assert_eq!(
            scene.backend.world.bodies[body.body].linvel().to_array(),
            v,
            "broken pane cannot apply a second impulse"
        );
        let batch = scene.take_shelter_shatters(1).unwrap();
        let hit = batch.records().next().unwrap();
        assert_eq!(batch.records().count(), 1);
        assert_eq!(hit.crumbs, 160);
        assert_eq!(hit.ticket, ticket);
        assert!(Arc::ptr_eq(&hit.world().unwrap(), &prepared.world));
        let after = scene.status().shape_reservation_bytes;
        assert!(after < before);
        scene.backend.step();
        assert!(scene.backend.velocity(body).into_iter().all(f64::is_finite));
        let replacement = prepare();
        assert!(!replacement.world.shelters.as_ref().unwrap().panes()[pane].broken());
        let cooked = Cooked::prepare(
            replacement.physics.as_ref().unwrap().as_ref().unwrap(),
            Default::default(),
            || false,
        )
        .unwrap();
        let next = Ticket {
            tile,
            generation: 2,
        };
        scene.expect(1, next).unwrap();
        scene.install(1, next, cooked).unwrap();
        assert!(
            replacement.world.shelters.as_ref().unwrap().panes()[pane].broken(),
            "same-source LOD replacement keeps authoritative broken state"
        );
        assert_eq!(
            scene.status().shape_reservation_bytes,
            after,
            "replacement charges the identical keeper-only authority"
        );
        // Genuine glass-only IPR offer: another surviving contributor must
        // not be cooked again as shelter prisms or cleared by this pane.
        let overlap = ready(TileBytes::fetch(&files, &index, TileId(44, 75)))
            .unwrap()
            .with_source_ground()
            .build_with_sources(index.clone(), Some(context))
            .unwrap();
        let overlap_world = overlap.world.clone();
        drop(overlap);
        let mut overlap = Arc::try_unwrap(overlap_world).ok().unwrap();
        let source = overlap.shelters.take().unwrap();
        let status = source.status();
        assert!(
            status["other_cells"].as_u64().unwrap() > 0,
            "actual IPR overlap exists"
        );
        let mut held = Vec::new();
        for p in source.panes() {
            for i in -30..30 {
                for j in -15..15 {
                    let (x, y) = (
                        p.shape.x + f64::from(i) * 0.2,
                        p.shape.y + f64::from(j) * 0.2,
                    );
                    let z = overlap.ground(x, y);
                    let base = overlap.cell_at(x, y, 0, z);
                    if base == 255 {
                        held.push([x, y]);
                    }
                }
            }
        }
        assert!(!held.is_empty());
        for i in 0..source.panes().len() {
            let recipe = source.collision(i, false).unwrap();
            assert_eq!(
                source.collision_counts(i, false).unwrap().1,
                recipe.triangles.len()
            );
            for cube in recipe.positions.as_chunks::<8>().0 {
                let (x, y) = (cube[0][0] + 0.25, -cube[0][2] - 0.25);
                assert_ne!(
                    overlap.cell_at(x, y, 0, overlap.ground(x, y)),
                    255,
                    "no duplicate other-owner grid collider"
                );
            }
            source.shatter(i);
        }
        for [x, y] in held {
            assert_eq!(
                source.overlay_cell(255, x, y, 0),
                255,
                "another actual wall/IPR contribution survives"
            );
        }
        eprintln!("actual44_75 shelter ownership {status}");
        overlap.shelters = Some(source);
        let bill = invoice(&overlap).unwrap();
        let mut stats = CookStats {
            construction_reservation_bytes: bill.construction,
            ..Default::default()
        };
        let mut colliders = Vec::new();
        let rows = cook(&overlap, &mut stats, &mut colliders, &|| false).unwrap();
        assert_eq!(
            rows.len(),
            1,
            "real glass offer retained even without an extra solid"
        );
        assert!(
            rows[0].collider_index.is_none() && colliders.is_empty(),
            "existing IPR keeps its sole authority"
        );
    }
}
