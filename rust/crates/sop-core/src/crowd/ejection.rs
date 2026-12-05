//! Actual source spawnAt/knock/revive. Source callback reuses the same person at the authenticated Figure capacity.
use super::*;
use crate::driving::cycle::RiderLook;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SpawnAt {
    pub(super) point: [f64; 2],
    pub(super) rider: Option<RiderLook>,
}
pub(super) fn revive(p: &mut Person) {
    p.hurt = None;
    p.grave = false;
    if p.state == State::Down {
        p.time = 1.25;
    }
}
impl Crowd {
    /// Source Figure capacity is independent of Native callback staging slots.
    pub fn set_source_room(&mut self,room:usize)->Result<(),Error>{
        if room==0||room>self.capacity()||!self.people.is_empty()||self.pending.is_some(){return Err(Error::Invalid("Source Crowd room phase"));}
        self.source_room=Some(room);Ok(())
    }
    pub fn source_reuses(&self)->bool { self.source_room.is_some_and(|n|self.people.len()>=n) }
    pub fn source_vacancies(&self)->usize { self.source_room.unwrap_or(self.capacity()).saturating_sub(self.people.len()+usize::from(self.pending.is_some()&&self.pending_reuse.is_none())) }
    pub(super) fn admit_reused(&mut self,ids:&CityIds)->Result<Option<CityActorId>,Error>{
        let (id,revision)=self.pending_reuse.ok_or(Error::Invalid("Source reused person receipt"))?;
        let actor=self.people.iter_mut().find(|p|p.id()==id).ok_or(Error::Invalid("Source reused person retired"))?;
        if actor.revision!=revision||!ids.owns(&actor.lease){return Err(Error::Invalid("Source reused person owner/pose"));}
        let next=revision.0.checked_add(1).ok_or(Error::Limit("Source person pose revision"))?;
        actor.data=self.pending.take().ok_or(Error::Invalid("Source reused person candidate"))?;
        actor.revision=PoseRevision(next);self.pending_spawn=None;self.pending_reuse=None;Ok(Some(id))
    }
    pub fn preflight_spawn_at(&self, graph: &WalkGraph, ids: &CityIds) -> Result<(), Error> {
        self.preflight_spawn_at_inner(graph, ids, None)
    }
    pub fn preflight_spawn_at_with_capacity(
        &self,
        graph: &WalkGraph,
        ids: &CityIds,
        capacity: &crate::city_identity::ActorCapacity,
    ) -> Result<(), Error> {
        self.preflight_spawn_at_inner(graph, ids, Some(capacity))
    }
    fn preflight_spawn_at_inner(
        &self,
        graph: &WalkGraph,
        ids: &CityIds,
        capacity: Option<&crate::city_identity::ActorCapacity>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let id_ready = capacity.map_or_else(
            || ids.available() > 0,
            |c| ids.owns_capacity(c) && c.remaining() > 0,
        );
        if self.pending.is_some() || !self.source_reuses() && (self.available() == 0 || !id_ready) {
            return Err(Error::Limit("source spawnAt reserved capacity"));
        }
        if self.indexed.is_empty()
            || self
                .graph_anchor
                .as_ref()
                .is_some_and(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("source spawnAt walk owner"));
        }
        Ok(())
    }

    /// A complete retained source spawnAt candidate. Nearest/fallback selection,
    /// constructor RNG and place run once; Look override follows place exactly.
    /// False asset readiness in admit keeps this same candidate and draw count.
    pub fn prepare_spawn_at(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        point: [f64; 2],
        rider: Option<RiderLook>,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<&Person, Error> {
        self.prepare_spawn_at_with_work_limit(
            graph,
            env,
            point,
            rider,
            wardrobe,
            r,
            self.limits.work,
        )
    }
    /// Same constructor/query order with a caller's remaining shared work cap.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_spawn_at_with_work_limit(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        point: [f64; 2],
        rider: Option<RiderLook>,
        wardrobe: Wardrobe,
        r: &mut dyn FnMut() -> f64,
        work: usize,
    ) -> Result<&Person, Error> {
        if work == 0 || work > self.limits.work {
            return Err(Error::Limit("source spawnAt work allowance"));
        }
        if let Some(e) = self.fault {
            return Err(e);
        }
        let request = SpawnAt { point, rider };
        if self.pending.is_some() {
            if self.pending_spawn != Some(request) {
                return Err(Error::Invalid("foreign pending spawnAt"));
            }
            return self
                .pending
                .as_ref()
                .ok_or(Error::Invalid("pending source spawnAt"));
        }
        if self.source_reuses(){
            let mut cursor=self.begin_spawn_at_cursor(graph,point,rider)?;
            if !matches!(self.advance_spawn_at_cursor(&mut cursor,env,wardrobe,r,&mut |_|true)?,SpawnProgress::Ready){return Err(Error::Invalid("Source synchronous reuse support"));}
            return self.pending.as_ref().ok_or(Error::Invalid("Source reused candidate"));
        }
        if self.people.len() >= self.limits.people {
            return Err(Error::Limit("crowd ejection capacity"));
        }
        if self.indexed.is_empty() {
            return Err(Error::Invalid("no walkable edges for source spawnAt"));
        }
        if !point.into_iter().all(|v| v.is_finite() && v.abs() < 1e8)
            || ![wardrobe.cold, wardrobe.warm]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
            || rider.is_some_and(|r| {
                r.look.hex.into_iter().any(|c| c > 0xffffff)
                    || r.seed.is_some_and(|s| s > 9007199254740991)
            })
            || self
                .graph_anchor
                .as_ref()
                .is_some_and(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("crowd spawnAt request"));
        }
        let q = Queries::new(env, work);
        let mut at = self.nearest_inner(&q, point[0], point[1]);
        if at.is_none() {
            let mut edge = None;
            let mut station = 0.;
            for _ in 0..4 {
                if edge.as_ref().is_some_and(|e| !self.indoor(&q, e, true)) {
                    break;
                }
                edge = self.anywhere(&q, r);
                let Some(e) = &edge else {
                    break;
                };
                station = q.random(r) * e.path().length();
            }
            at = edge.map(|edge| Spot { edge, station });
        }
        let prefix = work - q.left.get();
        if let Some(e) = q.fault.get() {
            self.fault = Some(e);
            return Err(e);
        }
        let at = at.ok_or(Error::Invalid("no walkable edges for source spawnAt"))?;
        let remaining = q.left.get();
        let prepared = self
            .prepare_at_budget(graph, env, at, wardrobe, r, remaining)
            .map(|_| ());
        self.last_work += prefix;
        prepared?;
        let p = self.pending.as_mut().unwrap();
        [p.x, p.y] = point;
        p.then = None;
        if let Some(rider) = rider {
            p.appearance.look = rider.look;
            p.rider_seed = rider.seed;
            if let Some(seed) = rider.seed {
                p.appearance.choice = (seed % 14) as usize;
            }
        }
        self.pending_spawn = Some(request);
        Ok(self.pending.as_ref().unwrap())
    }
    pub fn available(&self) -> usize {
        self.limits.people - self.people.len() - usize::from(self.pending.is_some()&&self.pending_reuse.is_none())
    }
    pub fn knock(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
        hurt: u8,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !velocity.into_iter().all(f64::is_finite) || hurt > 2 {
            return Err(Error::Invalid("crowd knock"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd knock actor"))?
            .data;
        let v = r();
        if !v.is_finite() || !(0. ..1.).contains(&v) {
            self.fault = Some(Error::Invalid("crowd knock random"));
            return Err(self.fault.unwrap());
        }
        p.state = State::Down;
        p.time = 3. + v * 2.;
        if hurt != 0 && p.hurt.is_none() {
            p.hurt = Some(0.);
        }
        if hurt > 1 {
            p.grave = true;
        }
        [p.vx, p.vy] = velocity;
        p.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
        p.animation.play(Clip::Fall, true, 0.08);
        Ok(())
    }
    /// Actual Source Crowd.scare; the three shared RNG draws occur only for
    /// eligible walking/rejoining/held people, in existing actor order.
    pub fn source_scare(&mut self,point:[f64;2],radius:f64,random:&mut dyn FnMut()->f64)->Result<(),Error>{
        self.source_scare_count(point,radius,random).map(|_|())
    }
    /// Same Source loop and order, with an allocation-free reaction receipt.
    pub fn source_scare_count(&mut self,point:[f64;2],radius:f64,random:&mut dyn FnMut()->f64)->Result<usize,Error>{
        if self.fault.is_some()||!point.into_iter().chain([radius]).all(f64::is_finite)||radius<0.{return Err(Error::Invalid("Source Crowd scare"));}
        let mut count=0;
        for actual in &mut self.people{
            let p=&mut actual.data;
            if !matches!(p.state,State::Walk|State::Rejoin|State::Hold){continue;}
            let dx=p.x-point[0];let dy=p.y-point[1];if dx.hypot(dy)>radius{continue;}
            let mut draw=||{let value=random();if value.is_finite()&&(0. ..1.).contains(&value){Ok(value)}else{Err(Error::Invalid("Source Crowd scare random"))}};
            let angle=dy.atan2(dx)+(draw()?-0.5)*0.8;let pace=5.+draw()?;let time=2.5+draw()?*2.;
            p.state=State::Flee;p.time=time;p.vx=angle.cos()*pace;p.vy=angle.sin()*pace;
            count+=1;
        }
        Ok(count)
    }
    pub fn revive(&mut self, id: CityActorId) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd revive actor"))?
            .data;
        revive(p);
        Ok(())
    }
    /// Source ambulance carry moves the SAME actual patient between its real
    /// bearers. Admission/support is the host's pre-step responsibility. A
    /// retired patient is never reconstructed or redirected to a reused slot.
    pub fn carry_patient(
        &mut self,
        id: CityActorId,
        point: Option<[f64; 2]>,
        heading: Option<f64>,
    ) -> Result<bool, Error> {
        if let Some(e) = self.fault { return Err(e); }
        if point.is_some_and(|p| p.into_iter().any(|v| !v.is_finite() || v.abs() > 1e7))
            || heading.is_some_and(|h| !h.is_finite()) {
            return Err(Error::Invalid("ambulance actual patient pose"));
        }
        let Some(p) = self.people.iter_mut().find(|p|p.id()==id).map(|p|&mut p.data) else {
            return Ok(false);
        };
        if let Some([x,y]) = point { p.x=x;p.y=y;p.vx=0.;p.vy=0.; }
        if let Some(h) = heading { p.heading=h; }
        Ok(true)
    }
    pub fn run_after_getup(&mut self, id: CityActorId, velocity: [f64; 2]) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !velocity.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("crowd then"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd then actor"))?
            .data;
        p.then = Some(velocity);
        Ok(())
    }
}

#[cfg(test)]
#[path="reuse_tests.rs"]
mod reuse_tests;
