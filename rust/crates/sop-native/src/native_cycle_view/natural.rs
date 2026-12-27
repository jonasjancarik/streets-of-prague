//! Same prepared M013 family. Source offers/claims are visual, never people owners.
use super::*;
use sop_core::{
    crowd::{Appearance, PoseRevision},
    network::{GraphBudget, GraphMemory, NetworkError},
};
const ROOM: usize = 48;
use sop_core::presentation::avatar_claims::{Key,Offer};
#[derive(Clone, Copy)]
struct Live {
    key: Key,
    distance: f64,
    vertical: f64,
    seen: bool,
    yield_slot: bool,
    exiting: bool,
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
    reserved:usize,
    waiting_priority:usize,
    foreground:usize,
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
            reserved:0,waiting_priority:0,foreground:0,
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
        self.offer_with_exit(key, distance, warm, on, reach, limit, controllers, 0., false)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source claim packet with exact current identity, camera, readiness and funded room"
    )]
    fn offer_with_exit(
        &mut self,
        key: Key,
        distance: f64,
        warm: bool,
        on: bool,
        reach: f64,
        limit: usize,
        controllers: usize,
        vertical: f64,
        exiting: bool,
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
        // rocketbox.ts gives an active door transition the full tier
        // radius. A driver who is already standing goes back to crowd reach.
        let radius = if exiting { reach } else { self.reach.unwrap_or(reach) };
        if distance > radius + 6. { return false; }
        let priority = key.priority() || exiting;
        let known = self
            .live
            .iter()
            .position(|p| p.is_some_and(|p| p.key == key));
        let count = self.live.iter().flatten().count()+self.foreground;
        if let Some(i) = known {
            let p = self.live[i].unwrap();
            if p.yield_slot || (count > limit && !priority) {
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
                    .filter(|p| p.key.kind == 0&&p.key.donor==key.donor)
                    .count()
                    >= controllers
            {
                return false;
            }
            let next = self.next == Some(key);
            if next {
                self.next_seen = true;
            }
            let hold = if priority{0}else{self.reserved+usize::from(self.next.is_some() && !next)};
            if count >= limit.saturating_sub(hold) {
                if priority { self.waiting_priority += 1; }
                else if self.waiting.is_none_or(|(_, d)| distance < d) {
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
            // The previous frame's reservation lasts through all offers.
            self.live[i] = Some(Live {
                key,
                distance,
                vertical,
                seen: true,
                yield_slot: false,
                exiting,
            });
            return true;
        }
        let p = self.live[known.unwrap()].as_mut().unwrap();
        p.distance = distance;
        p.vertical = vertical;
        p.exiting = exiting;
        p.seen = true;
        true
    }
    fn finish(&mut self, reach: f64, limit: usize) {
        self.reach = Some(if limit > 0 && self.offered > limit {
            reach.min(self.nearest[limit - 1])
        } else {
            reach
        });
        self.reserved=self.waiting_priority;
        let need = if self.waiting_priority == 0 { 0 } else {
            self.live.iter().flatten().filter(|p|p.seen).count()
                .saturating_add(self.foreground).saturating_add(self.waiting_priority).saturating_sub(limit)
        };
        // At most48 actual claims; repeatedly choose the farthest eligible
        // civilian without sorting/reordering any Source offer or actor.
        for _ in 0..need.min(ROOM){
            // rocketbox.frame ranks priority displacement in 3D. The
            // nearest waiting pedestrian below competes in plan view only.
            let far = self.live.iter().enumerate().filter_map(|(i, p)| {
                p.filter(|p| p.seen && !p.yield_slot && !p.exiting && !p.key.priority())
                    .map(|p| (i, p.distance * p.distance + p.vertical * p.vertical))
            }).max_by(|a,b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
            if let Some((i,_))=far{self.live[i].as_mut().unwrap().yield_slot=true;}else{break;}
        }
        self.waiting_priority=0;
        if self.reserved>0||!self.next_seen {
            self.next = None;
        }
        if let Some((key, distance)) = self.waiting
            && self.next.is_none()&&self.reserved==0
        {
            let mut free = self.live.iter().flatten().count()+self.foreground < limit;
            let mut farthest = None;
            let mut beyond = (distance + 1.75).powi(2);
            for (i, p) in self.live.iter().enumerate() {
                if let Some(p) = p {
                    if !p.seen || p.yield_slot {
                        free = true;
                        continue;
                    }
                    let d = p.distance * p.distance;
                    if !p.exiting && !p.key.priority() && d > beyond {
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
    donor:usize,
    controller: AvatarController,
    key: Option<Key>,
    appearance: Option<Appearance>,
    outfit: i8,
    picture: glam::DMat4,
    // Payload is dropped before its genuine retained heap reservation.
    _heap: GraphMemory,
}
pub(super) struct Cohort {
    donors:Option<Arc<crate::native_avatar_donor_data::Prepared>>,
    claims: Claims,
    slots: Vec<Controller>,
    budget: GraphBudget,
    pub inspector: Option<(CityActorId, [f64; 3])>,
    pub foreground:bool,
    pub driver_exit:bool,
    refused: Option<&'static str>,
    // Slots/selector are alive until their same Graph owner is released.
    _memory: GraphMemory,
}
// Payloads always drop before the candidate header credit, including refusal.
struct StagedControllers { slots:Vec<Controller>, memory:Option<GraphMemory> }
impl StagedControllers { fn empty()->Self{Self{slots:Vec::new(),memory:None}} }
impl Cohort {
    pub const fn header_bytes() -> usize {
        size_of::<Self>() + ROOM * size_of::<Controller>() + 4*size_of::<[usize;14]>() + 3 * size_of::<Claims>()+size_of::<sop_core::presentation::avatar_claims::Selection>()
    }
    pub(super) fn same_budget(&self,budget:&GraphBudget)->bool{self.budget.same_owner(budget)}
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
            donors:None,
            claims: Default::default(),
            slots,
            budget: budget.clone(),
            inspector: None,
            foreground:false,
            driver_exit:false,
            refused: None,
            _memory: memory,
        });
        drop(staging);
        Ok(cohort)
    }
    pub(super) fn set_donors(&mut self,prepared:&PreparedAvatar,donors:Arc<crate::native_avatar_donor_data::Prepared>)->Result<()> {
        ensure!(donors.sources[9].source.owns(&prepared.source.identity())&&donors.sources.iter().enumerate().all(|(i,p)|p.source.choice.index()==i),"same complete authentic donor source set");
        if let Some(old)=&self.donors{ensure!(Arc::ptr_eq(old,&donors),"live donor set changed without actual scene reset");}
        self.donors=Some(donors);Ok(())
    }
    fn stage_donors(&mut self,candidate:&Claims,prepared:&PreparedAvatar)->Result<StagedControllers>{
        let mut wanted=[0usize;14];let mut available=[0usize;14];
        for p in candidate.live.iter().flatten().filter(|p|p.seen&&p.key.kind==0){wanted[usize::from(p.key.donor)]+=1;}
        for slot in &self.slots{available[slot.donor]+=1;}
        if (0..14).all(|i|wanted[i]<=available[i]){return Ok(StagedControllers::empty());}
        let staging=match self.budget.reserve_memory(ROOM*size_of::<Controller>()+size_of::<StagedControllers>()){
            Ok(value)=>value,Err(NetworkError::Limit(reason))=>{self.refused=Some(reason);return Ok(StagedControllers::empty());},Err(error)=>return Err(error.into()),
        };
        let mut slots=Vec::new();slots.try_reserve_exact(ROOM)?;ensure!(slots.capacity()==ROOM,"actual staged donor controller headers");
        self.refused=None;
        'donors:for donor in 0..14{
            let source=self.donors.as_ref().and_then(|d|d.source(donor)).unwrap_or(prepared);
            while available[donor]<wanted[donor]{
                let quote=source.controller_quote()?;
                let heap=quote.retained_bytes.checked_sub(size_of::<AvatarController>()).context("actual donor controller heap")?;
                let credit=match self.budget.reserve_memory(heap){Ok(value)=>value,Err(NetworkError::Limit(reason))=>{self.refused=Some(reason);break 'donors;},Err(error)=>return Err(error.into())};
                let temporary=quote.construction_bytes.checked_sub(heap).and_then(|n|n.checked_add(size_of::<Controller>())).context("actual donor controller constructor")?;
                let constructor=match self.budget.reserve_memory(temporary){Ok(value)=>value,Err(NetworkError::Limit(reason))=>{self.refused=Some(reason);break 'donors;},Err(error)=>return Err(error.into())};
                let controller=source.civilian_controller(1,0)?;ensure!(controller.retained_bytes()<=quote.retained_bytes,"actual donor controller retained quote");
                slots.push(Controller{donor,controller,key:None,appearance:None,outfit:-1,picture:glam::DMat4::IDENTITY,_heap:credit});
                available[donor]+=1;drop(constructor);
            }
        }
        Ok(StagedControllers{slots,memory:Some(staging)})
    }
    fn install_donor_slots(&mut self,candidate:&Claims,mut staged:StagedControllers,prepared:&PreparedAvatar)->Result<()> {
        if staged.memory.is_none(){
            for slot in &mut self.slots{if slot.key.is_some_and(|key|!candidate.selected(key)){let source=self.donors.as_ref().and_then(|d|d.source(slot.donor)).unwrap_or(prepared);slot.controller.release(&source.source)?;slot.key=None;slot.appearance=None;}}
            return Ok(());
        }
        let mut wanted=[0usize;14];let mut retained=[0usize;14];let mut count=[0usize;14];
        for p in candidate.live.iter().flatten().filter(|p|p.seen&&p.key.kind==0){wanted[usize::from(p.key.donor)]+=1;}
        for slot in &self.slots{if slot.key.is_some_and(|key|candidate.selected(key)){retained[slot.donor]+=1;}}
        staged.slots.retain(|slot|{let keep=count[slot.donor]+retained[slot.donor]<wanted[slot.donor];if keep{count[slot.donor]+=1;}keep});
        let mut old=std::mem::take(&mut self.slots);
        for mut slot in old.drain(..){
            let keep=if slot.key.is_some_and(|key|candidate.selected(key)){retained[slot.donor]-=1;true}else{count[slot.donor]+retained[slot.donor]<wanted[slot.donor]};
            if slot.key.is_some_and(|key|!candidate.selected(key)){let source=self.donors.as_ref().and_then(|d|d.source(slot.donor)).unwrap_or(prepared);slot.controller.release(&source.source)?;slot.key=None;slot.appearance=None;}
            if keep{count[slot.donor]+=1;staged.slots.push(slot);}
        }
        ensure!(staged.slots.len()<=ROOM,"same global48 donor controllers");
        self.slots=std::mem::take(&mut staged.slots);drop(old);drop(staged);Ok(())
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
                donor:9,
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
    pub(super) fn prepare(
        &mut self,
        prepared: &PreparedAvatar,
        people: &[PersonPose],
        people_slots: &mut [Option<Slot>],
        driver: &DriverLookup<'_>,
        poses: &[CyclePose],
        selected: &[Selected],
        heads: &[usize; 20],
        order: &[usize],
        input: Input,
        ready: Ready,
        roles:&mut super::RoleVisit<'_>,
    ) -> Result<()> {
        let donors=self.donors.clone();
        let source=|choice:usize|if let Some(donors)=&donors{donors.source(choice)}else{(choice==9).then_some(prepared)};
        let initial = self.claims.clone();
        let inspector = self.inspector;
        let foreground=usize::from(self.foreground)+usize::from(self.driver_exit);
        let mut plan = |rooms: [usize;14]| -> Result<Claims>{
            let mut claims = initial.clone();
            claims.foreground=foreground;
            claims.begin();
            let eye = input.camera.eye;
            let on = ready.basic() && ready.detailed && input.street;
            let limit = usize::from(input.avatar_budget);
            // Native follows actual main.ts Crowd -> Inspector -> CarPool.
            ensure!(people_slots.len() >= people.len(), "civilian selection capacity");
            for (p, slot) in people.iter().zip(people_slots.iter_mut()) {
                let row = slot.get_or_insert(Slot::new(p.id));
                if row.id != p.id {
                    *row = Slot::new(p.id);
                }
                row.close = false;
                row.fallback = None;
                if !on { continue; }
                let distance =
                    (p.transform.origin[0] - eye[0]).hypot(p.transform.origin[1] + eye[2]);
                // The old density radius can exceed the current tier for
                // one frame. Keep both boundaries, including exact slack.
                if distance > claims.reach.unwrap_or(0.).max(input.avatar_reach) + 6. { continue; }
                let exiting = driver(p).is_some_and(|(_,seat)|seat.is_some());
                let warm = source(p.appearance.choice).is_some_and(|prepared|p.animation.name.as_str()=="idle"||prepared.clips.index(p.animation.name.as_str()).is_some());
                row.close = claims.offer_with_exit(
                    Key::person(p.id,p.revision,p.appearance.choice),
                    distance,
                    warm,
                    on,
                    input.avatar_reach,
                    limit,
                    rooms[p.appearance.choice],
                    p.transform.origin[2] - eye[1],
                    exiting,
                );
            }
            roles(false,&mut|offer:Offer|{claims.offer(offer.key,(offer.point[0]-eye[0]).hypot(offer.point[1]+eye[2]),offer.warm,on,input.avatar_reach,limit,ROOM);})?;
            if let Some((id, point)) = inspector {
                claims.offer_with_exit(
                    Key::inspector(id),
                    (point[0] - eye[0]).hypot(point[1] + eye[2]),
                    true,
                    on,
                    input.avatar_reach,
                    limit,
                    ROOM,
                    point[2] - eye[1],
                    false,
                );
            }
            for i in grouped(selected, heads, order) {
                let p = &poses[i];
                if p.rider.is_none() || !selected[i].close {
                    continue;
                }
                let donor=p.rider.and_then(|r|r.seed).map(|seed|(seed%14)as usize);
                let warm=donor.is_some_and(|donor|source(donor).is_some());
                claims.offer_with_exit(
                    Key::mounted_donor(p.id,donor.unwrap_or(9)),
                    (p.x - eye[0]).hypot(p.y + eye[2]),
                    warm,
                    on,
                    input.avatar_reach,
                    limit,
                    ROOM,
                    p.height - eye[1],
                    false,
                );
            }
            roles(true,&mut|offer:Offer|{claims.offer(offer.key,(offer.point[0]-eye[0]).hypot(offer.point[1]+eye[2]),offer.warm,on,input.avatar_reach,limit,ROOM);})?;
            claims.finish(input.avatar_reach, limit);
            Ok(claims)
        };
        let candidate = plan([ROOM;14])?;
        let staged=if donors.is_some(){self.stage_donors(&candidate,prepared)?}else{self.room(prepared,candidate.walking())?;StagedControllers::empty()};
        let mut available=[0usize;14];for slot in self.slots.iter().chain(&staged.slots){available[slot.donor]+=1;}
        let mut needed=[0usize;14];for live in candidate.live.iter().flatten().filter(|p|p.seen&&p.key.kind==0){needed[usize::from(live.key.donor)]+=1;}
        let candidate=if (0..14).any(|i|needed[i]>available[i]){plan(available)?}else{candidate};
        if donors.is_some(){self.install_donor_slots(&candidate,staged,prepared)?;}else{
            for slot in &mut self.slots{if slot.key.is_some_and(|key|!candidate.selected(key)){slot.controller.release(&prepared.source)?;slot.key=None;slot.appearance=None;}}
        }
        self.claims = candidate;
        Ok(())
    }
    pub fn people_selected(&self) -> usize {
        self.claims.walking()
    }
    pub(super) fn donor_source(&self,choice:usize)->Option<&PreparedAvatar>{self.donors.as_ref().and_then(|d|d.source(choice))}
    pub(super) fn donors(&self)->Option<&Arc<crate::native_avatar_donor_data::Prepared>>{self.donors.as_ref()}
    pub fn selection(&self)->sop_core::presentation::avatar_claims::Selection{sop_core::presentation::avatar_claims::Selection{keys:self.claims.live.map(|p|p.filter(|p|p.seen).map(|p|p.key)),foreground:self.foreground}}
    pub fn selected_mounted(&self, id: CityActorId) -> bool {
        self.claims.live.iter().flatten().any(|p|p.seen&&p.key.id==id&&p.key.kind==2)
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
        driver: Option<(usize,Option<sop_world::models::avatar::AvatarSeat>)>,
        display: Option<sop_core::presentation::Transform>,
    ) -> Result<AvatarDrawPacket> {
        let donors=self.donors.clone();
        let prepared=donors.as_ref().and_then(|d|d.source(p.appearance.choice)).unwrap_or(prepared);
        let key = Key::person(p.id,p.revision,p.appearance.choice);
        ensure!(
            self.claims.selected(key) && p.appearance.choice == prepared.source.choice.index(),
            "same selected Source donor/full ID/revision"
        );
        let at = self
            .slots
            .iter()
            .position(|s| s.key == Some(key))
            .or_else(|| self.slots.iter().position(|s| s.key.is_none()&&s.donor==p.appearance.choice))
            .context("selected Source donor controller room")?;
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
        slot.controller.set_texting(if driver.is_none() { p.texting } else { None });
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
                seat: driver.and_then(|(_,seat)|seat),
                dt: if p.held { 0. } else { dt },
                camera_forward: forward.to_array(),
                idle_choice: 0.,
            },
            None,
            &mut || AvatarIdleDraw::new(random.draw()).expect("independent M013 visual draw"),
        )?;
        // The controller measures speed from its previous target even on
        // repeated draws. Keep that target authoritative and move only the
        // unseated civilian's final packet (including its phone and hand).
        let root = display.filter(|_| driver.is_none_or(|(_, seat)| seat.is_none()))
            .map_or_else(|| slot.controller.state().root, |pose| {
                pose.render_matrix_f64() * glam::DMat4::from_quat(sop_world::models::avatar::avatar_front())
            });
        let packet = AvatarDrawPacket::new(
            &prepared.source,
            slot.controller.evaluator(),
            root * glam::DMat4::from_scale(glam::DVec3::splat(size)),
            prepared.wardrobe.wear(if driver.is_some(){-1}else{slot.outfit})?,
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
        let Some(key)=self.claims.live.iter().flatten().find(|p|p.seen&&p.key.id==id&&p.key.revision==sop_core::presentation::avatar_claims::Revision::Crowd(revision)).map(|p|p.key)else{return Ok(None);};
        let prepared=self.donors.as_ref().and_then(|d|d.source(usize::from(key.donor))).unwrap_or(prepared);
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
            let prepared=self.donors.as_ref().and_then(|d|d.source(slot.donor)).unwrap_or(prepared);
            slot.controller.release(&prepared.source)?;
            slot.key = None;
            slot.appearance = None;
        }
        self.claims = Default::default();
        self.inspector = None;
        self.foreground=false;
        self.driver_exit=false;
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
        serde_json::json!({"donor":if self.donors.is_some(){"source-catalogue-14"}else{"male-adult-07"},"choice":if self.donors.is_some(){None}else{Some(9)},"bank_bound":ROOM,"controllers":self.slots.len(),"controller_credit":self.slots.iter().map(|s|s._heap.bytes()).sum::<usize>(),"header_credit":self._memory.bytes(),"actual_cpu_bytes":self.retained_bytes(),"refused":self.refused,"offered":self.claims.offered,"next_reach":self.claims.reach,"selected_people":self.claims.walking(),"inspector_selected":self.inspector_selected(),"selected":self.claims.live.iter().flatten().filter(|p|p.seen).map(|p|serde_json::json!({"id":p.key.id,"revision":match p.key.revision{sop_core::presentation::avatar_claims::Revision::Crowd(r)=>serde_json::json!(r),sop_core::presentation::avatar_claims::Revision::Stable=>serde_json::Value::Null,r=>serde_json::json!(r)},"donor":p.key.donor,"kind":p.key.kind,"distance":p.distance})).collect::<Vec<_>>(),"other_donors_ready":self.donors.is_some(),"global_role_priority_complete":true,"reserved_priority":self.claims.reserved,"foreground_priority":self.claims.foreground})
    }
    pub(super) fn scripted_natural(&self)->(super::ScriptedNatural,impl Iterator<Item=(Key,f64)>+Clone+'_){
        (super::ScriptedNatural{
            bank_bound:ROOM,
            controllers:self.slots.len(),actual_cpu_bytes:self.retained_bytes(),header_credit:self._memory.bytes(),
            controller_credit:self.slots.iter().map(|s|s._heap.bytes()).sum(),all_donors:self.donors.is_some(),global_roles:true,
            selected_people:self.claims.walking(),inspector_selected:self.inspector_selected(),foreground_priority:self.claims.foreground,
        },self.claims.live.iter().flatten().filter(|p|p.seen).map(|p|(p.key,p.distance)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripted_borrowed_metrics_match_actual_status_and_keep_refusal_as_backpressure(){
        let budget=GraphBudget::new(Default::default());let mut c=Cohort::new(&budget).unwrap();
        let(_ids,leases)=keys();c.claims.begin();c.claims.offer(key(leases[0].id(),0),2.,true,true,36.,48,48);c.claims.finish(36.,48);
        c.refused=Some("actual controller credit backpressure");
        let status=c.status();let(m,rows)=c.scripted_natural();let rows:Vec<_>=rows.collect();
        assert_eq!(m.controllers,status["controllers"].as_u64().unwrap()as usize);
        assert_eq!(m.bank_bound,status["bank_bound"].as_u64().unwrap()as usize);
        assert_eq!(m.actual_cpu_bytes,status["actual_cpu_bytes"].as_u64().unwrap()as usize);
        assert_eq!(m.header_credit,status["header_credit"].as_u64().unwrap()as usize);
        assert_eq!(m.controller_credit,status["controller_credit"].as_u64().unwrap()as usize);
        assert_eq!(m.selected_people,status["selected_people"].as_u64().unwrap()as usize);
        assert_eq!(m.inspector_selected,status["inspector_selected"].as_bool().unwrap());
        assert_eq!(m.foreground_priority,status["foreground_priority"].as_u64().unwrap()as usize);
        assert_eq!(m.all_donors,status["other_donors_ready"].as_bool().unwrap());assert_eq!(m.global_roles,status["global_role_priority_complete"].as_bool().unwrap());
        assert_eq!(rows.len(),status["selected"].as_array().unwrap().len());assert_eq!(serde_json::to_value(rows[0].0.id).unwrap(),status["selected"][0]["id"]);
        assert_eq!(rows[0].0.donor,status["selected"][0]["donor"].as_u64().unwrap()as u8);assert_eq!(rows[0].0.kind,status["selected"][0]["kind"].as_u64().unwrap()as u8);assert_eq!(rows[0].1,status["selected"][0]["distance"].as_f64().unwrap());
    }
    #[test]
    fn driver_exit_uses_full_reach_and_cannot_be_displaced_mid_door() {
        let (_ids, leases) = keys();
        let driver = key(leases[0].id(),0);
        let walker = key(leases[1].id(),0);
        let officer = Key::role(leases[2].id(),sop_core::presentation::avatar_claims::Revision::Police(72),0);
        let mut c = Claims { reach:Some(5.), ..Default::default() };
        c.begin();
        assert!(!c.offer(driver,32.,true,true,36.,2,48));
        assert!(c.offer_with_exit(driver,32.,true,true,36.,2,48,0.,true));
        assert!(c.offer(walker,3.,true,true,36.,2,48));
        assert!(!c.offer(officer,4.,true,true,36.,2,48));
        c.finish(36.,2);
        let yields = |key| c.live.iter().flatten().find(|p|p.key==key).unwrap().yield_slot;
        assert!(yields(walker));
        assert!(!yields(driver));
        c.begin();
        assert!(c.offer_with_exit(driver,42.,true,true,36.,1,48,0.,true));
        c.finish(36.,1);
        c.begin();
        assert!(!c.offer_with_exit(driver,42.01,true,true,36.,1,48,0.,true));
        c.finish(36.,1);
        assert!(!c.selected(driver));
        c.reach=Some(5.);
        c.begin();
        assert!(!c.offer_with_exit(driver,32.,true,true,36.,2,48,0.,false));
        assert!(!c.offer_with_exit(driver,0.29,true,true,36.,2,48,0.,true));
        assert!(!c.offer_with_exit(driver,4.,true,true,36.,2,0,0.,true));
        assert_eq!(c.offered,3);
    }

    #[test]
    fn full_room_keeps_door_priority_until_all_offers_finish() {
        let (_ids, leases) = keys();
        let driver = key(leases[0].id(),0);
        let walker = key(leases[1].id(),0);
        let other = key(leases[2].id(),0);
        let mut c = Claims::default();
        c.begin();
        assert!(c.offer(walker,3.,true,true,36.,1,48));
        assert!(!c.offer_with_exit(driver,4.,true,true,36.,1,48,0.,true));
        c.finish(36.,1);
        assert_eq!(c.reserved,1);
        c.begin();
        assert!(!c.offer(walker,3.,true,true,36.,1,48));
        assert!(!c.offer_with_exit(driver,4.,true,true,36.,1,48,0.,true));
        c.finish(36.,1);
        c.begin();
        assert!(c.offer_with_exit(driver,4.,true,true,36.,2,48,0.,true));
        assert!(!c.offer(other,2.,true,true,36.,2,48));
        c.finish(36.,2);
        assert!(c.selected(driver));
        assert_eq!(c.reserved,0);
        c.begin();
        assert!(c.offer(driver,4.,true,true,36.,2,48));
        assert!(c.offer(other,2.,true,true,36.,2,48));
        c.finish(36.,2);
        assert!(!c.live.iter().flatten().any(|p|p.exiting));
    }

    #[test]
    fn priority_uses_height_but_waiting_civilian_uses_street_distance() {
        let (_ids, leases) = keys();
        let high = key(leases[0].id(), 0);
        let far = key(leases[1].id(), 0);
        let walker = key(leases[2].id(), 0);
        let officer = Key::role(leases[2].id(), sop_core::presentation::avatar_claims::Revision::Police(72), 0);
        for (waiting, displaced) in [(walker, far), (officer, high)] {
            let mut c = Claims::default();
            c.begin();
            assert!(c.offer_with_exit(high, 6., true, true, 36., 2, 48, -9., false));
            assert!(c.offer(far, 9., true, true, 36., 2, 48));
            assert!(!c.offer(waiting, 3., true, true, 36., 2, 48));
            c.finish(36., 2);
            for p in c.live.iter().flatten() {
                assert_eq!(p.yield_slot, p.key == displaced);
            }
        }
    }

    #[test]
    fn priority_reserves_only_civilian_slots_and_keeps_source_order_and_foreground(){
        let(_ids,leases)=keys();let a=key(leases[0].id(),0);let b=key(leases[1].id(),0);let officer=Key::role(leases[2].id(),sop_core::presentation::avatar_claims::Revision::Police(71),0);
        let mut c=Claims::default();c.begin();assert!(c.offer(a,20.,true,true,36.,2,48));assert!(c.offer(b,19.,true,true,36.,2,48));assert!(!c.offer(officer,18.,true,true,36.,2,48));c.finish(36.,2);assert_eq!(c.reserved,1);assert!(c.live.iter().flatten().find(|p|p.key==a).unwrap().yield_slot);
        for _ in 0..2{c.begin();c.offer(a,20.,true,true,36.,2,48);c.offer(b,19.,true,true,36.,2,48);c.offer(officer,18.,true,true,36.,2,48);c.finish(36.,2);}
        assert!(c.selected(officer));assert!(!c.selected(a));assert!(c.selected(b));
        c.begin();assert!(c.offer(officer,18.,true,true,36.,1,48),"roles keep their existing Source claim when the budget contracts");c.finish(36.,1);assert!(c.selected(officer));
        let mut with_self=Claims::default();with_self.foreground=1;with_self.begin();assert!(with_self.offer(officer,2.,true,true,36.,2,48));assert!(!with_self.offer(a,3.,true,true,36.,2,48));with_self.finish(36.,2);assert_eq!(with_self.live.iter().flatten().filter(|p|p.seen).count(),1);
        let changed=Key{donor:1,..officer};assert!(!with_self.selected(changed));assert!(!with_self.selected(Key{revision:sop_core::presentation::avatar_claims::Revision::Police(72),..officer}));
    }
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
            revision: if kind==0{sop_core::presentation::avatar_claims::Revision::Crowd(PoseRevision::default())}else{sop_core::presentation::avatar_claims::Revision::Stable},
            kind,donor:9,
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
    fn stable_people_refresh_pose_and_recheck_riders_after_rejection() {
        let (_ids, leases) = keys();
        let a = walking_person(leases[0].id(), 0);
        let b = walking_person(leases[1].id(), 1);
        let c = walking_person(leases[2].id(), 2);
        let mut people = Vec::with_capacity(2);
        let mut sorted = Vec::with_capacity(2);
        refresh_people(&mut people, &mut sorted, [b, a], 2, &[]).unwrap();
        let mut moved = b;
        moved.transform.origin[1] += 4.;
        refresh_people(&mut people, &mut sorted, [moved, a], 2, &[]).unwrap();
        assert_eq!(people[0].transform.origin, moved.transform.origin);
        assert!(refresh_people(&mut people, &mut sorted, [b, a], 2, &[a.id.encoded()]).is_err());
        for _ in 0..2 {
            assert!(refresh_people(&mut people, &mut sorted, [c, c], 2, &[]).is_err());
        }
        assert!(refresh_people(&mut people, &mut sorted, [c, a, b], 2, &[]).is_err());
        refresh_people(&mut people, &mut sorted, [c, a], 2, &[b.id.encoded()]).unwrap();
        assert_eq!(people[0].id, c.id);
        refresh_people(&mut people, &mut sorted, [a], 2, &[c.id.encoded()]).unwrap();
        assert_eq!(sorted, [a.id.encoded()]);
    }

    fn walking_person(id: CityActorId, choice: usize) -> PersonPose {
        PersonPose {
            id,
            revision: Default::default(),
            appearance: Appearance {
                group: 1,
                person: 0,
                choice,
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
            texting: None,
        }
    }
    #[test]
    #[ignore = "requires the actual fourteen Rocketbox assets"]
    fn actual_guide_and_rain_grips_use_each_selected_donor_hand() {
        use crate::native_avatar_donor_data::{Memory, Original, Prepared};
        use sop_world::models::{avatar::{AvatarAppearance, AvatarChoice, MAX_FOREGROUND_AVATAR_CPU_BYTES}, umbrellas};
        use sop_world::streaming::{Budget, Cache};
        let cache = Cache::<()>::new(Budget {
            tiles: 1, jobs: 1, cpu_bytes: 256 * 1024 * 1024, gpu_bytes: 1,
        }).unwrap();
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/rocketbox");
        let read = |file: &str| std::fs::read(data.join(file)).unwrap();
        let header = cache.reserve_temporary_cpu(size_of::<Prepared>() + 2 * size_of::<usize>()).unwrap();
        let mut rows = std::array::from_fn(|_| None);
        let sources: [_; 14] = std::array::from_fn(|i| {
            let mut loan = cache.reserve_temporary_cpu(MAX_FOREGROUND_AVATAR_CPU_BYTES).unwrap();
            let choice = AvatarChoice::new(i as u8).unwrap();
            let mut p = PreparedAvatar::prepare(
                choice, &read(&format!("{}.glb", choice.id())), &read("clips.bin"), &read("actions.bin"),
                AvatarAppearance { look: None, outfit: -1 },
            ).unwrap();
            p.release_upload_pixels();
            loan.shrink_to(p.retained_bytes() + 2 * size_of::<usize>()).unwrap();
            rows[i] = Some(loan);
            Arc::new(p)
        });
        let p = sources[9].clone();
        let original = Original::new(&cache, p.clone()).unwrap();
        drop(rows[9].take());
        let models = Arc::new(Prepared {
            sources, original, memory: std::sync::Mutex::new(Memory { rows, header }),
        });
        let graph = GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&graph, 14).unwrap();
        let mut cohort = Cohort::new(&graph).unwrap();
        cohort.set_donors(&p, models.clone()).unwrap();
        let owners: Vec<_> = (0..14).map(|_| ids.allocate().unwrap()).collect();
        let people: Vec<_> = owners.iter().enumerate().map(|(i, a)| walking_person(a.id(), i)).collect();
        let mut claims = Claims::default();
        claims.begin();
        for person in &people {
            let key = Key::person(person.id, person.revision, person.appearance.choice);
            assert!(claims.offer(key, 3., true, true, 36., 24, 1));
        }
        claims.finish(36., 24);
        let staged = cohort.stage_donors(&claims, &p).unwrap();
        cohort.install_donor_slots(&claims, staged, &p).unwrap();
        cohort.claims = claims;
        let camera = Camera {
            eye: [0., 1.7, 0.], target: [3., 1.7, -2.], up: [0., 1., 0.], fov: 60., near: 0.1,
        };
        let mut rng = Default::default();
        for person in people {
            let i = person.appearance.choice;
            let source = &models.sources[i].source;
            let packet = cohort.packet(
                &p, sop_world::models::avatar::source_outfit, person, camera, 1. / 60., 1., true, &mut rng, None, None,
            ).unwrap();
            let hand = cohort.hand(&p, person.id, person.revision).unwrap().unwrap();
            let node = source.rig.nodes.iter().position(|n| n.name == "Bip01_L_Hand").unwrap();
            let controller = &cohort.slots.iter().find(|c| c.donor == i).unwrap().controller;
            let model = glam::DMat4::from_cols_array_2d(&packet.uniform().body.model.map(|c| c.map(f64::from)));
            let joint = (model * controller.evaluator().globals()[node]).transform_point3(glam::DVec3::ZERO);
            assert_eq!(joint.to_array(), hand);
            if matches!(i, 2 | 11) {
                let exit = sop_world::models::avatar::AvatarSeat {
                    seat: glam::DMat4::from_translation(glam::dvec3(3.,1.,-2.)),
                    door: [3.8,2.], elapsed:0.24, duration:0.48,
                };
                let expected = exit.place(person.transform.render_matrix_f64(),models.sources[i].clips.seated_hips).unwrap();
                let exiting = cohort.packet(
                    &p, sop_world::models::avatar::source_outfit, person, camera, 1./60., 1., false, &mut rng, Some((i,Some(exit))), None,
                ).unwrap();
                let root=glam::Mat4::from_cols_array_2d(&exiting.uniform().body.model);
                assert!(root.w_axis.truncate().distance(expected.w_axis.truncate().as_vec3()) < 1e-5);
            }
            for serial in [i as u64, 1_010_188] {
                let grip = umbrellas::gripped(serial, hand, 0.72).unwrap();
                assert!(grip.transform_point3(glam::dvec3(0.1, 1.22, 0.)).distance(joint) < 1e-8);
            }
        }
        cohort.reset(&p).unwrap();
        for owner in owners {
            assert!(cohort.hand(&p, owner.id(), Default::default()).unwrap().is_none());
        }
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
        let person = walking_person(lease.id(), 9);
        let k = Key::person(person.id,person.revision,person.appearance.choice);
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
                None,
                None,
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
                None,
                None,
            )
            .unwrap();
        assert_eq!(dry.uniform().body.model, paused.uniform().body.model);
        assert_eq!(cohort.slots[0].controller.state().phase, phase);
        assert_eq!(random.draws(), draws);
        let actual = cohort.slots[0].controller.state().root;
        let grip = cohort.hand(&p, person.id, person.revision).unwrap().unwrap();
        let mut sample = person.transform;
        sample.origin[0] += 0.125;
        let picture = cohort.packet(
            &p, sop_world::models::avatar::source_outfit, person, camera, 0., 1., false,
            &mut random, None, Some(sample),
        ).unwrap();
        assert_eq!(cohort.slots[0].controller.state().root, actual);
        assert_eq!(cohort.slots[0].controller.state().phase, phase);
        assert_eq!(random.draws(), draws);
        assert_eq!(picture.uniform().body.model[3][0], sample.origin[0] as f32);
        let moved = cohort.hand(&p, person.id, person.revision).unwrap().unwrap();
        assert!((moved[0] - grip[0] - 0.125).abs() < 1e-6);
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
                None,
                None,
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
