//! Source main.ts loose maintenance. One call is one admitted CityLife round,
//! never dt or a renderer frame. Hosts retain the same life receipt on holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing(u8);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal { Far, Towed }
/// Actual loose membership and camera-radius policy are supplied by the SAME
/// Source host. A parked-origin flag is not a live tile association.
#[derive(Clone, Copy)]
pub struct Observation {
    pub tile_linked: bool,
    pub distance: f64,
    pub two: bool,
    pub shared: bool,
    pub in_car: bool,
    pub speed: f64,
    pub damage: f64,
    pub offscreen: bool,
}
impl Observation {
    pub fn car(car:&sop_core::driving::Car,tile_linked:bool,at:[f64;2],in_car:bool,offscreen:bool)->Self{
        Self{tile_linked,distance:(car.x-at[0]).hypot(car.y-at[1]),two:car.two_wheel().is_some(),shared:car.share.is_some(),in_car,speed:car.speed(),damage:car.damage,offscreen}
    }
}
impl Standing {
    pub fn seconds(self)->f64{f64::from(self.0)*0.5}
    /// Source adds exactly .5 and tests >60, hence the 121st eligible round.
    /// The far branch precedes two/shared exclusions in the original loop.
    pub fn round(&mut self, car: Observation) -> Option<Removal> {
        if !car.tile_linked && car.distance > 600. { return Some(Removal::Far); }
        if car.two || car.shared || car.in_car || car.speed > 0.5
            || !(car.damage > 0. || !car.tile_linked)
            || car.distance < 40. || !car.offscreen {
            self.0 = 0;
            return None;
        }
        self.0 = self.0.saturating_add(1);
        (self.0 > 120).then_some(Removal::Towed)
    }
}

impl super::NativeMotion {
    /// Existing accepted Source sequence, independent of a reset Scene counter.
    /// Do not commit this receipt until every selected owner has been retired;
    /// a subsequent scatter hold then cannot add another half second.
    pub fn source_loose_life_ready(&self, sequence:u64)->Result<bool,super::Error>{
        if self.fatal.is_some() || self.advanced || self.standing_pending || self.car_cursor.is_some()
            || self.standing_cursor.is_some() || self.tram_cursor.is_some()
            || self.loose_life_sequence.is_some_and(|old|sequence<old) {
            return Err(super::Error::Sequence);
        }
        Ok(self.loose_life_sequence!=Some(sequence))
    }
    pub fn source_loose_life_complete(&mut self,sequence:u64)->Result<(),super::Error>{
        if !self.source_loose_life_ready(sequence)? { return Err(super::Error::Sequence); }
        self.loose_life_sequence=Some(sequence);Ok(())
    }
    pub fn source_loose_standing(&self,id:sop_core::city_identity::CityActorId)->Result<Standing,super::Error>{
        self.mission_retirement_ready(id)?;
        Ok(self.loose[self.index(id).ok_or(super::Error::MissingBody)?].standing)
    }
    pub fn set_source_loose_standing(&mut self,id:sop_core::city_identity::CityActorId,standing:Standing)->Result<(),super::Error>{
        self.mission_retirement_ready(id)?;
        let i=self.index(id).ok_or(super::Error::MissingBody)?;
        self.loose[i].standing=standing;Ok(())
    }
    pub fn source_loose_life_sequence(&self)->Option<u64>{self.loose_life_sequence}
    pub fn source_original_standing(&self)->Standing{self.original_standing}
    pub fn set_source_original_standing(&mut self,standing:Standing){self.original_standing=standing;}
}
#[cfg(test)]
mod tests {
    use super::*;
    fn car() -> Observation { Observation { tile_linked:false,distance:100.,two:false,shared:false,in_car:false,speed:0.,damage:0.,offscreen:true } }
    #[test]
    fn source_minute_is_strict_and_a_visible_round_resets_it() {
        let mut standing=Standing::default();
        for _ in 0..120 { assert_eq!(standing.round(car()),None); }
        assert_eq!(standing.round(car()),Some(Removal::Towed));
        let mut visible=car();visible.offscreen=false;
        assert_eq!(standing.round(visible),None);
        for _ in 0..120 { assert_eq!(standing.round(car()),None); }
        assert_eq!(standing.round(car()),Some(Removal::Towed));
    }
    #[test]
    fn far_removal_precedes_cycle_share_and_strict_boundary_exclusions() {
        let mut standing=Standing::default();let mut c=car();
        c.distance=600.;c.two=true;c.shared=true;c.in_car=true;c.speed=20.;
        assert_eq!(standing.round(c),None);
        let mut c=car();c.distance=600.0001;c.two=true;c.shared=true;c.in_car=true;c.speed=20.;
        assert_eq!(standing.round(c),Some(Removal::Far));
        let mut c=car();c.tile_linked=true;c.distance=601.;
        for _ in 0..125 { assert_eq!(standing.round(c),None); }
        c.damage=1.;
        for _ in 0..120 { assert_eq!(standing.round(c),None); }
        assert_eq!(standing.round(c),Some(Removal::Towed));
    }
    #[test]
    fn a_retained_population_receipt_does_not_repeat_the_loose_half_second() {
        let graph=sop_core::network::DriveGraph::default();
        let mut motion=super::super::NativeMotion::with_graph(super::super::Limits{loose:2,slots:2,candidates:8,pairs:16,events:32},graph.budget()).unwrap();
        for sequence in [7,7,7,8,8] {
            if motion.source_loose_life_ready(sequence).unwrap(){
                let mut standing=motion.source_original_standing();assert_eq!(standing.round(car()),None);
                motion.set_source_original_standing(standing);
                motion.source_loose_life_complete(sequence).unwrap();
            }
        }
        assert_eq!(motion.source_original_standing().seconds(),1.);
        assert_eq!(motion.source_loose_life_sequence(),Some(8));
        assert_eq!(motion.source_loose_life_ready(7),Err(super::super::Error::Sequence));
    }
    #[test]
    fn forty_metres_and_half_metre_per_second_are_inclusive() {
        let mut standing=Standing::default();
        for _ in 0..120 { let mut c=car();c.distance=40.;c.speed=0.5;assert_eq!(standing.round(c),None); }
        let mut c=car();c.distance=40.;c.speed=0.5;
        assert_eq!(standing.round(c),Some(Removal::Towed));
    }
}
