//! Typed authored pavement boards in the shared Rapier prop arena.
use super::*;
use sop_world::building_close::Board;
use std::sync::Weak;
pub const CAPACITY: usize = sop_world::building_close::MAX_FRONTAGE_BOARDS;
pub const MASS: f64 = 8.;
pub const TOUGH: f64 = 1.2;
pub const GIVE: f64 = 0.02;

// posts.near visits 8 m cells in x/y order, then each cell in insertion
// order. Rapier prop rows retain that order within the board family.
type KickOrder = [(i32, i32, usize); CAPACITY];
fn kick_cell([x, _, z]: [f64; 3], walker: &sop_core::player::Walker) -> Option<(i32, i32)> {
    let dx = x - walker.x;
    let dy = -z - walker.y;
    (dx.hypot(dy) < 0.35 + Board::POST_RADIUS && dx * walker.vx + dy * walker.vy > 0.)
        .then(|| ((x / 8.).floor() as i32, (-z / 8.).floor() as i32))
}
pub struct Knock {
    source: Weak<Board>,
    pub(super) landing: bool,
    pub speed: f64,
    pub mass: f64,
    pub point: [f64; 3],
    pub by: Option<sop_core::city_identity::CityActorId>,
}
impl Knock {
    pub fn source(&self) -> Option<Arc<Board>> {
        self.source.upgrade()
    }
}
pub struct Batch {
    sequence: Option<u64>,
    records: [Option<Knock>; CAPACITY],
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
    pub(super) fn take_landing(&mut self, prop: &Prop) -> Option<Knock> {
        let PropSource::Board(source) = &prop.source else { return None };
        self.records.iter_mut().find(|r| r.as_ref().is_some_and(|k|
            k.landing && k.source.ptr_eq(source)
        ))?.take()
    }
    pub fn sequence(&self) -> Option<u64> {
        self.sequence
    }
    pub fn records(&self) -> impl Iterator<Item = &Knock> {
        self.records.iter().flatten()
    }
}
pub(super) fn landing(b:&Backend,batch:&mut Batch,p:&mut Prop,motion:prop_impacts::Motion,step:u64)->Result<(),Error>{
    if !matches!(p.source,PropSource::Board(_)) || !p.detached ||
        p.heard_step.is_some_and(|s|(step-s) as f64*DT<=0.25){return Ok(());}
    if let Some(hit)=benches::prop_landing(b,p,motion)? && hit.closing>2.5 {
        p.heard_step=Some(step);
        let point=b.world.bodies[p.body.body].translation().to_array();
        emit(batch,p,super::loose_effects::heard(hit.closing,MASS),MASS,point,None)?;
        let PropSource::Board(source)=&p.source else {return Err(Error::ForeignSource)};
        let record=batch.records.iter_mut().flatten().find(|k|k.source.ptr_eq(source)).ok_or(Error::ForeignSource)?;
        record.landing=true;
    }
    Ok(())
}
pub(super) fn emit(
    batch: &mut Batch,
    prop: &Prop,
    speed: f64,
    mass: f64,
    point: [f64; 3],
    by: Option<sop_core::city_identity::CityActorId>,
) -> Result<(), Error> {
    let PropSource::Board(source) = &prop.source else {
        return Err(Error::ForeignSource);
    };
    if source.strong_count() == 0
        || !speed.is_finite()
        || speed < 0.
        || !mass.is_finite()
        || mass <= 0.
        || !point.into_iter().all(f64::is_finite)
    {
        return Err(Error::ForeignSource);
    }
    if let Some(old) = batch
        .records
        .iter_mut()
        .flatten()
        .find(|r| r.source.ptr_eq(source))
    {
        if speed > old.speed {
            old.speed = speed;
            old.mass = mass;
            old.point = point;
            old.by = by;
        }
        return Ok(());
    }
    let slot = batch
        .records
        .iter_mut()
        .find(|r| r.is_none())
        .ok_or(Error::Limit)?;
    *slot = Some(Knock {
        landing:false,
        source: source.clone(),
        speed,
        mass,
        point,
        by,
    });
    Ok(())
}
pub(super) fn same(a: &Board, b: &Board) -> bool {
    a.key().ticket.tile == b.key().ticket.tile
        && a.key().wall == b.key().wall
        && a.ordinal() == b.ordinal()
        && a.key().digest == b.key().digest
}
pub(super) fn of(prop: &Prop) -> Option<Arc<Board>> {
    match &prop.source {
        PropSource::Board(w) => w.upgrade(),
        PropSource::Bin(_)|PropSource::Bench(..)|PropSource::Pole(..)|PropSource::Lamp(..)|PropSource::Sign(..) => None,
    }
}
/// No body or Source owner mutates until the adjacent publish after stair admission.
pub(super) struct Prepared {
    wanted: [Option<Arc<Board>>; CAPACITY],
    retire: [bool; NATIVE_R2_PROP_CAPACITY],
}
impl Scene {
    pub fn actor_bank_ready(&self) -> bool {
        !self.fault && self.r2.as_ref().is_none_or(|r| !r.pending)
    }
    /// Two sealed receipt tables, cold plan and the conservative typed-Prop
    /// layout delta are included in the aggregate Scene record check.
    pub fn board_record_capacity_bytes() -> usize {
        2 * std::mem::size_of::<Batch>() + std::mem::size_of::<Prepared>() + 32 * 16
            + std::mem::size_of::<KickOrder>()
    }
    pub fn board_status(&self) -> serde_json::Value {
        serde_json::json!({"capacity":CAPACITY,"same_prop_pool":self.limits.props,"body_mass":MASS,"tough":TOUGH,"give":GIVE,"records_bytes":Self::board_record_capacity_bytes(),"active":self.props.iter().filter_map(|p|{let b=of(p)?;let(c,q)=self.backend.pose(p.body);Some(serde_json::json!({"source":{"ticket":b.key().ticket,"wall":b.key().wall,"bay":b.ordinal(),"digest":b.key().digest},"centre":c,"rotation":q,"detached":p.detached,"sleeping":self.backend.sleeping(p.body),"body_handle":p.body.body.into_raw_parts()}))}).collect::<Vec<_>>()})
    }
    pub fn remaining_board_capacity(&self) -> usize {
        // Like benches, boards can reuse their own slots plus free capacity.
        // Count every other incumbent, including detached dynamic props.
        let other = self.props.len() - self.board_count();
        CAPACITY.min(self.limits.props - other)
    }
    pub fn board_count(&self) -> usize {
        self.props.iter().filter(|p|matches!(p.source,PropSource::Board(_))).count()
    }
    pub fn retains_board(&self, b: &Board) -> bool {
        self.props.iter().filter_map(of).any(|o| same(&o, b))
    }
    /// signFalls.addBoards publishes the horizontal centre of the authored
    /// bounds through a Float32 array. A detached board is still a Rapier
    /// obstacle, but is no longer a standing post at its old fixing.
    pub fn standing_board_posts(&self, epoch:u64) -> Result<[Option<[f64;2]>; CAPACITY],Error> {
        self.check_epoch(epoch)?;
        let mut points=[None;CAPACITY];
        for (i,p) in self.props.iter().filter(|p| !p.detached && matches!(p.source,PropSource::Board(_))).enumerate(){
            let board=of(p).ok_or(Error::ForeignSource)?;
            let [x,_,z]=board.post();
            *points.get_mut(i).ok_or(Error::Limit)?=Some([x,-z]);
        }
        Ok(points)
    }
    pub fn board_pose(&self, epoch: u64, b: &Board) -> Result<Option<[[f64; 4]; 4]>, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|o| same(&o, b)))
        else {
            return Ok(None);
        };
        let (c, q) = self.backend.pose(p.body);
        let q = DQuat::from_array(q);
        let c = DVec3::from_array(c);
        Ok(Some(
            (DMat4::from_rotation_translation(q, c)
                * DMat4::from_translation(-DVec3::from_array(b.centre())))
            .to_cols_array_2d(),
        ))
    }
    pub fn can_retire_board(
        &self,
        epoch: u64,
        b: &Board,
        walker: Option<[f64; 2]>,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let Some(p) = self
            .props
            .iter()
            .find(|p| of(p).is_some_and(|o| same(&o, b)))
        else {
            return Ok(true);
        };
        let body = &self.backend.world.bodies[p.body.body];
        let collider = &self.backend.world.colliders[p.body.collider];
        let a = collider.shape().compute_aabb(
            &(*body.position() * *collider.position_wrt_parent().ok_or(Error::Backend)?),
        );
        let lo = a.mins.to_array();
        let hi = a.maxs.to_array();
        if let Some(w) = walker {
            if !w.into_iter().all(f64::is_finite) {
                return Err(Error::Invalid);
            }
            if w[0] >= lo[0] - 0.5
                && w[0] <= hi[0] + 0.5
                && -w[1] >= lo[2] - 0.5
                && -w[1] <= hi[2] + 0.5
            {
                return Ok(false);
            }
        }
        for (handle, other) in self
            .backend
            .world
            .bodies
            .iter()
            .filter(|(_, body)| body.is_enabled())
        {
            if handle == p.body.body {
                continue;
            }
            for h in other.colliders() {
                let c = &self.backend.world.colliders[*h];
                let b = c.shape().compute_aabb(
                    &(*other.position() * *c.position_wrt_parent().ok_or(Error::Backend)?),
                );
                let v = other.linvel().to_array();
                let turn = DVec3::from_array(other.angvel().to_array()).length()
                    * DVec3::from_array((b.maxs - b.mins).to_array()).length()
                    * 0.5
                    * DT;
                if !(0..3).any(|i| {
                    b.maxs[i].max(b.maxs[i] + v[i] * DT) + turn < lo[i] - 0.15
                        || b.mins[i].min(b.mins[i] + v[i] * DT) - turn > hi[i] + 0.15
                }) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    pub(super) fn check_boards(
        &self,
        epoch: u64,
        wanted: &[Arc<Board>],
        walker: Option<[f64; 2]>,
    ) -> Result<Prepared, Error> {
        self.check_epoch(epoch)?;
        if !self.actor_bank_ready() {
            return Err(Error::ForeignSource);
        }
        if wanted.len() > self.remaining_board_capacity()
            || wanted.len() + self.props.iter().filter(|p|!matches!(p.source,PropSource::Board(_))).count()
                > self.limits.props
        {
            return Err(Error::Limit);
        }
        for (i, b) in wanted.iter().enumerate() {
            if !b.owns_map(&self.map) || wanted[..i].iter().any(|o| same(o, b)) {
                return Err(Error::ForeignSource);
            }
            // Admitted identity/provenance lives with the actor. Birth-page
            // geometry is not a permanent dependency of its current body/draw.
            if self.retains_board(b) {
                continue;
            }
            if !self.retains_board(b)
                && !self.chunks.iter().any(|c| {
                    self.expected.contains(&c.ticket)
                        && c.ticket == b.key().ticket
                        && b.owns_world(&c.world)
                })
            {
                return Err(Error::Support(b.key().ticket.tile));
            }
            let centre = b.centre();
            let radius = DVec3::from_array(b.half()).length() + 1.;
            let a = self
                .pins
                .at([centre[0] - radius, -centre[2] - radius])
                .ok_or(Error::Outside([centre[0], -centre[2]]))?;
            let z = self
                .pins
                .at([centre[0] + radius, -centre[2] + radius])
                .ok_or(Error::Outside([centre[0], -centre[2]]))?;
            for y in a.1..=z.1 {
                for x in a.0..=z.0 {
                    let tile = TileId(x, y);
                    if !self
                        .chunks
                        .iter()
                        .any(|c| c.ticket.tile == tile && self.expected.contains(&c.ticket))
                    {
                        return Err(Error::Support(tile));
                    }
                }
            }
        }
        let mut retire = [false; NATIVE_R2_PROP_CAPACITY];
        for (i, p) in self.props.iter().enumerate() {
            if !matches!(p.source,PropSource::Board(_)) {
                continue;
            }
            let b = of(p).ok_or(Error::ForeignSource)?;
            if !wanted.iter().any(|w| same(&b, w)) {
                if !self.can_retire_board(epoch, &b, walker)? {
                    return Err(Error::Pinned(p.home));
                }
                retire[i] = true;
            }
        }
        Ok(Prepared {
            wanted: std::array::from_fn(|i| wanted.get(i).cloned()),
            retire,
        })
    }
    pub(super) fn publish_boards(&mut self, prepared: Prepared) {
        for i in (0..self.props.len()).rev() {
            if prepared.retire[i] {
                let p = self.props.remove(i);
                self.backend.remove(p.body);
            }
        }
        for b in prepared.wanted.into_iter().flatten() {
            if let Some(p) = self
                .props
                .iter_mut()
                .find(|p| of(p).is_some_and(|o| same(&o, &b)))
            {
                p.source = PropSource::Board(Arc::downgrade(&b));
                continue;
            }
            let body = self
                .backend
                .insert_prop(b.half(), b.centre(), [0., 0., 0., 1.], MASS);
            self.props.push(Prop {
                row: None,
                home: b.key().ticket.tile,
                digest: b.key().digest,
                body,
                detached: false,
                heard_step: None,
                spills: 0, spill_level: None,
                pending_fixing: None,
                pending_fixing_by: None,
                source: PropSource::Board(Arc::downgrade(&b)),
            });
        }
    }
    pub fn prepare_close(
        &mut self,
        epoch: u64,
        flights: &[Arc<sop_world::building_close::Flight>],
        boards: &[Arc<Board>],
        walker: Option<[f64; 2]>,
    ) -> Result<(), Error> {
        self.prepare_close_funded(epoch,flights,boards,walker,None)
    }
    pub fn prepare_close_funded(&mut self,epoch:u64,flights:&[Arc<sop_world::building_close::Flight>],boards:&[Arc<Board>],walker:Option<[f64;2]>,funding:super::ShapeFunding<'_>)->Result<(),Error>{
        let prepared = self.check_boards(epoch, boards, walker)?;
        self.prepare_steps_funded(epoch, flights, walker,funding)?;
        self.publish_boards(prepared);
        Ok(())
    }
    /// Withdrawal/reuse only; new actor admission belongs to prepare_close's
    /// authenticated source/Scene/draw transaction.
    pub fn retain_boards(
        &mut self,
        epoch: u64,
        boards: &[Arc<Board>],
        walker: Option<[f64; 2]>,
    ) -> Result<(), Error> {
        if boards.iter().any(|b| !self.retains_board(b)) {
            return Err(Error::ForeignSource);
        }
        let prepared = self.check_boards(epoch, boards, walker)?;
        self.publish_boards(prepared);
        Ok(())
    }
    pub fn kick_boards(
        &mut self,
        epoch: u64,
        walker: &sop_core::player::Walker,
        level: i32,
        active: bool,
        draw: &mut dyn FnMut() -> f64,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let speed = walker.vx.hypot(walker.vy);
        if !active
            || level != 0
            || walker.down > 0.
            || walker.flight.is_some()
            || walker.z >= 0.5
            || speed <= 2.5
        {
            return Ok(());
        }
        let mut order: KickOrder = [(0, 0, 0); CAPACITY];
        let mut count = 0;
        for (i, p) in self.props.iter().enumerate() {
            if p.detached || !matches!(p.source, PropSource::Board(_)) {
                continue;
            }
            let board = of(p).ok_or(Error::ForeignSource)?;
            if let Some((x, y)) = kick_cell(board.post(), walker) {
                *order.get_mut(count).ok_or(Error::Limit)? = (x, y, i);
                count += 1;
            }
        }
        order[..count].sort_unstable();
        for &(_, _, i) in &order[..count] {
            let p = &mut self.props[i];
            let b = of(p).ok_or(Error::ForeignSource)?;
            let c = b.centre();
            let post = b.post();
            self.backend.detach(p.body);
            p.detached = true;
            p.heard_step=Some(self.steps);
            // signFalls.start -> looseFurniture.launch authored initial blow.
            let nx = walker.vx / speed;
            let ny = walker.vy / speed;
            let half = b.half();
            let impulse = 1.15 * (speed * 0.7) / (1. / 1300. + 1. / MASS);
            let at = [
                c[0] - nx * half[0] * 0.5,
                post[1] + 0.5,
                c[2] + ny * half[2] * 0.5,
            ];
            self.backend.world.bodies[p.body.body].apply_impulse_at_point(
                rapier3d_f64::math::Vector::new(nx * impulse, impulse * 0.04, -ny * impulse),
                rapier3d_f64::math::Vector::from_array(at),
                true,
            );
            // The authored spin is a change of angular velocity. Apply the
            // corresponding angular impulse to this same upright cuboid.
            let spin = (draw() - 0.5) * (speed * 0.7) * 0.3;
            let inertia = MASS * (half[0] * half[0] + half[2] * half[2]) / 3.;
            self.backend.world.bodies[p.body.body].apply_torque_impulse(
                rapier3d_f64::math::Vector::new(0.,spin * inertia,0.),true);
            emit(
                &mut self.board_events,
                p,
                speed * 0.5,
                12.,
                post,
                None,
            )?;
        }
        Ok(())
    }
    pub fn take_board_knocks(&mut self, epoch: u64) -> Result<Batch, Error> {
        self.check_epoch(epoch)?;
        let mut batch = std::mem::take(&mut self.board_events);
        batch.sequence = Some(self.steps);
        Ok(batch)
    }
}
#[allow(
    clippy::too_many_arguments,
    reason = "Actual one-Scene contact authority and Source board rule inputs"
)]
pub(super) fn contact(
    backend: &mut Backend,
    events: &mut Batch,
    prop: &mut Prop,
    by: Option<sop_core::city_identity::CityActorId>,
    car: &mut sop_core::driving::Car,
    chassis: Body,
    a: super::prop_impacts::Motion,
    b: super::prop_impacts::Motion,
    sequence: u64,
) -> Result<Option<sop_core::driving::motion::Impact>, Error> {
    let pair = super::prop_impacts::solved(backend, chassis, prop.body, a, b)?;
    let Some(hit) = super::prop_impacts::furniture_hit(pair, prop, by) else {
        return Ok(None);
    };
    let fixing = prop
        .pending_fixing
        .filter(|_| prop.pending_fixing_by == by)
        .map(|p| p.0)
        .or_else(|| (!prop.detached && hit.closing > TOUGH).then_some(hit.closing));
    if let Some(speed) = fixing {
        // A pre-solve release already owns its handle, identity and spin.
        if !prop.detached {
            backend.detach(prop.body);
            backend.car_spin(prop,speed)?;
            prop.detached = true;
        }
        prop.pending_fixing = None;
        prop.heard_step = Some(sequence);
        // posts.bump dents at the fixing and returns the reduced impact
        // to the car. signFalls also emits its separate timber sound.
        let post = of(prop).ok_or(Error::ForeignSource)?.post();
        car.damage += GIVE * 2. * super::r2::impact_scale(car);
        car.knock_dent(post[0], -post[2], speed * GIVE, None)
            .map_err(|_| Error::Invalid)?;
        emit(events, prop, speed * 0.5, 12., post, by)?;
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: speed * GIVE,
            kind: sop_core::driving::motion::ImpactKind::Post,
            x: post[0],
            y: -post[2],
            mass: car.mass(),
        }));
    } else if prop.detached {
        if hit.closing > 1.5
            && prop
                .heard_step
                .is_none_or(|s| (sequence - s) as f64 * DT > 0.25)
        {
            prop.heard_step = Some(sequence);
            emit(
                events,
                prop,
                hit.closing * (MASS / 300.).sqrt().clamp(0.3, 1.),
                MASS,
                hit.point.to_array(),
                by,
            )?;
        }
        if hit.closing > 3. {
            car.knock_dent(
                hit.point.x,
                -hit.point.z,
                hit.closing * (MASS / 150.).sqrt().clamp(0.3, 1.),
                Some([-hit.normal.x, hit.normal.z]),
            )
            .map_err(|_| Error::Invalid)?;
        }
    } else {
        let post = of(prop).ok_or(Error::ForeignSource)?.post();
        let tough = match car.kind() {
            sop_core::driving::VehicleKind::FourWheel(_) => car.four_wheel().ok_or(Error::Invalid)?.toughness,
            sop_core::driving::VehicleKind::TwoWheel(k) => sop_core::two_wheel::profile(k).spec().toughness,
        };
        car.damage += (hit.closing - tough).max(0.) * super::r2::impact_scale(car);
        car.knock_dent(post[0], -post[2], hit.closing, None).map_err(|_| Error::Invalid)?;
        return Ok(Some(sop_core::driving::motion::Impact {
            speed: hit.closing,
            kind: sop_core::driving::motion::ImpactKind::Post,
            x: post[0],
            y: -post[2],
            mass: car.mass(),
        }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::{AssetSource, building_close as close, building_shell, tile_job::TileBytes};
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
    }
    fn block<T>(f: impl Future<Output = T>) -> T {
        let mut cx = Context::from_waker(Waker::noop());
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => v,
            Poll::Pending => panic!("local Source future pending"),
        }
    }
    #[test]
    fn actual_restaurant_board_has_one_authority_kicks_and_keeps_real_support() {
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index = Arc::new(MapIndex::decode(&block(files.read("index.json")).unwrap()).unwrap());
        let tile = TileId(1, 1);
        let ticket = Ticket {
            tile,
            generation: 1,
        };
        let mut bytes = block(TileBytes::fetch(&files, &index, tile)).unwrap();
        block(bytes.fetch_shell(&files, &index, building_shell::Request::Requested));
        let prepared = bytes.build_r1(index.clone(), None, None, || false).unwrap();
        let source = prepared
            .shell
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .close
            .as_ref()
            .unwrap()
            .clone();
        let primary = close::prepare(
            source.clone(),
            close::Key {
                ticket,
                wall: 1888,
                generation: 1,
                digest: source.digest,
            },
        )
        .unwrap();
        let boards = primary.boards(&prepared.world).unwrap();
        assert_eq!(boards.len(), 1);
        let board = &boards[0];
        assert_eq!(board.vertices().len(), 48);
        assert_eq!(board.ordinal(), 6);
        assert!(primary.facade.complete().boards().is_empty());
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(1, index, assets, Limits::default()).unwrap();
        scene.expect(1, ticket).unwrap();
        let physics = prepared.physics.as_ref().unwrap().as_ref().unwrap();
        let cooked = Cooked::prepare(physics, CookLimits::default(), || false).unwrap();
        scene.prepare_install(1, ticket, cooked).unwrap().publish();
        scene.prepare_close(1, &[], &boards, None).unwrap();
        assert_eq!(scene.status().props, 1);
        assert_eq!(scene.board_count(), 1);
        assert_eq!(scene.with_render_poses(|p| p.len()).unwrap(), 0);
        let handle = scene.props[0].body.body;
        scene.prepare_close(1, &[], &boards, None).unwrap();
        assert_eq!(scene.props[0].body.body, handle);
        let c = board.centre();
        assert_eq!(scene.standing_board_posts(1).unwrap().into_iter().flatten().collect::<Vec<_>>(),
            [[f64::from(c[0] as f32),-f64::from(c[2] as f32)]]);
        assert!(scene.standing_board_posts(2).is_err());
        let walker = sop_core::player::Walker {
            x: c[0] - 0.2,
            y: -c[2],
            vx: 4.,
            ..Default::default()
        };
        assert!(
            !scene
                .can_retire_board(1, board, Some([walker.x, walker.y]))
                .unwrap()
        );
        scene.kick_boards(1, &walker, 1, true, &mut ||panic!("wrong level")).unwrap();
        let mut walker = walker;
        walker.x = board.post()[0] - 0.68;
        scene.kick_boards(1, &walker, 0, true, &mut ||panic!("past post radius")).unwrap();
        walker.x = board.post()[0] + 0.55;
        scene.kick_boards(1, &walker, 0, true, &mut ||panic!("running away")).unwrap();
        walker.x = board.post()[0] - 0.55;
        let mut draws=0;
        for _ in 0..2 {
            scene.kick_boards(1, &walker, 0, true, &mut ||{draws+=1;0.75}).unwrap();
        }
        assert_eq!(draws,1);
        assert!((scene.backend.world.bodies[handle].angvel().y-0.21).abs()<1e-8);
        assert!(scene.props[0].detached);
        assert!(scene.standing_board_posts(1).unwrap().into_iter().flatten().next().is_none());
        let first = scene.board_pose(1, board).unwrap().unwrap();
        scene.prepare_step(1, None).unwrap().run().unwrap();
        assert_ne!(scene.board_pose(1, board).unwrap().unwrap(), first);
        let receipt = scene.take_board_knocks(1).unwrap();
        assert_eq!(receipt.records().count(), 1);
        assert_eq!(receipt.records().next().unwrap().point, board.post());
        assert!(Arc::ptr_eq(
            &receipt.records().next().unwrap().source().unwrap(),
            board
        ));
        assert_eq!(scene.take_board_knocks(1).unwrap().records().count(), 0);
        let actual = scene.backend.pose(scene.props[0].body).0;
        let car = sop_core::driving::Car::new(actual[0], -actual[2], 0.);
        scene
            .prepare_legacy_hatch(1, &car, LegacyHatchRole::NullControl)
            .unwrap();
        let proxy = scene.proxy.unwrap().0;
        scene.backend.proxy(
            proxy,
            (actual, [0., 0., 0., 1.]),
            (actual, [0., 0., 0., 1.]),
        );
        scene.backend.world.bodies[proxy.body].sleep();
        assert!(
            !scene.can_retire_board(1, board, None).unwrap(),
            "parked/sleeping body retains actual support"
        );
        assert_eq!(
            scene.prepare_close(1, &[], &[], None),
            Err(Error::Pinned(tile))
        );
        assert_eq!(scene.props[0].body.body, handle);
        scene.backend.disable_proxy(proxy);
        scene.prepare_close(1, &[], &[], None).unwrap();
        assert_eq!(scene.status().props, 0);
        assert!(!scene.backend.world.bodies.contains(handle));
        // The same real frontage is hit by the genuine R2 Hatch, approaching
        // from the street side over its captured Source terrain.
        scene.prepare_close(1, &[], &boards, None).unwrap();
        let n = board.outward();
        let mut car =
            sop_core::driving::Car::new(c[0] + n[0] * 3., -c[2] - n[2] * 3., n[2].atan2(-n[0]));
        car.vx = -n[0] * 5.;
        car.vy = n[2] * 5.;
        let mut support = sop_core::support::Support::default();
        let input = actors::Inputs::default();
        let mut hit = false;
        for _ in 0..90 {
            support.track(&*prepared.world, car.x, car.y);
            let matrix = sop_core::presentation::car_transform(&car, &support, &*prepared.world)
                .unwrap()
                .render_matrix_f64()
                .to_cols_array_2d();
            scene.prepare_r2(1, &car, matrix, &input).unwrap();
            scene
                .run_r2(
                    1,
                    &mut car,
                    Some(sop_core::driving::Controls {
                        throttle: 0.4,
                        ..Default::default()
                    }),
                    &input,
                    Default::default(),
                )
                .unwrap();
            let body = scene.props[0].body.body;
            assert!(!scene.actor_bank_ready());
            assert_eq!(scene.retain_boards(1, &[], None), Err(Error::ForeignSource));
            assert_eq!(
                scene.props[0].body.body, body,
                "sealed contact phase retains one authority"
            );
            scene.take_r2_prop_impacts(1).unwrap();
            scene.acknowledge_r2(1).unwrap();
            if scene.props[0].detached {
                hit = true;
                break;
            }
        }
        eprintln!(
            "R2 board approach car=({},{}) v=({},{}) damage={} board={}",
            car.x,
            car.y,
            car.vx,
            car.vy,
            car.damage,
            scene.board_status()
        );
        assert!(hit, "actual R2 Hatch must detach the real Source board");
        assert!(car.damage >= GIVE * 2. * 0.85);
        assert!(
            scene
                .take_board_knocks(1)
                .unwrap()
                .records()
                .any(|r| r.mass == 12. && r.speed >= TOUGH * 0.5 && r.point == board.post())
        );
        eprintln!(
            "Board Prop={} Source={} liveBatch={} drainedBatch={} BoardDescriptor={} baseShapes={} SceneRecords={}",
            std::mem::size_of::<Prop>(),
            std::mem::size_of::<PropSource>(),
            std::mem::size_of::<Batch>(),
            std::mem::size_of::<Batch>(),
            board.retained_bytes(),
            base_shape_capacity_bytes(scene.limits),
            scene.status().owned_bytes
        );
        eprintln!(
            "BoardRecordCapacity={}",
            Scene::board_record_capacity_bytes()
        );
    }
}
