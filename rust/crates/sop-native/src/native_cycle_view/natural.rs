//! Same prepared M013 family. Source offers/claims are visual, never people owners.
use super::*;
use sop_core::{
    crowd::{Appearance, PoseRevision},
    network::{GraphBudget, GraphMemory, NetworkError},
};
const ROOM: usize = 48;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Key {
    pub id: CityActorId,
    pub revision: Option<PoseRevision>,
    kind: u8,
}
impl Key {
    pub fn person(p: &PersonPose) -> Self {
        Self {
            id: p.id,
            revision: Some(p.revision),
            kind: 0,
        }
    }
    pub fn inspector(id: CityActorId) -> Self {
        Self {
            id,
            revision: None,
            kind: 1,
        }
    }
    pub fn mounted(id: CityActorId) -> Self {
        Self {
            id,
            revision: None,
            kind: 2,
        }
    }
}
#[derive(Clone, Copy)]
struct Live {
    key: Key,
    distance: f64,
    seen: bool,
    yield_slot: bool,
}
#[derive(Clone)]
struct Claims {
    live: [Option<Live>; ROOM],
    nearest: [f64; ROOM],
    offered: usize,
    reach: Option<f64>,
    next: Option<Key>,
    next_seen: bool,
    waiting: Option<(Key, f64)>,
}
impl Default for Claims {
    fn default() -> Self {
        Self {
            live: [None; ROOM],
            nearest: [f64::INFINITY; ROOM],
            offered: 0,
            reach: None,
            next: None,
            next_seen: false,
            waiting: None,
        }
    }
}
impl Claims {
    fn begin(&mut self) {
        for p in self.live.iter_mut().flatten() {
            p.seen = false;
        }
        self.nearest.fill(f64::INFINITY);
        self.offered = 0;
        self.next_seen = false;
        self.waiting = None;
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source claim packet with exact current identity, camera, readiness and funded room"
    )]
    fn offer(
        &mut self,
        key: Key,
        distance: f64,
        warm: bool,
        on: bool,
        reach: f64,
        limit: usize,
        controllers: usize,
    ) -> bool {
        if !on || !distance.is_finite() || distance < 0. {
            return false;
        }
        // Source records all offered figures, including not-yet-warm donors.
        if distance < reach + 6. {
            self.offered += 1;
            let mut d = distance;
            for old in &mut self.nearest {
                if d < *old {
                    std::mem::swap(&mut d, old);
                }
            }
        }
        let known = self
            .live
            .iter()
            .position(|p| p.is_some_and(|p| p.key == key));
        let count = self.live.iter().flatten().count();
        let radius = self.reach.unwrap_or(reach);
        if let Some(i) = known {
            let p = self.live[i].unwrap();
            if p.yield_slot || distance > radius + 6. || count > limit {
                return false;
            }
        } else {
            if !warm || distance > radius || distance < 0.3 {
                return false;
            }
            // A real controller credit refusal means this new model claim is
            // not prepared; keep its SAME simple figure, not a smaller actor cap.
            if key.kind == 0
                && self
                    .live
                    .iter()
                    .flatten()
                    .filter(|p| p.key.kind == 0)
                    .count()
                    >= controllers
            {
                return false;
            }
            let next = self.next == Some(key);
            if next {
                self.next_seen = true;
            }
            let hold = usize::from(self.next.is_some() && !next);
            if count >= limit.saturating_sub(hold) {
                if self.waiting.is_none_or(|(_, d)| distance < d) {
                    self.waiting = Some((key, distance));
                }
                return false;
            }
            let Some(i) = self.live.iter().position(Option::is_none) else {
                return false;
            };
            if next {
                self.next = None;
            }
            self.live[i] = Some(Live {
                key,
                distance,
                seen: true,
                yield_slot: false,
            });
            return true;
        }
        let p = self.live[known.unwrap()].as_mut().unwrap();
        p.distance = distance;
        p.seen = true;
        true
    }
    fn finish(&mut self, reach: f64, limit: usize) {
        self.reach = Some(if limit > 0 && self.offered > limit {
            reach.min(self.nearest[limit - 1])
        } else {
            reach
        });
        if !self.next_seen {
            self.next = None;
        }
        if let Some((key, distance)) = self.waiting
            && self.next.is_none()
        {
            let mut free = self.live.iter().flatten().count() < limit;
            let mut farthest = None;
            let mut beyond = (distance + 1.75).powi(2);
            for (i, p) in self.live.iter().enumerate() {
                if let Some(p) = p {
                    if !p.seen || p.yield_slot {
                        free = true;
                        continue;
                    }
                    let d = p.distance * p.distance;
                    if d > beyond {
                        beyond = d;
                        farthest = Some(i);
                    }
                }
            }
            if free || farthest.is_some() {
                if !free {
                    self.live[farthest.unwrap()].as_mut().unwrap().yield_slot = true;
                }
                self.next = Some(key);
            }
        }
        for p in &mut self.live {
            if p.is_some_and(|p| !p.seen) {
                *p = None;
            }
        }
    }
    fn selected(&self, key: Key) -> bool {
        self.live.iter().flatten().any(|p| p.key == key && p.seen)
    }
    fn walking(&self) -> usize {
        self.live
            .iter()
            .flatten()
            .filter(|p| p.key.kind == 0 && p.seen)
            .count()
    }
}
struct Controller {
    controller: AvatarController,
    key: Option<Key>,
    appearance: Option<Appearance>,
    outfit: i8,
    picture: glam::DMat4,
    // Payload is dropped before its genuine retained heap reservation.
    _heap: GraphMemory,
}
pub(super) struct Cohort {
    claims: Claims,
    slots: Vec<Controller>,
    budget: GraphBudget,
    pub inspector: Option<(CityActorId, [f64; 2])>,
    refused: Option<&'static str>,
    // Slots/selector are alive until their same Graph owner is released.
    _memory: GraphMemory,
}
impl Cohort {
    pub const fn header_bytes() -> usize {
        size_of::<Self>() + ROOM * size_of::<Controller>() + 3 * size_of::<Claims>()
    }
    pub fn fixed_credit(&self) -> usize {
        self._memory.bytes()
    }
    pub fn new(budget: &GraphBudget) -> Result<Box<Self>> {
        let bytes = Self::header_bytes();
        let memory = budget.reserve_memory(bytes)?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(ROOM)?;
        ensure!(
            slots.capacity() == ROOM,
            "actual M013 controller header reservation"
        );
        let staging = budget.reserve_memory(size_of::<Self>())?;
        let cohort = Box::new(Self {
            claims: Default::default(),
            slots,
            budget: budget.clone(),
            inspector: None,
            refused: None,
            _memory: memory,
        });
        drop(staging);
        Ok(cohort)
    }
    fn room(&mut self, prepared: &PreparedAvatar, wanted: usize) -> Result<()> {
        ensure!(
            prepared.source.choice.index() == 9,
            "actual prepared M013 civilian donor"
        );
        ensure!(wanted <= ROOM, "same Source M013 controller bound");
        self.refused = None;
        let quote = prepared.controller_quote()?;
        let heap = quote
            .retained_bytes
            .checked_sub(size_of::<AvatarController>())
            .context("M013 actual retained controller heap")?;
        let temporary = quote
            .construction_bytes
            .checked_sub(heap)
            .context("M013 actual constructor stack/scratch")?
            .checked_add(size_of::<Controller>())
            .context("M013 returned controller slot move record")?;
        while self.slots.len() < wanted {
            let credit = match self.budget.reserve_memory(heap) {
                Ok(p) => p,
                Err(NetworkError::Limit(reason)) => {
                    self.refused = Some(reason);
                    break;
                }
                Err(e) => return Err(anyhow::anyhow!("M013 controller credit: {e:?}")),
            };
            let staging = match self.budget.reserve_memory(temporary) {
                Ok(p) => p,
                Err(NetworkError::Limit(reason)) => {
                    self.refused = Some(reason);
                    break;
                }
                Err(e) => return Err(anyhow::anyhow!("M013 controller constructor credit: {e:?}")),
            };
            let controller = prepared.civilian_controller(1, 0)?;
            ensure!(
                controller.retained_bytes() <= quote.retained_bytes,
                "M013 actual controller capacity exceeds paid quote"
            );
            self.slots.push(Controller {
                controller,
                key: None,
                appearance: None,
                outfit: -1,
                picture: glam::DMat4::IDENTITY,
                _heap: credit,
            });
            drop(staging);
        }
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source claim packet with exact current identity, camera, readiness and funded room"
    )]
    pub fn prepare(
        &mut self,
        prepared: &PreparedAvatar,
        people: &[PersonPose],
        poses: &[CyclePose],
        selected: &[Selected],
        order: &[usize],
        input: Input,
        ready: Ready,
    ) -> Result<()> {
        let initial = self.claims.clone();
        let inspector = self.inspector;
        let plan = |room: usize| {
            let mut claims = initial.clone();
            claims.begin();
            let eye = input.camera.eye;
            let on = ready.basic() && ready.detailed && input.street;
            let limit = usize::from(input.avatar_budget);
            // Native follows actual main.ts Crowd -> Inspector -> CarPool.
            for p in people {
                let distance =
                    (p.transform.origin[0] - eye[0]).hypot(p.transform.origin[1] + eye[2]);
                let warm = p.appearance.choice == 9
                    && (p.animation.name.as_str() == "idle"
                        || prepared.clips.index(p.animation.name.as_str()).is_some());
                claims.offer(
                    Key::person(p),
                    distance,
                    warm,
                    on,
                    input.avatar_reach,
                    limit,
                    room,
                );
            }
            if let Some((id, point)) = inspector {
                claims.offer(
                    Key::inspector(id),
                    (point[0] - eye[0]).hypot(point[1] + eye[2]),
                    true,
                    on,
                    input.avatar_reach,
                    limit,
                    room,
                );
            }
            for &key in order {
                for (p, s) in poses.iter().zip(selected) {
                    if key_slot(s.key) != key || p.rider.is_none() || !s.close {
                        continue;
                    }
                    let warm = p
                        .rider
                        .is_some_and(|r| r.seed.is_some_and(|seed| seed % 14 == 9));
                    claims.offer(
                        Key::mounted(p.id),
                        (p.x - eye[0]).hypot(p.y + eye[2]),
                        warm,
                        on,
                        input.avatar_reach,
                        limit,
                        room,
                    );
                }
            }
            claims.finish(input.avatar_reach, limit);
            claims
        };
        let candidate = plan(ROOM);
        let wanted = candidate.walking();
        self.room(prepared, wanted)?;
        // Funding is complete before a controller or its RNG/Look can be claimed.
        // On refusal the same original draw order is replayed with real prepared
        // controller room; all refused figures retain their original simple rows.
        let candidate = if self.slots.len() < wanted {
            plan(self.slots.len())
        } else {
            candidate
        };
        for slot in &mut self.slots {
            if slot.key.is_some_and(|k| !candidate.selected(k)) {
                slot.controller.release(&prepared.source)?;
                slot.key = None;
                slot.appearance = None;
            }
        }
        self.claims = candidate;
        Ok(())
    }
    pub fn people_selected(&self) -> usize {
        self.claims.walking()
    }
    pub fn selected_person(&self, p: &PersonPose) -> bool {
        self.claims.selected(Key::person(p))
    }
    pub fn selected_mounted(&self, id: CityActorId) -> bool {
        self.claims.selected(Key::mounted(id))
    }
    pub fn inspector_selected(&self) -> bool {
        self.inspector
            .is_some_and(|(id, _)| self.claims.selected(Key::inspector(id)))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source claim packet with exact current identity, camera, readiness and funded room"
    )]
    pub fn packet(
        &mut self,
        prepared: &PreparedAvatar,
        resolver: OutfitResolver,
        p: PersonPose,
        camera: Camera,
        dt: f64,
        size: f64,
        umbrella: bool,
        random: &mut sop_core::random::SessionRandom,
    ) -> Result<AvatarDrawPacket> {
        let key = Key::person(&p);
        ensure!(
            self.claims.selected(key) && p.appearance.choice == 9,
            "same selected M013 full ID/revision"
        );
        let at = self
            .slots
            .iter()
            .position(|s| s.key == Some(key))
            .or_else(|| self.slots.iter().position(|s| s.key.is_none()))
            .context("M013 selected actual controller room")?;
        let slot = &mut self.slots[at];
        if slot.key != Some(key) {
            slot.controller.reclaim_civilian(
                &prepared.source,
                &prepared.clips,
                p.appearance.group.try_into()?,
                p.appearance.person.try_into()?,
            )?;
            slot.key = Some(key);
            slot.appearance = Some(p.appearance);
            slot.outfit = resolver(
                &prepared.wardrobe.matching,
                AvatarLook::from_hex(p.appearance.look.hex, p.appearance.look.sleeves)?,
            );
        }
        ensure!(
            slot.appearance == Some(p.appearance),
            "M013 appearance changed within same full ID/revision"
        );
        let forward = (glam::DVec3::from_array(camera.target)
            - glam::DVec3::from_array(camera.eye))
        .normalize();
        let a = p.animation;
        slot.controller.set_umbrella(umbrella);
        slot.controller.update_with_idle_choice(
            &prepared.source,
            &prepared.clips,
            AvatarVisualInput {
                target: p.transform.render_matrix_f64(),
                action: AvatarAction {
                    name: a.name.as_str(),
                    time: a.t,
                    from: a.from.map(|c| c.as_str()),
                    from_time: a.ft,
                    from_weight: a.w,
                    looped: a.name.looping(),
                    from_looped: a.from.is_some_and(|c| c.looping()),
                    blend: a.blend,
                    gait: a.gait,
                    phase: a.phase,
                    foot_down: 0.,
                },
                seat: None,
                dt: if p.held { 0. } else { dt },
                camera_forward: forward.to_array(),
                idle_choice: 0.,
            },
            None,
            &mut || AvatarIdleDraw::new(random.draw()).expect("independent M013 visual draw"),
        )?;
        let packet = AvatarDrawPacket::new(
            &prepared.source,
            slot.controller.evaluator(),
            slot.controller.state().root * glam::DMat4::from_scale(glam::DVec3::splat(size)),
            prepared.wardrobe.wear(slot.outfit)?,
            &prepared.phone,
            slot.controller.state().phone_visible,
        )?;
        slot.picture =
            glam::DMat4::from_cols_array_2d(&packet.uniform().body.model.map(|c| c.map(f64::from)));
        Ok(packet)
    }
    pub fn hand(
        &self,
        prepared: &PreparedAvatar,
        id: CityActorId,
        revision: PoseRevision,
    ) -> Result<Option<[f64; 3]>> {
        let key = Key {
            id,
            revision: Some(revision),
            kind: 0,
        };
        if !self.claims.selected(key) {
            return Ok(None);
        }
        let slot = self
            .slots
            .iter()
            .find(|s| s.key == Some(key))
            .context("M013 accepted current rig controller")?;
        let hand = prepared
            .source
            .rig
            .nodes
            .iter()
            .position(|n| n.name == "Bip01_L_Hand")
            .context("actual M013 umbrella left hand absent")?;
        let point = (slot.picture * slot.controller.evaluator().globals()[hand])
            .transform_point3(glam::DVec3::ZERO);
        ensure!(point.is_finite(), "M013 actual current hand nonfinite");
        Ok(Some(point.to_array()))
    }
    pub fn reset(&mut self, prepared: &PreparedAvatar) -> Result<()> {
        for slot in &mut self.slots {
            slot.controller.release(&prepared.source)?;
            slot.key = None;
            slot.appearance = None;
        }
        self.claims = Default::default();
        self.inspector = None;
        self.refused = None;
        Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.slots.capacity() * size_of::<Controller>()
            + self
                .slots
                .iter()
                .map(|s| s.controller.retained_bytes() - size_of::<AvatarController>())
                .sum::<usize>()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"donor":"male-adult-07","choice":9,"bank_bound":ROOM,"controllers":self.slots.len(),"controller_credit":self.slots.iter().map(|s|s._heap.bytes()).sum::<usize>(),"header_credit":self._memory.bytes(),"actual_cpu_bytes":self.retained_bytes(),"refused":self.refused,"offered":self.claims.offered,"next_reach":self.claims.reach,"selected_people":self.claims.walking(),"inspector_selected":self.inspector_selected(),"selected":self.claims.live.iter().flatten().filter(|p|p.seen).map(|p|serde_json::json!({"id":p.key.id,"revision":p.key.revision,"kind":p.key.kind,"distance":p.distance})).collect::<Vec<_>>(),"other_donors_ready":false,"global_role_priority_complete":false})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn keys() -> (
        sop_core::city_identity::CityIds,
        Vec<sop_core::city_identity::ActorLease>,
    ) {
        let budget = GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&budget, 64).unwrap();
        let leases = (0..4).map(|_| ids.allocate().unwrap()).collect();
        (ids, leases)
    }
    fn key(id: CityActorId, kind: u8) -> Key {
        Key {
            id,
            revision: (kind == 0).then(PoseRevision::default),
            kind,
        }
    }
    #[test]
    fn source_order_nearest_waiter_six_metre_keep_and_simple_fallback() {
        let (_ids, leases) = keys();
        let a = key(leases[0].id(), 0);
        let b = key(leases[1].id(), 1);
        let rider = key(leases[2].id(), 2);
        let near = key(leases[3].id(), 0);
        let mut c = Claims::default();
        c.begin();
        assert!(c.offer(a, 20., true, true, 36., 2, 48));
        assert!(c.offer(b, 18., true, true, 36., 2, 48));
        assert!(
            !c.offer(rider, 2., false, true, 36., 2, 48),
            "an unprepared donor stays simple"
        );
        assert!(!c.offer(near, 3., true, true, 36., 2, 48));
        c.finish(36., 2);
        assert_eq!(c.reach, Some(3.));
        assert!(c.selected(a) && c.selected(b));
        assert_eq!(c.next, Some(near));
        // The next actual claim releases the far row, holds this exact nearest
        // waiting key, and never changes the original figure ordering.
        c.begin();
        assert!(!c.offer(a, 20., true, true, 36., 2, 48));
        assert!(!c.offer(b, 18., true, true, 36., 2, 48));
        assert!(!c.offer(near, 3., true, true, 36., 2, 48));
        c.finish(36., 2);
        c.begin();
        assert!(!c.offer(a, 20., true, true, 36., 2, 48));
        assert!(c.offer(b, 18., true, true, 36., 2, 48));
        assert!(c.offer(near, 3., true, true, 36., 2, 48));
        c.finish(36., 2);
        assert!(c.selected(near));
        let mut keep = Claims::default();
        keep.begin();
        assert!(keep.offer(a, 8., true, true, 8., 2, 48));
        keep.finish(8., 2);
        keep.begin();
        assert!(keep.offer(a, 14., true, true, 8., 2, 48));
        keep.finish(8., 2);
        keep.begin();
        assert!(!keep.offer(a, 14.01, true, true, 8., 2, 48));
        keep.finish(8., 2);
        assert!(!keep.selected(a));
        keep.begin();
        assert!(!keep.offer(a, 0.29, true, true, 8., 2, 48));
        assert!(!keep.offer(a, 1., true, false, 8., 2, 48));
        assert!(
            !keep.offer(a, 1., true, true, 8., 2, 0),
            "unfunded controller leaves original simple figure"
        );
    }
    #[test]
    fn equal_distance_uses_source_offer_order_and_full_generation() {
        let (ids, mut leases) = keys();
        let old = leases.remove(0);
        let old_key = key(old.id(), 0);
        let b = key(leases[0].id(), 1);
        let mut c = Claims::default();
        c.begin();
        assert!(c.offer(old_key, 4., true, true, 8., 1, 48));
        assert!(!c.offer(b, 4., true, true, 8., 1, 48));
        c.finish(8., 1);
        assert!(c.selected(old_key));
        drop(old);
        let replacement = ids.allocate().unwrap();
        let fresh = key(replacement.id(), 0);
        assert_ne!(fresh, old_key);
        c.begin();
        assert!(!c.offer(fresh, 4., true, true, 8., 1, 48));
        c.finish(8., 1);
        assert!(!c.selected(old_key));
        c.begin();
        assert!(c.offer(fresh, 4., true, true, 8., 1, 48));
        c.finish(8., 1);
        assert!(c.selected(fresh));
    }
    fn prepared() -> PreparedAvatar {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
        let read = |p| std::fs::read(root.join(p)).unwrap();
        PreparedAvatar::prepare(
            sop_world::models::avatar::AvatarChoice::new(9).unwrap(),
            &read("male-adult-07.glb"),
            &read("clips.bin"),
            &read("actions.bin"),
            sop_world::models::avatar::AvatarAppearance {
                look: None,
                outfit: -1,
            },
        )
        .unwrap()
    }
    #[test]
    fn actual_m013_controller_credit_refusal_identity_pause_rain_and_refund() {
        let p = prepared();
        let quote = p.controller_quote().unwrap();
        let headers = Cohort::header_bytes();
        let budget = GraphBudget::new(sop_core::network::GraphLimits {
            bytes: headers + quote.construction_bytes + quote.retained_bytes + 4096,
            ..Default::default()
        });
        let before = budget.usage().bytes;
        let mut cohort = Cohort::new(&budget).unwrap();
        assert_eq!(budget.usage().bytes - before, headers);
        let room = budget
            .reserve_memory(budget.limits().bytes - budget.usage().bytes)
            .unwrap();
        cohort.room(&p, 1).unwrap();
        assert!(cohort.slots.is_empty() && cohort.refused.is_some());
        drop(room);
        cohort.room(&p, 1).unwrap();
        assert_eq!(cohort.slots.len(), 1);
        assert_eq!(
            budget.usage().bytes - before,
            headers + quote.retained_bytes - size_of::<AvatarController>()
        );
        let ids = sop_core::city_identity::CityIds::new(&GraphBudget::new(Default::default()), 2)
            .unwrap();
        let lease = ids.allocate().unwrap();
        let person = PersonPose {
            id: lease.id(),
            revision: Default::default(),
            appearance: Appearance {
                group: 1,
                person: 0,
                choice: 9,
                look: SourceLook {
                    hex: [0x928374, 0x293847, 0x564738, 0x756483],
                    sleeves: true,
                },
            },
            rider_seed: None,
            animation: Default::default(),
            transform: sop_core::presentation::Transform {
                origin: [3., 2., 0.],
                axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            },
            held: false,
        };
        let k = Key::person(&person);
        cohort.claims.begin();
        assert!(cohort.claims.offer(k, 3., true, true, 36., 24, 1));
        cohort.claims.finish(36., 24);
        let camera = Camera {
            eye: [0., 1.7, 0.],
            target: [3., 1.7, -2.],
            up: [0., 1., 0.],
            fov: 60.,
            near: 0.1,
        };
        let mut random = Default::default();
        let dry = cohort
            .packet(
                &p,
                sop_world::models::avatar::source_outfit,
                person,
                camera,
                0.,
                1.,
                false,
                &mut random,
            )
            .unwrap();
        let phase = cohort.slots[0].controller.state().phase;
        let draws = random.draws();
        let paused = cohort
            .packet(
                &p,
                sop_world::models::avatar::source_outfit,
                person,
                camera,
                0.,
                1.,
                false,
                &mut random,
            )
            .unwrap();
        assert_eq!(dry.uniform().body.model, paused.uniform().body.model);
        assert_eq!(cohort.slots[0].controller.state().phase, phase);
        assert_eq!(random.draws(), draws);
        cohort
            .packet(
                &p,
                sop_world::models::avatar::source_outfit,
                person,
                camera,
                0.1,
                1.,
                true,
                &mut random,
            )
            .unwrap();
        assert!(
            cohort
                .hand(&p, person.id, person.revision)
                .unwrap()
                .is_some()
        );
        let foreign = ids.allocate().unwrap();
        assert!(
            cohort
                .hand(&p, foreign.id(), Default::default())
                .unwrap()
                .is_none()
        );
        assert!(
            cohort.retained_bytes()
                <= cohort._memory.bytes()
                    + cohort.slots.iter().map(|s| s._heap.bytes()).sum::<usize>()
        );
        cohort.reset(&p).unwrap();
        assert!(
            cohort
                .hand(&p, person.id, person.revision)
                .unwrap()
                .is_none()
        );
        println!(
            "M013 slots48 headers={headers} controller_retained={} construction={} exact_retained={}",
            quote.retained_bytes,
            quote.construction_bytes,
            cohort.retained_bytes()
        );
        drop(cohort);
        assert_eq!(budget.usage().bytes, before);
    }
}
