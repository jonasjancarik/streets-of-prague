//! Source furniture rules on Rapier fixing witnesses and solved pairs. No response solver.
use super::{
    Error, Prop,
    backend::{Backend, Body},
};
#[cfg(test)]
use super::bins;
use rapier3d_f64::math::Vector;
use sop_core::driving::Car;
// Each admitted bin or bench can meet both keyed chassis and land in one solve.
// A landing has its own receipt even if both chassis contacts were silent.
pub const PROP_CAPACITY: usize = super::NATIVE_R2_PROP_CAPACITY;
pub const CAPACITY: usize = 3 * PROP_CAPACITY;
pub(super) fn records_bytes(props: usize) -> usize {
    // Live receipts and one independently owned exact-length drain.
    2 * 3 * props * std::mem::size_of::<Option<Receipt>>()
        + props.min(EXTRA_LIMIT) * size_of::<(usize, ExtraLanding)>()
}
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Detachment,
    DetachedBody,
    StandingWall,
    BenchDetachment,
    BenchDetachedBody,
    BenchStandingWall,
    BenchLanding,
    BinLanding,
}
impl Rule {
    pub fn is_bench(self)->bool{matches!(self,Self::BenchDetachment|Self::BenchDetachedBody|Self::BenchStandingWall|Self::BenchLanding)}
    pub fn landing(self)->bool{matches!(self,Self::BenchLanding|Self::BinLanding)}
    pub fn standing(self)->bool{matches!(self,Self::StandingWall|Self::BenchStandingWall)}
    pub fn detachment(self)->bool{matches!(self,Self::Detachment|Self::BenchDetachment)}
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Notice {
    pub by_prop: bool,
    pub speed: f64,
    pub mass: f64,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Receipt {
    pub furniture: Option<sop_world::models::furniture_solids::Family>,
    pub body:Option<sop_core::city_identity::CityActorId>,
    pub row: u32,
    pub home: sop_world::streaming::TileId,
    pub source_digest: [u8; 32],
    pub rule: Rule,
    pub first_fixed_response: bool,
    pub spill: u8,
    pub point: [f64; 3],
    /// Body centre for loose landings, solver point for direct impacts.
    pub effect_at: [f64; 2],
    pub normal: [f64; 3],
    pub impulse_to_prop: [f64; 3],
    pub closing_speed: f64,
    pub fixing_speed: Option<f64>,
    pub damage: f64,
    pub dent_force: f64,
    pub heard: f64,
    pub notice: Option<Notice>,
}
const EXTRA_LIMIT: usize = super::boards::CAPACITY + super::lamp_posts::CAPACITY
    + super::wire_poles::CAPACITY + super::sign_posts::CAPACITY;
pub struct ExtraLanding {
    pub source: Falling,
    pub point: [f64;3],
    pub speed: f64,
    pub mass: f64,
}
pub enum Falling {
    Board(std::sync::Arc<sop_world::building_close::Board>),
    Lamp(std::sync::Arc<crate::native_lamp_post_source::Lamp>),
    Wire(std::sync::Arc<sop_world::native_wire_poles::Pole>),
    Sign(std::sync::Arc<sop_world::traffic_signs::post::Post>),
}
pub enum Landing<'a> {
    Furniture(&'a Receipt),
    Extra(&'a ExtraLanding),
}
/// Private construction, no Clone: a drained step cannot replay on GPU recovery.
pub struct Batch {
    extra: Vec<(usize, ExtraLanding)>,
    epoch: u64,
    sequence: u64,
    records: Box<[Option<Receipt>]>,
    len: usize,
    owned:Option<sop_core::city_identity::CityActorId>,
}
impl Batch {
    // Each extra is inserted before the next ordinary landing. Both streams
    // are already ordered by the same detachment serial, independent of tile.
    pub fn landings(&self) -> impl Iterator<Item=Landing<'_>> {
        let mut ordinary = self.records().filter(|r| r.rule.landing());
        let mut extra = self.extra.iter().peekable();
        let mut consumed = 0;
        std::iter::from_fn(move || {
            if extra.peek().is_some_and(|(index,_)| *index == consumed) {
                return extra.next().map(|(_,hit)| Landing::Extra(hit));
            }
            let hit = ordinary.next()?;
            consumed += 1;
            Some(Landing::Furniture(hit))
        })
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn owned_id(&self)->Option<sop_core::city_identity::CityActorId>{self.owned}
    pub fn records(&self) -> impl Iterator<Item = &Receipt> {
        self.records[..self.len].iter().flatten()
    }
    /// City slots are capped at2^20; bit31 is a disjoint mapped-prop namespace.
    /// Epoch is the genuine host lifetime. Whole-survey rows are bounded at2^18.
    pub fn prop_key(&self, row: u32) -> u64 {
        (self.epoch << 32) | 0x8000_0000 | u64::from(row)
    }
}
#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    velocity: Vector,
    omega: Vector,
}
impl Motion {
    pub fn sample(b: &Backend, body: Body) -> Result<Self, Error> {
        let r = &b.world.bodies[body.body];
        let out = Self {
            velocity: r.linvel(),
            omega: r.angvel(),
        };
        if !out.velocity.length_squared().is_finite() || !out.omega.length_squared().is_finite() {
            return Err(Error::BackendAt("rigid velocity sample"));
        }
        Ok(out)
    }
    pub fn components(self)->(Vector,Vector){(self.velocity,self.omega)}
    pub fn bound(self, radius: f64) -> f64 {
        self.velocity.length() + self.omega.length() * radius
    }
}
pub(super) struct Solved {
    pub incoming:Vector,
    pub other_incoming:Vector,
    pub point: Vector,
    pub normal: Vector,
    pub impulse: Vector,
    pub closing: f64,
}
/// Cuboid/cuboid only. Same verified solver-manifold/contact-ID API as actors.
pub(super) fn solved(
    b: &Backend,
    a: Body,
    other: Body,
    am: Motion,
    bm: Motion,
) -> Result<Option<Solved>, Error> {
    let pair = b.world.narrow_phase.contact_pair(a.collider, other.collider);
    if pair.is_none() && b.split.is_none() { return Ok(None); }
    let first = pair.is_some_and(|p| p.collider1 == a.collider);
    let super::backend::substeps::Totals {
        mut total, mut largest, mut closing, mut point, mut impulse, mut normal,
        mut incoming, mut other_incoming,
    } = b.early_totals(a.collider, other.collider, am.components(), bm.components());
    for m in pair.map_or(&[][..], |p| p.solver_manifolds()) {
        let n = m.data.normal * if first { 1. } else { -1. };
        let mut seen = super::backend::SolverPoints::default();
        let mut sum = 0.;
        for sc in &m.data.solver_contacts {
            let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
            if !seen.insert(i, m.points.len())
                .map_err(|e| e.at("prop_impacts solver contact index"))?
            {
                continue;
            }
            let p = &m.points[i];
            let lambda = p.data.impulse;
            if !lambda.is_finite() || lambda < 0. {
                return Err(Error::BackendAt("prop solver impulse/finite state"));
            }
            if lambda == 0. {
                continue;
            }
            let (local, da, db) = if first {
                (p.local_p1, p.data.solver_dp1, p.data.solver_dp2)
            } else {
                (p.local_p2, p.data.solver_dp2, p.data.solver_dp1)
            };
            let at = b.world.colliders[a.collider]
                .position()
                .transform_point(local);
            closing = closing.max(
                ((am.velocity + am.omega.cross(da)) - (bm.velocity + bm.omega.cross(db)))
                    .dot(n)
                    .max(0.),
            );
            point += at * lambda;
            incoming+=(am.velocity+am.omega.cross(da))*lambda;
            other_incoming+=(bm.velocity+bm.omega.cross(db))*lambda;
            total += lambda;
            sum += lambda;
        }
        impulse += n * sum;
        if sum > largest {
            largest = sum;
            normal = n;
        }
    }
    if total == 0. {
        return Ok(None);
    }
    let out = Solved {
        incoming:incoming/total,
        other_incoming:other_incoming/total,
        point: point / total,
        normal,
        impulse,
        closing,
    };
    if !out.incoming.is_finite()||!out.other_incoming.is_finite()||!out.point.is_finite()
        || !out.normal.is_finite()
        || !out.impulse.is_finite()
        || !out.closing.is_finite()
    {
        return Err(Error::BackendAt("prop solver impulse/finite state"));
    }
    Ok(Some(out))
}
/// Source loosen() and post hits charge the broken fixing at contact.
/// A simultaneous impact can leave this pair with no positive impulse.
/// Keep the real pre-step witness in that case, never infer momentum.
pub(super) struct FurnitureHit {
    pub point: Vector,
    pub normal: Vector,
    pub impulse: Vector,
    pub closing: f64,
}
pub(super) fn furniture_hit(
    solved: Option<Solved>,
    prop: &Prop,
    by: Option<sop_core::city_identity::CityActorId>,
) -> Option<FurnitureHit> {
    if let Some(hit) = solved {
        return Some(FurnitureHit {
            point: hit.point, normal: hit.normal, impulse: hit.impulse, closing: hit.closing,
        });
    }
    let (closing, witness) = prop.pending_fixing.filter(|_| prop.pending_fixing_by == by)?;
    Some(FurnitureHit {
        point: Vector::from_array(witness.point),
        normal: Vector::from_array(witness.normal),
        impulse: Vector::ZERO,
        closing,
    })
}
pub(super) struct Effects {
    records: Box<[Option<Receipt>]>,
    len: usize,
    pending: bool,
    total: u64,
    notices: u64,
    damage: f64,
}
impl Default for Effects {
    fn default() -> Self {
        Self::new(super::BASE_PROP_CAPACITY)
    }
}
impl Effects {
    pub(super) fn new(props: usize) -> Self {
        assert!(props <= PROP_CAPACITY);
        Self {
            records: vec![None; 3 * props].into_boxed_slice(),
            len: 0,
            pending: false,
            total: 0,
            notices: 0,
            damage: 0.,
        }
    }
}
pub(super) fn bin_spill(prop:&mut Prop,speed:f64,landing:bool)->u8 {
    if matches!(prop.source,super::PropSource::Bin(_)) {return spill_count(&mut prop.spills,speed,landing);}
    let Some(f)=prop.furniture_family() else{return 0;};
    recycling_spill(f,&mut prop.spills,speed,landing)
}
fn recycling_spill(f:sop_world::models::furniture_solids::Family,spills:&mut u8,speed:f64,landing:bool)->u8 {
    if f.castors() && *spills==0 {return spill_count(spills,speed,landing);}
    if !f.bottles() || *spills>=3 || speed<=4. {return 0;}
    *spills+=1;
    let n=if landing{10.+speed*4.}else{30.+speed*5.};
    n.min(120.).round() as u8
}
fn spill_count(spills:&mut u8,speed:f64,landing:bool)->u8 {
    if *spills>=2 || speed<=if landing{2.5}else{4.}{return 0;}
    *spills+=1;
    let n=if landing{14.+speed*3.}else{4.+speed*0.5};
    n.min(120.).round() as u8
}
#[test]
fn recycling_spills_follow_the_distinct_source_budgets() {
    use sop_world::models::furniture_solids::Family::*;
    for f in [Glass,ClearGlass] {
        let mut n=0;
        for (v,landing,count) in [(4.,false,0),(6.,false,60),(4.,true,0),(5.,true,30),(40.,true,120),(8.,true,0)]{
            assert_eq!(recycling_spill(f,&mut n,v,landing),count);
        }
    }
    for f in [Paper,Plastic,Cartons,Metal] {
        let mut n=0;
        assert_eq!(recycling_spill(f,&mut n,4.,false),0);
        assert_eq!(recycling_spill(f,&mut n,3.,true),23);
        assert_eq!(recycling_spill(f,&mut n,8.,true),0);
        assert_eq!(recycling_spill(f,&mut 0,7.,false),8);
    }
    assert_eq!(recycling_spill(Cabinet,&mut 0,7.,false),0);
}
#[test]
fn bin_spill_budget_obeys_detachment_landing_thresholds_and_caps() {
    let mut n=0;
    assert_eq!(spill_count(&mut n,4.,false),0);
    assert_eq!(spill_count(&mut n,9.,false),9);
    assert_eq!(spill_count(&mut n,2.5,true),0);
    assert_eq!(spill_count(&mut n,4.,true),26);
    assert_eq!(spill_count(&mut n,17.,true),0);
    assert_eq!(spill_count(&mut 0,50.,true),120);
}
impl Effects {
    pub(super) fn furniture_landing(&mut self,backend:&super::Backend,prop:&mut Prop,hit:Solved,sequence:u64)->Result<(),Error>{
        if !(prop.is_bench()||matches!(prop.source,super::PropSource::Bin(_)))||!prop.detached||hit.closing<=2.5||prop.heard_step.is_some_and(|s|(sequence-s)as f64*super::DT<=0.25){return Ok(())}
        prop.heard_step=Some(sequence);
        let mass=prop.mass();
        let heard=super::loose_effects::heard(hit.closing,mass);
        let centre=backend.world.bodies[prop.body.body].translation();
        let receipt=Receipt{effect_at:[centre.x,-centre.z],furniture:prop.furniture_family(),body:None,row:prop.row.ok_or(Error::ForeignSource)?,home:prop.home,source_digest:prop.digest,rule:if prop.is_bench(){Rule::BenchLanding}else{Rule::BinLanding},spill:bin_spill(prop,hit.closing,true),first_fixed_response:false,point:hit.point.to_array(),normal:hit.normal.to_array(),impulse_to_prop:hit.impulse.to_array(),closing_speed:hit.closing,fixing_speed:None,damage:0.,dent_force:0.,heard,notice:(heard>=1.2).then_some(Notice{by_prop:true,speed:heard,mass})};
        let slot=self.len;
        if slot>=self.records.len(){return Err(Error::Limit);}
        self.len+=1;
        self.records[slot]=Some(receipt);self.total=self.total.checked_add(1).ok_or(Error::Limit)?;self.notices=self.notices.checked_add(u64::from(receipt.notice.is_some())).ok_or(Error::Limit)?;Ok(())
    }
    pub fn preflight(&self, car: &Car, count: usize, max_speed: f64) -> Result<(), Error> {
        if self.pending {
            return Err(Error::ForeignSource);
        }
        if count > self.records.len() / 3 * 2
            || self.total.checked_add(CAPACITY as u64).is_none()
            || self.notices.checked_add(CAPACITY as u64).is_none()
            || (car.four_wheel().is_some() && car
                .damage_state()
                .is_none_or(|d| d.version().checked_add(CAPACITY as u64 + 1).is_none()))
            || !max_speed.is_finite()
            || !car.damage.is_finite()
            || !(car.damage + max_speed * 0.35 * 0.5 * super::r2::impact_scale(car) * CAPACITY as f64).is_finite()
            || !(self.damage + max_speed * 0.35 * 0.5 * super::r2::impact_scale(car) * CAPACITY as f64).is_finite()
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
    pub fn begin(&mut self) {
        self.len = 0;
    }
    pub fn finish(&mut self) {
        self.pending = true;
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    #[allow(dead_code,reason="Existing lower-level Source contact qualification entry remains supported")]
    pub fn take(&mut self, epoch: u64, sequence: u64) -> Result<Batch, Error> {
        self.take_owned(epoch,sequence,None)
    }
    pub fn take_owned(&mut self,epoch:u64,sequence:u64,owned:Option<sop_core::city_identity::CityActorId>)->Result<Batch,Error>{
        if !self.pending {
            return Err(Error::ForeignSource);
        }
        self.pending = false;
        Ok(Batch {
            extra:Vec::new(),
            epoch,
            sequence,
            records: self.records[..self.len].into(),
            len: self.len,
            owned,
        })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"profile":"source_bin_rules_solved_cuboid_pairs","pending":self.pending,"contacts":self.total,"notices":self.notices,"damage":self.damage,"last":self.records[..self.len].iter().flatten().collect::<Vec<_>>(),"detached_policy":"source_against_notifications_once_per_pair","clock":"same_scene_fixed_steps","spill_notices":true})
    }
    /// At most one authenticated receipt per admitted prop per sole world step.
    #[allow(
        clippy::too_many_arguments,
        reason = "One bounded Scene pair and its two genuine presolve motion snapshots"
    )]
    #[allow(dead_code,reason="Existing lower-level Source contact qualification entry remains supported")]
    pub fn contact(
        &mut self,
        b: &mut Backend,
        prop: &mut Prop,
        car: &mut Car,
        chassis: Body,
        am: Motion,
        bm: Motion,
        sequence: u64,
    ) -> Result<
        (
            Option<sop_core::driving::motion::Impact>,
            Option<super::Knock>,
        ),
        Error,
    > {
        self.contact_owned(b,prop,None,car,chassis,am,bm,sequence)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn contact_owned(&mut self,b:&mut Backend,prop:&mut Prop,
        source:Option<sop_core::city_identity::CityActorId>,car:&mut Car,chassis:Body,
        am:Motion,bm:Motion,sequence:u64,
    )->Result<(Option<sop_core::driving::motion::Impact>,Option<super::Knock>),Error>{
        let Some(applied)=apply_contact(b,prop,source,car,chassis,am,bm,sequence)? else {return Ok((None,None));};
        let r=applied.receipt;
        *self.records.get_mut(self.len).ok_or(Error::Limit)?=Some(r);self.len+=1;self.total+=1;
        self.notices+=u64::from(r.notice.is_some());self.damage+=r.damage;
        Ok((applied.wall,applied.knock))
    }
}

pub(super) struct Applied { pub receipt:Receipt, pub wall:Option<sop_core::driving::motion::Impact>, pub knock:Option<super::Knock> }
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_contact(b:&mut Backend,prop:&mut Prop,source:Option<sop_core::city_identity::CityActorId>,car:&mut Car,chassis:Body,am:Motion,bm:Motion,sequence:u64)->Result<Option<Applied>,Error>{
        let row=prop.row.ok_or(Error::ForeignSource)?;
        let Some(hit) = furniture_hit(solved(b, chassis, prop.body, am, bm)?, prop, source) else {
            return Ok(None);
        };
        let fallback = !prop.detached && hit.closing>prop.tough();
        let fixing = prop.pending_fixing.filter(|_|prop.pending_fixing_by==source).map(|p|p.0)
            .or_else(|| fallback.then_some(hit.closing));
        let (rule, damage, dent_force, heard, notice) = if let Some(speed) = fixing {
            if fallback {
                b.detach(prop.body);
                b.car_spin(prop,speed)?;
                prop.detached = true;
            }
            prop.pending_fixing = None;
            prop.heard_step = Some(sequence);
            let heard = speed * (prop.mass() / 300.).sqrt().clamp(0.3, 1.);
            (
                Rule::Detachment,
                speed * prop.give() * 0.5 * super::r2::impact_scale(car),
                speed * prop.give(),
                heard,
                (heard >= 1.2).then_some(Notice {
                    by_prop: false,
                    speed: heard,
                    mass: car.mass(),
                }),
            )
        } else if prop.detached {
            let heard = hit.closing * (prop.mass() / 300.).sqrt().clamp(0.3, 1.);
            let allowed = hit.closing > 1.5
                && prop
                    .heard_step
                    .is_none_or(|n| (sequence - n) as f64 * super::DT > 0.25);
            if allowed {
                prop.heard_step = Some(sequence);
            }
            (
                Rule::DetachedBody,
                0.,
                if hit.closing > 3. {
                    hit.closing * (prop.mass() / 150.).sqrt().clamp(0.3, 1.)
                } else {
                    0.
                },
                heard,
                (allowed && heard >= 1.2).then_some(Notice {
                    by_prop: true,
                    speed: heard,
                    mass: prop.mass(),
                }),
            )
        } else {
            (Rule::StandingWall, 0., 0., 0., None)
        };
        let rule=if prop.is_bench(){match rule{Rule::Detachment=>Rule::BenchDetachment,Rule::DetachedBody=>Rule::BenchDetachedBody,Rule::StandingWall=>Rule::BenchStandingWall,_=>unreachable!()}}else{rule};
        let standing=rule.standing();
        if damage > 0. {
            car.damage += damage;
        }
        if dent_force > 0. {
            car.knock_dent(
                hit.point.x,
                -hit.point.z,
                dent_force,
                if fixing.is_some() {
                    None
                } else {
                    Some([-hit.normal.x, hit.normal.z])
                },
            )
            .map_err(|_| Error::Invalid)?;
        }
        let r = Receipt {
            furniture: prop.furniture_family(),
            body:source,
            row,
            home: prop.home,
            source_digest: prop.digest,
            rule,
            first_fixed_response: fallback,
            spill: fixing.map_or(0,|v|bin_spill(prop,v,false)),
            effect_at: [hit.point.x,-hit.point.z],
            point: hit.point.to_array(),
            normal: hit.normal.to_array(),
            impulse_to_prop: hit.impulse.to_array(),
            closing_speed: hit.closing,
            fixing_speed: fixing,
            damage,
            dent_force,
            heard,
            notice,
        };
        Ok(Some(Applied { receipt: r, wall:
            (standing && hit.closing > 1.2).then_some(sop_core::driving::motion::Impact {
                speed: hit.closing,
                kind: sop_core::driving::motion::ImpactKind::Wall,
                x: hit.point.x,
                y: -hit.point.z,
                mass: car.mass(),
            }),
            knock: fallback.then_some(super::Knock {
                row,
                speed: hit.closing,
                point: hit.point.to_array(),
                normal: hit.normal.to_array(),
            }),
        }))
}


/// Synthetic receiver-only fixture. No World/source/physical contact claim.
#[cfg(test)]
#[allow(dead_code,reason="Canonical cfg(test) fixture consumed by Native audio carriers; shared CPU crate does not host audio")]
pub(crate) fn audio_fixture(epoch: u64, sequence: u64, by_prop: bool) -> Batch {
    let mut records = vec![None; 1].into_boxed_slice();
    records[0] = Some(Receipt {
        furniture: None,
        body:None,
        row: 905,
        home: sop_world::streaming::TileId(2, 1),
        source_digest: [7; 32],
        rule: if by_prop {
            Rule::DetachedBody
        } else {
            Rule::Detachment
        },
        first_fixed_response: false,
        spill: 0,
        effect_at: [80., -206.],
        point: [80., 12., 206.],
        normal: [1., 0., 0.],
        impulse_to_prop: [150., 0., 0.],
        closing_speed: 6.,
        fixing_speed: (!by_prop).then_some(6.),
        damage: 0.,
        dent_force: 0.,
        heard: 1.8,
        notice: Some(Notice {
            by_prop,
            speed: 1.8,
            mass: if by_prop { bins::MASS } else { 1100. },
        }),
    });
    Batch {
        extra:Vec::new(),
        epoch,
        sequence,
        records,
        len: 1,
        owned:None,
    }
}
#[cfg(test)]
#[allow(dead_code,reason="Canonical cfg(test) fixture consumed by Native audio carriers; shared CPU crate does not host audio")]
pub(crate) fn owned_audio_fixture(epoch:u64,sequence:u64,id:sop_core::city_identity::CityActorId)->Batch{
    let mut batch=audio_fixture(epoch,sequence,false);batch.owned=Some(id);
    let r=batch.records[0].as_mut().unwrap();r.body=Some(id);r.notice.as_mut().unwrap().mass=2200.;batch
}
#[cfg(test)]
#[allow(dead_code,reason="Canonical cfg(test) fixture consumed by Native audio carriers; shared CPU crate does not host audio")]
pub(crate) fn bench_landing_audio_fixture(epoch:u64,sequence:u64)->Batch{
    let mut batch=audio_fixture(epoch,sequence,true);let r=batch.records[0].as_mut().unwrap();r.row=899;r.rule=Rule::BenchLanding;r.furniture=Some(sop_world::models::furniture_solids::Family::Bench);r.notice.as_mut().unwrap().mass=super::benches::MASS;batch
}

/// Genuine Source row/model/rules, explicit primitive contact setup. This
/// exercises notifications/first fixed response, not Prague road traversal.
#[cfg(test)]
pub(super) fn exercise_pair_fixture(
    assets: &std::sync::Arc<bins::Assets>,
    receipt: &std::sync::Arc<sop_world::native_bins::Receipt>,
) {
    use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder, RigidBodyType};
    let mut b = Backend::new();
    b.world.gravity = Vector::ZERO;
    let mut car = Car::new(0., 0., 0.);
    let d = car.dimensions();
    let half = assets.half();
    let (body, collider) = b.world.insert(
        RigidBodyBuilder::dynamic().linvel(Vector::new(6., 0., 0.)),
        ColliderBuilder::cuboid(d.length / 2., d.height / 2., d.width / 2.).mass(car.mass()),
    );
    let chassis = Body { body, collider };
    let pb = b.insert_bin(
        half,
        [d.length / 2. + half[0] + 0.04, 0., 0.],
        [0., 0., 0., 1.],
    );
    let mut prop = Prop {
        row: Some(905),
        home: receipt.tile(),
        digest: receipt.source_digest(),
        body: pb,
        detached: false,
        heard_step: None,
        spills: 0, spill_level: None,
        pending_fixing: None,
        pending_fixing_by:None,
        source: super::PropSource::Bin(sop_world::native_bins::RigidSource::from_receipt(receipt, 905).unwrap()),
    };
    let mut effects = Effects::default();
    let mut sequence = 0;
    let mut tick = |b: &mut Backend, prop: &mut Prop, car: &mut Car, effects: &mut Effects| {
        sequence += 1;
        let am = Motion::sample(b, chassis).unwrap();
        let bm = Motion::sample(b, pb).unwrap();
        effects
            .preflight(car, 1, am.bound(8.) + bm.bound(8.))
            .unwrap();
        effects.begin();
        b.step();
        car.x = b.world.bodies[body].translation().x;
        car.y = -b.world.bodies[body].translation().z;
        let outcome = effects
            .contact(b, prop, car, chassis, am, bm, sequence)
            .unwrap();
        effects.finish();
        let batch = effects.take(1, sequence).unwrap();
        assert!(effects.take(1, sequence).is_err());
        (outcome, batch)
    };
    let mut first = None;
    for _ in 0..20 {
        let (_, batch) = tick(&mut b, &mut prop, &mut car, &mut effects);
        for r in batch.records() {
            if matches!(r.rule, Rule::Detachment) {
                first = Some(*r);
            }
        }
        if first.is_some() {
            break;
        }
    }
    let first = first.expect("real fixed pair never solved");
    assert!(first.first_fixed_response && prop.detached);
    assert_eq!((first.spill,prop.spills),(7,1));
    assert_eq!(b.world.bodies[pb.body].body_type(), RigidBodyType::Dynamic);
    assert!(first.impulse_to_prop.iter().map(|v| v * v).sum::<f64>() > 0.);
    assert!((first.damage - 6. * bins::GIVE * 0.5 * 0.85).abs() < 1e-10);
    assert!(!first.notice.unwrap().by_prop);
    assert_eq!(
        car.damage_state().unwrap().version(),
        0,
        "ordinary fixing force is below Source dent threshold"
    );
    let initial_damage = car.damage;
    b.world.bodies[pb.body].set_linvel(Vector::new(-10., 0., 0.), true);
    let mut incoming = None;
    for _ in 0..10 {
        let (_, batch) = tick(&mut b, &mut prop, &mut car, &mut effects);
        for r in batch.records() {
            if matches!(r.rule, Rule::DetachedBody) && r.dent_force > 3. {
                incoming = Some(*r);
            }
        }
        if incoming.is_some() {
            break;
        }
    }
    let incoming = incoming.expect("genuine incoming moving-bin pair absent");
    assert!(
        incoming.notice.is_none(),
        "same actual prop cooldown must suppress immediate audio"
    );
    assert_eq!(incoming.damage, 0.);
    assert_eq!(car.damage, initial_damage);
    assert!(
        car.damage_state().unwrap().version() > 0
            && !car.damage_state().unwrap().blows().is_empty()
    );
    for _ in 0..17 {
        tick(&mut b, &mut prop, &mut car, &mut effects);
    }
    b.world.bodies[pb.body].set_linvel(Vector::new(-12., 0., 0.), true);
    let mut heard = None;
    for _ in 0..60 {
        let (_, batch) = tick(&mut b, &mut prop, &mut car, &mut effects);
        for r in batch.records() {
            if matches!(r.rule, Rule::DetachedBody) && r.notice.is_some() {
                heard = Some(*r);
            }
        }
        if heard.is_some() {
            break;
        }
    }
    let heard = heard.expect("actual incoming contact after ordinary fixed cooldown absent");
    assert!(heard.notice.unwrap().by_prop);
    assert_eq!(heard.notice.unwrap().mass, bins::MASS);
    assert_eq!(
        car.damage, initial_damage,
        "detached Source against does not invent scalar damage"
    );

    // A broad barrier catches one side of the bumper as the other
    // releases a bin. Rapier resolves the barrier first on this fixture.
    let mut b = Backend::new();
    b.world.gravity = Vector::ZERO;
    let mut car = Car::new(0., 0., 0.);
    let front = d.length / 2.;
    let (body, collider) = b.world.insert(
        RigidBodyBuilder::dynamic().linvel(Vector::new(6., 0., 0.)),
        ColliderBuilder::cuboid(front, d.height / 2., d.width / 2.).mass(car.mass()),
    );
    let chassis = Body { body, collider };
    let _barrier = b.world.insert(
        RigidBodyBuilder::fixed().translation(Vector::new(front + 0.499, 0., -0.75)),
        ColliderBuilder::cuboid(0.5, 1., 1.).restitution(0.8),
    );
    let bin = b.insert_bin(half, [front + half[0] - 0.001, 0., 0.3 + half[2]], [0., 0., 0., 1.]);
    let witness = b.standing_contact(chassis, bin).unwrap().unwrap();
    let am = Motion::sample(&b, chassis).unwrap();
    let speed = am.velocity.dot(Vector::from_array(witness.normal));
    assert!(speed > prop.tough());
    let mut prop = Prop {
        body: bin, detached: true, spills: 0, spill_level: None,
        heard_step: Some(1), pending_fixing: Some((speed, witness)),
        ..prop
    };
    b.detach(bin);
    b.car_spin(&prop, speed).unwrap();
    let bm = Motion::sample(&b, bin).unwrap();
    b.step();
    assert!(b.world.bodies[body].linvel().x < 0.);
    assert!(solved(&b, chassis, bin, am, bm).unwrap().is_none());
    let budget = sop_core::network::GraphBudget::new(Default::default());
    let ids = sop_core::city_identity::CityIds::new(&budget, 1).unwrap();
    let other = ids.allocate().unwrap();
    assert!(furniture_hit(None, &prop, Some(other.id())).is_none());
    let effect = apply_contact(&mut b, &mut prop, None, &mut car, chassis, am, bm, 1)
        .unwrap().expect("broken fixing belongs to this tick");
    let r = effect.receipt;
    assert!(r.rule.detachment() && r.notice.is_some() && !r.first_fixed_response);
    assert_eq!((r.point, r.normal), (witness.point, witness.normal));
    assert_eq!(r.impulse_to_prop, [0.; 3]);
    assert_eq!(r.spill, 7);
    assert!(r.damage > 0. && prop.pending_fixing.is_none());
    assert!(apply_contact(&mut b, &mut prop, None, &mut car, chassis, am, bm, 1).unwrap().is_none());
}

impl super::Scene {
    /// Transfer the exact falling pieces once. Retain the original family
    /// queues for contact and detachment sounds, and for standalone callers.
    pub fn take_ordered_prop_impacts(&mut self, epoch:u64)->Result<Batch,Error> {
        use super::PropSource;
        let mut batch=self.take_r2_prop_impacts(epoch)?;
        let r=self.r2.as_ref().ok_or(Error::ForeignSource)?;
        let order=r.loose.release_order();
        let count=self.board_events.records().filter(|k|k.landing).count()
            +self.sign_events.records().filter(|k|k.kind==super::sign_posts::Kind::Landing).count()
            +self.lamp_events.records().filter(|k|k.kind==super::lamp_posts::Kind::Landing).count()
            +self.pole_events.records().filter(|k|k.kind==super::wire_poles::Kind::Landing).count();
        if count==0 {return Ok(batch);}
        if count>EXTRA_LIMIT || count>self.props.len(){return Err(Error::Limit);}
        batch.extra.try_reserve_exact(count).map_err(|_|Error::Limit)?;
        if batch.extra.capacity()>count {return Err(Error::Limit);}
        let mut ordinary=batch.records[..batch.len].iter().flatten().filter(|k| k.rule.landing()).peekable();
        let mut index=0;
        for i in order {
            let p=&self.props[i];
            if p.heard_step!=Some(self.steps){continue;}
            let hit=match &p.source {
                PropSource::Board(..)=>self.board_events.take_landing(p).map(|hit| {
                    let source=Falling::Board(hit.source().ok_or(Error::ForeignSource)?);
                    Ok::<_,Error>(ExtraLanding{source,point:hit.point,speed:hit.speed,mass:hit.mass})
                }).transpose()?,
                PropSource::Lamp(..)=>self.lamp_events.take_landing(p).map(|hit| {
                    let source=Falling::Lamp(hit.source().ok_or(Error::ForeignSource)?);
                    Ok::<_,Error>(ExtraLanding{source,point:hit.point,speed:hit.speed,mass:hit.mass})
                }).transpose()?,
                PropSource::Sign(..)=>self.sign_events.take_landing(p).map(|hit| {
                    let source=Falling::Sign(hit.source().ok_or(Error::ForeignSource)?);
                    Ok::<_,Error>(ExtraLanding{source,point:hit.point,speed:hit.speed,mass:hit.mass})
                }).transpose()?,
                PropSource::Pole(..)=>self.pole_events.take_landing(p).map(|hit| {
                    let source=Falling::Wire(hit.source().ok_or(Error::ForeignSource)?);
                    Ok::<_,Error>(ExtraLanding{source,point:hit.point,speed:hit.speed,mass:hit.mass})
                }).transpose()?,
                PropSource::Bin(..)|PropSource::Bench(..)=>{
                    if ordinary.peek().is_some_and(|k|Some(k.row)==p.row && k.home==p.home && k.source_digest==p.digest) {
                        ordinary.next();
                        index+=1;
                    }
                    None
                }
            };
            if let Some(hit)=hit {batch.extra.push((index,hit));}
        }
        if ordinary.next().is_some() || batch.extra.len()!=count {return Err(Error::ForeignSource);}
        Ok(batch)
    }
}
