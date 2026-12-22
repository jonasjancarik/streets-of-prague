//! Source-authored doorway flights in the existing Scene. The admitted visual
//! bank owns descriptors/CPU credit; physics owns only weak proofs and shapes.
use super::*;
use rapier3d_f64::{
    math::Vector,
    prelude::{Collider, ColliderBuilder, ColliderHandle},
};
use sop_world::building_close::Flight;
use std::{mem::size_of, sync::Weak};

pub(super) const CAPACITY: usize = sop_world::building_close::MAX_DOORSTEP_FLIGHTS;
const VERTICES: usize = sop_world::building_close::FLIGHT_VERTICES;
const TRIANGLES: usize = sop_world::building_close::FLIGHT_TRIANGLES;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
struct Identity {
    tile: TileId,
    wall: u32,
    ordinal: u32,
    digest: [u8; 32],
}
impl Identity {
    fn of(f: &Flight) -> Self {
        Self {
            tile: f.key().ticket.tile,
            wall: f.key().wall,
            ordinal: f.ordinal(),
            digest: f.key().digest,
        }
    }
}
struct Installed {
    identity: Identity,
    world_digest: [u8; 32],
    ticket: Ticket,
    source: Weak<Flight>,
    collider: ColliderHandle,
    bounds: [[f64; 3]; 2],
    bytes: usize,
    handed_off: bool,
}
struct Candidate {
    source: Arc<Flight>,
    bounds: [[f64; 3]; 2],
    bytes: usize,
    collider: Collider,
}
pub(super) struct Steps {
    slots: Box<[Option<Installed>]>,
    installed: u64,
    retired: u64,
}
impl Steps {
    // Construct the bank off-stack, before touching the installed colliders.
    fn allocate() -> Result<Box<Self>, Error> {
        let mut slots = Vec::new();
        slots.try_reserve_exact(CAPACITY).map_err(|_| Error::Limit)?;
        if slots.capacity() != CAPACITY {
            return Err(Error::Limit);
        }
        slots.resize_with(CAPACITY, || None);
        Ok(Box::new(Self {
            slots: slots.into_boxed_slice(),
            installed: 0,
            retired: 0,
        }))
    }
    pub(super) const fn records_bytes() -> usize {
        // Full retained bank and all transactional collider records coexist
        // during cold preparation. Shared Flight storage stays cache-charged.
        size_of::<Self>() + CAPACITY * (size_of::<Option<Installed>>() + size_of::<Candidate>()
            + size_of::<Option<ColliderHandle>>()) + 512
    }
    pub(super) fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }
    pub(super) fn bytes(&self) -> usize {
        self.slots.iter().flatten().map(|s| s.bytes).sum()
    }
    pub(super) fn requires(&self, tile: TileId) -> bool {
        self.slots.iter().flatten().any(|s| s.ticket.tile == tile)
    }
    pub(super) fn demands(&self) -> impl Iterator<Item = Demand> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|s| (i, s)))
            .filter(|(i, s)| {
                !self.slots[..*i]
                    .iter()
                    .flatten()
                    .any(|old| old.ticket.tile == s.ticket.tile)
            })
            .map(|(_, s)| Demand { cpu_required: false, gpu_requested: true,
                tile: s.ticket.tile,
                priority: 0,
                required: true,
            })
    }
    pub(super) fn handles(&self) -> [Option<ColliderHandle>; CAPACITY] {
        std::array::from_fn(|i| self.slots[i].as_ref().map(|s| s.collider))
    }
    pub(super) fn replace(&mut self, old: Ticket, new: Ticket) {
        for s in self.slots.iter_mut().flatten().filter(|s| s.ticket == old) {
            s.ticket = new;
            s.handed_off = true;
        }
    }
    pub(super) fn check_replace(
        &self,
        old: Ticket,
        new_world: &Arc<World>,
        digest: [u8; 32],
    ) -> Result<(), Error> {
        for s in self.slots.iter().flatten().filter(|s| s.ticket == old) {
            let f = s.source.upgrade().ok_or(Error::ForeignSource)?;
            if !f.owns_map(&new_world.index)
                || s.world_digest != digest
                || Identity::of(&f) != s.identity
            {
                return Err(Error::ForeignSource);
            }
        }
        Ok(())
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_authored_doorstep_flights","capacity":CAPACITY,"records_bytes":Self::records_bytes(),"shape_bytes":self.bytes(),"installed":self.installed,"retired":self.retired,"active":self.slots.iter().flatten().map(|s|serde_json::json!({"source":s.identity,"ticket":s.ticket,"bounds":s.bounds,"footprint":s.source.upgrade().map(|f| f.authored()),"shape_bytes":s.bytes,"descriptor_alive":s.source.strong_count()>0})).collect::<Vec<_>>()})
    }
}
const _: () = assert!(Steps::records_bytes() <= 192 * 1024);

fn geometry(
    vertices: &[[f64; 3]],
    triangles: &[[u32; 3]],
) -> Result<([[f64; 3]; 2], usize), Error> {
    if vertices.is_empty()
        || vertices.len() > VERTICES
        || triangles.is_empty()
        || triangles.len() > TRIANGLES
        || vertices.iter().flatten().any(|v| !v.is_finite())
        || triangles
            .iter()
            .flatten()
            .any(|&i| i as usize >= vertices.len())
    {
        return Err(Error::Invalid);
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for v in vertices {
        for a in 0..3 {
            lo[a] = lo[a].min(v[a]);
            hi[a] = hi[a].max(v[a]);
        }
    }
    // Same conservative source-trimesh formula as cook.rs/trunks.rs, including
    // conversion storage. The actual builder decides degenerate-shape validity.
    Ok(([lo, hi], vertices.len() * 48 + triangles.len() * 256 + 4096))
}
fn cook(f: &Arc<Flight>) -> Result<Candidate, Error> {
    let (bounds, bytes) = geometry(f.vertices(), f.triangles())?;
    let authored = f.authored();
    if authored.iter().any(|v| !v.is_finite()) {
        return Err(Error::Invalid);
    }
    let pivot = Vector::new(authored[0], authored[6], authored[1]);
    let mut vertices = Vec::new();
    vertices
        .try_reserve_exact(f.vertices().len())
        .map_err(|_| Error::Limit)?;
    vertices.extend(f.vertices().iter().map(|v| Vector::from_array(*v) - pivot));
    let mut triangles = Vec::new();
    triangles
        .try_reserve_exact(f.triangles().len())
        .map_err(|_| Error::Limit)?;
    triangles.extend_from_slice(f.triangles());
    let collider = ColliderBuilder::trimesh(vertices, triangles)
        .map_err(|_| Error::Invalid)?
        .translation(pivot)
        .friction(0.7)
        .restitution(0.25)
        .build();
    Ok(Candidate {
        source: f.clone(),
        bounds,
        bytes,
        collider,
    })
}
fn overlap(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> bool {
    (0..3).all(|i| a[0][i] <= b[1][i] && b[0][i] <= a[1][i])
}
impl Scene {
    pub fn step_record_capacity_bytes() -> usize {
        Steps::records_bytes()
    }
    pub fn step_keys(&self) -> impl Iterator<Item = (Ticket, u32, u32, [u8; 32])> + '_ {
        self.doorsteps
            .iter()
            .flat_map(|b| b.slots.iter().flatten())
            .map(|s| {
                (
                    s.ticket,
                    s.identity.wall,
                    s.identity.ordinal,
                    s.identity.digest,
                )
            })
    }
    pub fn retains_step(&self, flight: &Arc<Flight>) -> bool {
        self.doorsteps.as_ref().is_some_and(|b| {
            b.slots.iter().flatten().any(|s| {
                s.identity == Identity::of(flight) && s.source.ptr_eq(&Arc::downgrade(flight))
            })
        })
    }
    pub(super) fn validate_step_sources(&self) -> Result<(), Error> {
        if let Some(b)=&self.benches{b.validate(&self.map,&self.chunks)?;}
        for p in &self.props{if let PropSource::Bench(w,family)=&p.source{let b=w.upgrade().ok_or(Error::ForeignSource)?;if *family!=b.family()||!b.owns_map(&self.map)||p.row!=Some(b.row())||p.digest!=b.source_digest(){return Err(Error::ForeignSource);}}}
        for p in &self.props {if let PropSource::Board(w)=&p.source {let b=w.upgrade().ok_or(Error::ForeignSource)?;if !b.owns_map(&self.map)||b.key().ticket.tile!=p.home||b.key().digest!=p.digest{return Err(Error::ForeignSource);}}}
        for p in &self.props{if let PropSource::Lamp(w,_)=&p.source{let lamp=w.upgrade().ok_or(Error::ForeignSource)?;if !lamp.owns_map(&self.map)||p.row.is_some()||p.home!=lamp.key().ticket.tile||p.digest!=lamp.world_digest(){return Err(Error::ForeignSource);}}}
        for p in &self.props{if let PropSource::Sign(w,_)=&p.source{let sign=w.upgrade().ok_or(Error::ForeignSource)?;if !sign.owns_map(&self.map)||p.row.is_some()||p.home!=sign.key().ticket.tile||p.digest!=sign.world_digest(){return Err(Error::ForeignSource);}}}
        for p in &self.props{if let PropSource::Pole(w,_)=&p.source{let pole=w.upgrade().ok_or(Error::ForeignSource)?;if !pole.owns_map(&self.map)||p.row.is_some()||p.home!=pole.key().ticket.tile||p.digest!=pole.key().source_digest{return Err(Error::ForeignSource);}}}
        if let Some(bank) = &self.doorsteps {
            for s in bank.slots.iter().flatten() {
                let f = s.source.upgrade().ok_or(Error::ForeignSource)?;
                let chunk = self
                    .chunks
                    .iter()
                    .find(|c| c.ticket == s.ticket)
                    .ok_or(Error::Support(s.ticket.tile))?;
                if !f.owns_map(&self.map)
                    || Identity::of(&f) != s.identity
                    || chunk.digest != s.world_digest
                    || (!s.handed_off && !f.owns_world(&chunk.world))
                {
                    return Err(Error::ForeignSource);
                }
            }
        }
        Ok(())
    }
    fn step_supported(
        &self,
        bounds: [[f64; 3]; 2],
        walker: Option<[f64; 2]>,
    ) -> Result<bool, Error> {
        if let Some(p) = walker {
            if !p.into_iter().all(f64::is_finite) {
                return Err(Error::Invalid);
            }
            // Actual Walker owns its vertical route; its horizontal footprint
            // protects an admitted flight even without a Rapier person proxy.
            if p[0] >= bounds[0][0] - 0.5
                && p[0] <= bounds[1][0] + 0.5
                && -p[1] >= bounds[0][2] - 0.5
                && -p[1] <= bounds[1][2] + 0.5
            {
                return Ok(true);
            }
        }
        let expanded = [
            std::array::from_fn(|i| bounds[0][i] - 1.),
            std::array::from_fn(|i| bounds[1][i] + 1.),
        ];
        self.any_body_sweep(|swept| overlap(expanded, swept))
    }

    fn any_body_sweep(&self, mut hit: impl FnMut([[f64; 3]; 2]) -> bool) -> Result<bool, Error> {
        for (_, body) in self
            .backend
            .world
            .bodies
            .iter()
            .filter(|(_, b)| b.is_enabled())
        {
            // Sleeping/parked actors are intentionally included. Static flight
            // colliders have no parent body, so they cannot pin themselves.
            for h in body.colliders() {
                let collider = &self.backend.world.colliders[*h];
                let local = collider.position_wrt_parent().ok_or(Error::Backend)?;
                let a = collider.shape().compute_aabb(&(*body.position() * *local));
                let velocity = body.linvel().to_array();
                let turn = DVec3::from_array(body.angvel().to_array()).length()
                    * DVec3::from_array((a.maxs - a.mins).to_array()).length()
                    * 0.5
                    * DT;
                if !velocity.into_iter().chain([turn]).all(f64::is_finite) {
                    return Err(Error::Backend);
                }
                let lo = a.mins.to_array();
                let hi = a.maxs.to_array();
                let swept = [
                    std::array::from_fn(|i| lo[i].min(lo[i] + velocity[i] * DT) - turn),
                    std::array::from_fn(|i| hi[i].max(hi[i] + velocity[i] * DT) + turn),
                ];
                if hit(swept) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    pub fn can_retire_step(
        &self,
        epoch: u64,
        flight: &Flight,
        walker: Option<[f64; 2]>,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        if !flight.owns_map(&self.map) {
            return Err(Error::ForeignMap);
        }
        let Some(s) = self.doorsteps.as_ref().and_then(|b| {
            b.slots
                .iter()
                .flatten()
                .find(|s| s.identity == Identity::of(flight))
        }) else {
            return Ok(true);
        };
        self.step_supported(s.bounds, walker).map(|p| !p)
    }
    /// Static authored source ownership follows real bodies, including bodies
    /// asleep beyond the geographical tile holding the whole source mesh.
    pub fn landmark_supported(&self,epoch:u64,map:&Arc<MapIndex>,bounds:[[f64;3];2],walker:Option<[f64;2]>)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        if !Arc::ptr_eq(map,&self.map){return Err(Error::ForeignMap);}
        if !bounds.iter().flatten().all(|v|v.is_finite())||(0..3).any(|i|bounds[0][i]>bounds[1][i]){return Err(Error::Invalid);}
        self.step_supported(bounds,walker)
    }
    /// One immutable Scene query for all the shared homes in a batch.
    /// The caller checks the walker separately. Consume the scratch bounds
    /// in place so the same one-metre expansion is rounded exactly once.
    pub fn mark_landmark_support(
        &self,
        epoch: u64,
        map: &Arc<MapIndex>,
        queries: &mut [([[f64; 3]; 2], bool)],
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if !Arc::ptr_eq(map, &self.map) { return Err(Error::ForeignMap); }
        for (bounds, supported) in queries.iter_mut() {
            if !bounds.iter().flatten().all(|v| v.is_finite())
                || (0..3).any(|i| bounds[0][i] > bounds[1][i])
            {
                return Err(Error::Invalid);
            }
            *supported = false;
            for i in 0..3 {
                bounds[0][i] -= 1.;
                bounds[1][i] += 1.;
            }
        }
        let mut missing = queries.len();
        if missing > 0 {
            self.any_body_sweep(|swept| {
                for (bounds, supported) in queries.iter_mut() {
                    if !*supported && overlap(*bounds, swept) {
                        *supported = true;
                        missing -= 1;
                    }
                }
                missing == 0
            })?;
        }
        Ok(())
    }

    /// Full cluster validates/cooks before any installed shape is removed or
    /// exposed. Visual generation does not replace an unchanged Source flight.
    pub fn prepare_steps(
        &mut self,
        epoch: u64,
        flights: &[Arc<Flight>],
        walker: Option<[f64; 2]>,
    ) -> Result<(), Error> {self.prepare_steps_funded(epoch,flights,walker,None)}
    pub fn prepare_steps_funded(&mut self,epoch:u64,flights:&[Arc<Flight>],walker:Option<[f64;2]>,funding:super::ShapeFunding<'_>)->Result<(),Error>{
        self.check_epoch(epoch)?;
        self.validate_step_sources()?;
        if self.fault || self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        if flights.len() > CAPACITY {
            return Err(Error::Limit);
        }
        let mut new_bytes = 0;
        let mut new_count = 0;
        for (i, f) in flights.iter().enumerate() {
            if !f.owns_map(&self.map) {
                return Err(Error::ForeignMap);
            }
            if f.key().ticket.generation == 0
                || flights[..i]
                    .iter()
                    .any(|o| Identity::of(o) == Identity::of(f))
            {
                return Err(Error::ForeignSource);
            }
            let chunk = self
                .chunks
                .iter()
                .find(|c| c.ticket.tile == f.key().ticket.tile)
                .ok_or(Error::Support(f.key().ticket.tile))?;
            let old = self.doorsteps.as_ref().and_then(|b| {
                b.slots
                    .iter()
                    .flatten()
                    .find(|s| s.identity == Identity::of(f))
            });
            let retained = old.is_some_and(|s| {
                s.ticket == chunk.ticket && s.source.ptr_eq(&Arc::downgrade(f)) && s.handed_off
            });
            if !(f.key().ticket == chunk.ticket && f.owns_world(&chunk.world)) && !retained {
                return Err(Error::StaleTicket);
            }
            let (_, bytes) = geometry(f.vertices(), f.triangles())?;
            if let Some(old) = old {
                let source = old.source.upgrade().ok_or(Error::ForeignSource)?;
                if source.authored() != f.authored()
                    || source.vertices() != f.vertices()
                    || source.triangles() != f.triangles()
                {
                    return Err(Error::ForeignSource);
                }
            } else {
                new_bytes += bytes;
                new_count += 1;
            }
        }
        if let Some(bank) = &self.doorsteps {
            for s in bank
                .slots
                .iter()
                .flatten()
                .filter(|s| !flights.iter().any(|f| Identity::of(f) == s.identity))
            {
                if self.step_supported(s.bounds, walker)? {
                    return Err(Error::Pinned(s.ticket.tile));
                }
            }
        }
        let static_count = self.chunks.iter().map(|c| c.colliders.len()).sum::<usize>()
            + self.trunks.as_ref().map_or(0, |t| t.count())+self.benches.as_ref().map_or(0,|b|b.count())+self.market_count();
        // Both prior and candidate shapes/records coexist through the cold
        // transaction. The existing reservations cover that actual peak.
        let target=self.status().shape_reservation_bytes.checked_add(new_bytes).ok_or(Error::Limit)?;
        let shape_credit=if let Some((cache,scope))=funding{self.pending_shape_credit(cache,scope,target)?}else{None};
        if static_count + flights.len() > self.limits.colliders
            || self
                .status()
                .shape_reservation_bytes
                .checked_add(new_bytes)
                .is_none_or(|b| b > self.limits.shape_bytes+shape_credit.as_ref().map_or(0,|p|p.bytes()))
            || self
                .status()
                .owned_bytes
                .checked_add(if self.doorsteps.is_none() {
                    Steps::records_bytes()
                } else {
                    0
                })
                .is_none_or(|b| b > self.record_limit())
        {
            return Err(Error::Limit);
        }
        let mut cooked = Vec::new();
        cooked
            .try_reserve_exact(new_count)
            .map_err(|_| Error::Limit)?;
        for f in flights {
            if self.doorsteps.as_ref().is_none_or(|b| {
                !b.slots
                    .iter()
                    .flatten()
                    .any(|s| s.identity == Identity::of(f))
            }) {
                cooked.push(cook(f)?);
            }
        }
        let mut bank = match self.doorsteps.take() {
            Some(bank) => bank,
            None => Steps::allocate()?,
        };
        self.retain_shape_credit(shape_credit);
        for s in &mut bank.slots {
            if s.as_ref()
                .is_some_and(|s| !flights.iter().any(|f| Identity::of(f) == s.identity))
            {
                self.backend.remove_static(s.take().unwrap().collider);
                bank.retired += 1;
            }
        }
        for f in flights {
            if let Some(s) = bank
                .slots
                .iter_mut()
                .flatten()
                .find(|s| s.identity == Identity::of(f))
            {
                s.source = Arc::downgrade(f);
                let chunk = self
                    .chunks
                    .iter()
                    .find(|c| c.ticket.tile == s.identity.tile)
                    .unwrap();
                s.ticket = chunk.ticket;
                s.handed_off = f.key().ticket != s.ticket || !f.owns_world(&chunk.world);
            }
        }
        for c in cooked {
            let collider = self.backend.insert_static(c.collider);
            let aabb = self.backend.world.colliders[collider].compute_aabb();
            self.backend.world.broad_phase.set_aabb(
                &self.backend.world.integration_parameters,
                collider,
                aabb,
            );
            let slot = bank
                .slots
                .iter_mut()
                .find(|s| s.is_none())
                .expect("whole Source flight capacity preflight");
            *slot = Some(Installed {
                identity: Identity::of(&c.source),
                world_digest: self
                    .chunks
                    .iter()
                    .find(|c0| c0.ticket == c.source.key().ticket)
                    .unwrap()
                    .digest,
                ticket: c.source.key().ticket,
                source: Arc::downgrade(&c.source),
                collider,
                bounds: c.bounds,
                bytes: c.bytes,
                handed_off: false,
            });
            bank.installed += 1;
        }
        self.doorsteps = Some(bank);
        self.trim_shape_credit();
        Ok(())
    }
    pub fn step_status(&self) -> serde_json::Value {
        self.doorsteps
            .as_deref()
            .map_or(serde_json::Value::Null, Steps::status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::{AssetSource, building_close, building_shell, tile_job::TileBytes};
    struct Files(std::path::PathBuf);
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
    fn ready<F: std::future::Future>(f: F) -> F::Output {
        use std::task::{Context, Poll, Waker};
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(v) => v,
            _ => panic!("local files"),
        }
    }
    #[test]
    fn real_obuv_flight_keeps_one_static_owner_until_parked_sleeping_and_walker_support_leave() {
        let files = Files(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public/data/ujezd_now"),
        );
        let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let ticket = Ticket {
            tile: TileId(1, 1),
            generation: 1,
        };
        let mut bytes = ready(TileBytes::fetch(&files, &map, ticket.tile)).unwrap();
        ready(bytes.fetch_shell(&files, &map, building_shell::Request::Requested));
        let tile = bytes.build_r1(map.clone(), None, None, || false).unwrap();
        let source = tile
            .shell
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .close
            .as_ref()
            .unwrap();
        let wall = source
            .walls
            .iter()
            .find(|w| w.parents.contains(&2188))
            .unwrap();
        let key = building_close::Key {
            ticket,
            wall: wall.id,
            generation: 1,
            digest: source.digest,
        };
        let prepared = building_close::prepare(source.clone(), key.clone()).unwrap();
        let flights = prepared.flights(&tile.world).unwrap();
        assert_eq!(flights.len(), 1);
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(
            1,
            map,
            assets,
            Limits {
                shape_bytes: 94 * 1024 * 1024,
                ..Default::default()
            },
        )
        .unwrap();
        scene.expect(1, ticket).unwrap();
        scene
            .install(
                1,
                ticket,
                Cooked::prepare(
                    tile.physics.as_ref().unwrap().as_ref().unwrap(),
                    CookLimits::default(),
                    || false,
                )
                .unwrap(),
            )
            .unwrap();
        let baseline = scene.backend.world.colliders.len();
        scene.prepare_steps(1, &flights, None).unwrap();
        let handle = scene.doorsteps.as_ref().unwrap().slots[0]
            .as_ref()
            .unwrap()
            .collider;
        assert_eq!(scene.backend.world.colliders.len(), baseline + 1);
        assert_eq!(scene.doorsteps.as_ref().unwrap().bytes(), 26_896);
        assert!(
            scene
                .support_demands()
                .any(|d| d.tile == ticket.tile && d.required)
        );
        assert!(matches!(scene.retire(1, ticket), Err(Error::Pinned(_))));
        let before = scene.step_status();
        assert!(
            scene
                .prepare_steps(1, &[flights[0].clone(), flights[0].clone()], None)
                .is_err()
        );
        assert_eq!(scene.step_status(), before);
        assert_eq!(scene.backend.world.colliders.len(), baseline + 1);
        let p2 = building_close::prepare(
            source.clone(),
            building_close::Key {
                generation: 2,
                ..key
            },
        )
        .unwrap();
        let f2 = p2.flights(&tile.world).unwrap();
        scene.prepare_steps(1, &f2, None).unwrap();
        assert_eq!(
            scene.doorsteps.as_ref().unwrap().slots[0]
                .as_ref()
                .unwrap()
                .collider,
            handle,
            "visual generation recooked actual Source geometry"
        );
        let a = f2[0].authored();
        let point = [a[0] + a[4] * 0.5, -(a[1] + a[5] * 0.5)];
        let car = sop_core::driving::Car::new(point[0], point[1], 0.);
        let mut support = sop_core::support::Support::default();
        support.track(&*tile.world, car.x, car.y);
        let matrix = sop_core::presentation::car_transform(&car, &support, &*tile.world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        scene
            .prepare_r2(1, &car, matrix, &actors::Inputs::default())
            .unwrap();
        let body = scene.r2_body().unwrap().body;
        scene.backend.world.bodies[body].sleep();
        assert!(!scene.can_retire_step(1, &f2[0], None).unwrap());
        // Shared landmark checks include sleeping bodies and must agree
        // with the independent per-flight check even across batch edges.
        let around = |dx: f64| [
            [point[0] + dx, -1000., -point[1] - 1.],
            [point[0] + dx + 1., 1000., -point[1] + 1.],
        ];
        let original = [around(0.), around(400.), around(-1.), around(-400.)];
        let mut rows = original.map(|b| (b, true));
        let map = &tile.world.index;
        scene.mark_landmark_support(1, map, &mut rows).unwrap();
        assert_eq!(rows.map(|(_, hit)| hit), [true, false, true, false]);
        for (bounds, (_, answer)) in original.into_iter().zip(rows) {
            assert_eq!(answer, scene.landmark_supported(1, map, bounds, None).unwrap());
        }
        assert!(scene.mark_landmark_support(2, map, &mut rows).is_err());
        rows[0].0[1][0] = f64::NAN;
        assert!(scene.mark_landmark_support(1, map, &mut rows).is_err());
        assert!(matches!(
            scene.prepare_steps(1, &[], None),
            Err(Error::Pinned(_))
        ));
        assert!(scene.backend.world.colliders.contains(handle));
        scene.retire_r2_car(1, None).unwrap();
        assert!(!scene.can_retire_step(1, &f2[0], Some(point)).unwrap());
        assert!(scene.can_retire_step(1, &f2[0], None).unwrap());
        scene.prepare_steps(1, &[], None).unwrap();
        assert!(!scene.backend.world.colliders.contains(handle));
        scene.prepare_r2_support_original(None, None).unwrap();
        scene.retire(1, ticket).unwrap();
        assert_eq!(
            scene.backend.world.colliders.len(),
            0,
            "retired Source and step static primitives leaked"
        );
        assert!(scene.status().owned_bytes < R2_OWNER_RECORD_BYTES);
        eprintln!(
            "doorstep bank records={} Scene={} actual one-flight shape={}",
            Steps::records_bytes(),
            size_of::<Scene>(),
            26_896
        );
    }
    #[test]
    fn source_mesh_validation_and_shape_budget_refuse_partial_invalid_flights() {
        let v = [[0., 0., 0.], [1., 0., 0.], [0., 0.2, 0.5]];
        let t = [[0, 1, 2]];
        assert_eq!(geometry(&v, &t).unwrap().1, 3 * 48 + 256 + 4096);
        assert!(geometry(&v, &[[0, 1, 3]]).is_err());
        assert!(geometry(&[[f64::NAN, 0., 0.]], &[[0, 0, 0]]).is_err());
        assert!(geometry(&v, &vec![[0, 1, 2]; TRIANGLES + 1]).is_err());
        assert!(overlap([[0.; 3], [1.; 3]], [[0.5; 3], [1.5; 3]]));
        assert!(!overlap([[0.; 3], [1.; 3]], [[2.; 3], [3.; 3]]));
    }
}
