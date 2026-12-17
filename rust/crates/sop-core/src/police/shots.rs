//! Source police.ts shot choice/geometry. Caller supplies genuine current
//! muzzle/target heights and certifies LOS before touching timers or RNG.
//! This owns no actor, body, health, event callback or second movement step.
use super::sample;
use crate::network::NetworkError;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GunDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}
impl GunDifficulty {
    pub fn as_str(self) -> &'static str {
        match self { Self::Easy => "easy", Self::Normal => "normal", Self::Hard => "hard" }
    }
    pub fn next(self) -> Self {
        match self { Self::Easy => Self::Normal, Self::Normal => Self::Hard, Self::Hard => Self::Easy }
    }
    pub fn from_source(value: Option<&str>) -> Self {
        match value {
            Some("easy") => Self::Easy,
            Some("hard") => Self::Hard,
            _ => Self::Normal,
        }
    }
    fn aim(self) -> f64 {
        match self {
            Self::Easy => 0.45,
            Self::Normal => 1.,
            Self::Hard => 1.35,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ShotFrame {
    /// Actual actor x/y before the0.6m muzzle offset; actual muzzle world z.
    pub from: [f64; 3],
    /// Actual target x/y and Source's car/foot aim-height world z.
    pub to: [f64; 3],
    pub speed: f64,
    pub stars: u8,
    pub armed_on_foot: bool,
    pub difficulty: GunDifficulty,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Shot {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub hit: bool,
}
/// Source police.ts chase window branch. The host supplies the same canonical
/// car muzzle/target heights and original same-level result, not a new ray body.
#[derive(Clone,Copy,Debug)]
pub struct CarShotFrame {
    pub shot:ShotFrame,
    pub dt:f64,
    pub crew:bool,
    pub hunting:bool,
    pub target_air:bool,
    pub same_level:bool,
    pub arresting:bool,
}
pub fn car_shot(
    reload:&mut Option<f64>,frame:CarShotFrame,
    clear:&mut impl FnMut()->Result<bool,NetworkError>,
    random:&mut impl FnMut()->f64,
)->Result<Option<Shot>,NetworkError>{
    if !frame.dt.is_finite()||!(0. ..=1.).contains(&frame.dt)||frame.shot.stars>5||reload.is_some_and(|t|!t.is_finite())||frame.shot.from.into_iter().chain(frame.shot.to).chain([frame.shot.speed]).any(|v|!v.is_finite())||frame.shot.speed<0.{
        return Err(NetworkError::Invalid("Source chase window shot frame"));
    }
    let next=reload.unwrap_or(1.)-frame.dt;
    let distance=(frame.shot.to[0]-frame.shot.from[0]).hypot(frame.shot.to[1]-frame.shot.from[1]);
    let eligible=frame.crew&&!frame.hunting&&frame.shot.stars>=4&&!frame.target_air&&frame.same_level&&distance<24.&&next<=0.;
    // Missing actual geometry holds before the timer commits or any RNG draw.
    let ready=eligible&&clear()?;
    *reload=Some(next);
    if !ready{return Ok(None);}
    *reload=Some(shot_pace(frame.shot.stars,random)?+1.);
    // Source resets pace before shoot(), whose first action is this guard.
    if frame.arresting{return Ok(None);}
    shot(frame.shot,random).map(Some)
}
pub const TRACERS: usize = 24;
#[derive(Clone, Copy, Debug)]
struct Trace { shot: Shot, length: f64, age: f64 }
impl Trace {
    fn active(self)->bool{ self.age<0.06 || self.age*160.-2.4<self.length }
}
#[derive(Default)]
pub struct Tracers { traces: [Option<Trace>;TRACERS], visible: usize, active: usize }
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TracePicture {
    pub head:[f64;3],pub heading:f64,pub streak:f64,
    pub muzzle:[f64;3],pub flash:f64,
}
impl Tracers {
    pub fn fire(&mut self, shot: Shot) -> Result<(),NetworkError> {
        if shot.from.into_iter().chain(shot.to).any(|v|!v.is_finite()) {
            return Err(NetworkError::Invalid("police tracer coordinates"));
        }
        self.retire();
        if self.visible==TRACERS { self.traces.copy_within(1..TRACERS,0);self.visible-=1; }
        let length=shot.from.into_iter().zip(shot.to).map(|(a,b)|(b-a).powi(2)).sum::<f64>().sqrt();
        self.traces[self.visible]=Some(Trace{shot,length:if length==0.{1.}else{length},age:0.});
        self.visible+=1;
        self.active=self.visible;
        Ok(())
    }
    // guns.ts writes instances BEFORE filtering expired shots. Keep that
    // last short streak through redraws, then reuse its slot on the next
    // fire/update. No second instance array or change to the 24-shot cap.
    fn retire(&mut self){
        if self.visible==self.active{return}
        let mut next=0;
        for i in 0..self.visible{
            let t=self.traces[i].unwrap();
            if t.active(){self.traces[next]=Some(t);next+=1;}
        }
        self.traces[next..self.visible].fill(None);
        self.visible=next;
    }
    pub fn update(&mut self,dt:f64)->Result<(),NetworkError>{
        if !(0. ..=0.25).contains(&dt){return Err(NetworkError::Invalid("police tracer frame"));}
        self.retire();
        self.active=0;
        for t in self.traces[..self.visible].iter_mut().flatten(){
            t.age+=dt;
            self.active+=usize::from(t.active());
        }
        Ok(())
    }
    pub fn pictures(&self)->impl Iterator<Item=TracePicture>+'_ {
        self.traces[..self.visible].iter().map(|t|{
            let t=t.unwrap();let head=t.length.min(t.age*160.);let tail=(head-2.4).max(0.);
            let share=head/t.length;
            TracePicture{head:std::array::from_fn(|i|t.shot.from[i]+(t.shot.to[i]-t.shot.from[i])*share),
                heading:(t.shot.to[1]-t.shot.from[1]).atan2(t.shot.to[0]-t.shot.from[0]),streak:head-tail,
                muzzle:t.shot.from,flash:if t.age<0.06{1.-t.age/0.06}else{0.}}
        })
    }
    pub fn len(&self)->usize{self.active}
    pub fn is_empty(&self)->bool{self.active==0}
}
pub fn shot(frame: ShotFrame, random: &mut impl FnMut() -> f64) -> Result<Shot, NetworkError> {
    if !(2..=5).contains(&frame.stars)
        || frame
            .from
            .into_iter()
            .chain(frame.to)
            .chain([frame.speed])
            .any(|v| !v.is_finite())
        || frame.speed < 0.
        || frame.from[..2]
            .iter()
            .chain(&frame.to[..2])
            .any(|v| v.abs() > 1e7)
    {
        return Err(NetworkError::Invalid("actual police shot inputs"));
    }
    let dx = frame.to[0] - frame.from[0];
    let dy = frame.to[1] - frame.from[1];
    let distance = dx.hypot(dy);
    let distance = if distance == 0. { 1. } else { distance };
    let direction = [dx / distance, dy / distance];
    let aim = frame.difficulty.aim();
    let sure = if frame.armed_on_foot { 0.2 } else { 0. };
    let odds = ((0.5 + sure + 0.07 * (f64::from(frame.stars) - 3.) - distance / 60. - frame.speed * 0.03)
        * aim)
        .clamp(0.08 * aim, 0.9);
    let hit = sample(random)? < odds;
    let from = [
        frame.from[0] + direction[0] * 0.6,
        frame.from[1] + direction[1] * 0.6,
        frame.from[2],
    ];
    let to = if hit {
        frame.to
    } else {
        // Observable Source order: hit draw, angle, distance, height. A hit
        // must never consume any of the three miss-only draws.
        let angle = direction[1].atan2(direction[0]) + (sample(random)? - 0.5) * 0.3;
        let far = distance + 4. + sample(random)? * 8.;
        [
            frame.from[0] + angle.cos() * far,
            frame.from[1] + angle.sin() * far,
            frame.to[2] - sample(random)?,
        ]
    };
    Ok(Shot { from, to, hit })
}
pub fn shot_pace(stars: u8, random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    if !(2..=5).contains(&stars) {
        return Err(NetworkError::Invalid("actual armed police tier"));
    }
    Ok((if stars >= 5 {
        0.5
    } else if stars >= 4 {
        0.7
    } else {
        0.9
    }) + sample(random)? * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> ShotFrame {
        ShotFrame {
            from: [10., 20., 4.3],
            to: [22., 20., 4.1],
            speed: 0.,
            stars: 3,
            armed_on_foot: false,
            difficulty: GunDifficulty::Normal,
        }
    }
    #[test]
    fn armed_foot_target_adds_accuracy_even_at_two_stars() {
        let target = ShotFrame { stars: 2, armed_on_foot: true, ..frame() };
        assert!(shot(target, &mut || 0.4).unwrap().hit);
        assert!(!shot(frame(), &mut || 0.4).unwrap().hit);
    }
    #[test]
    fn car_window_shots_keep_source_timer_level_range_and_draw_order(){
        let input=CarShotFrame{shot:ShotFrame{stars:4,..frame()},dt:1.,crew:true,hunting:false,target_air:false,same_level:true,arresting:false};
        let mut timer=None;let mut draws=0;
        let result=car_shot(&mut timer,input,&mut||Ok(true),&mut||{draws+=1;0.}).unwrap().unwrap();
        assert!(result.hit);assert_eq!(draws,2);assert_eq!(timer,Some(1.7));
        let mut timer=Some(0.);let mut draws=0;
        assert!(car_shot(&mut timer,input,&mut||Err(NetworkError::Invalid("actual missing window sight")),&mut||{draws+=1;0.}).is_err());
        assert_eq!(timer,Some(0.));assert_eq!(draws,0);
        for changed in [CarShotFrame{crew:false,..input},CarShotFrame{hunting:true,..input},CarShotFrame{same_level:false,..input},CarShotFrame{target_air:true,..input},CarShotFrame{shot:ShotFrame{stars:3,..input.shot},..input}]{
            let mut timer=None;let mut draws=0;
            assert!(car_shot(&mut timer,changed,&mut||panic!("Source short-circuit must not query sight"),&mut||{draws+=1;0.}).unwrap().is_none());
            assert_eq!(timer,Some(0.));assert_eq!(draws,0);
        }
        let mut timer=None;let mut draws=0;
        assert!(car_shot(&mut timer,CarShotFrame{arresting:true,..input},&mut||Ok(true),&mut||{draws+=1;0.}).unwrap().is_none());
        assert_eq!(draws,1);assert_eq!(timer,Some(1.7));
        let mut timer=None;let mut choices=[0.4,0.99,0.25,0.5,0.75].into_iter();
        assert!(!car_shot(&mut timer,input,&mut||Ok(true),&mut||choices.next().expect("only original shot draws")).unwrap().unwrap().hit);
        assert!(choices.next().is_none());
    }
    #[test]
    fn hit_and_miss_consume_only_their_actual_callback_draws() {
        let mut draws = 0;
        let hit = shot(frame(), &mut || {
            draws += 1;
            0.
        })
        .unwrap();
        assert!(hit.hit);
        assert_eq!(draws, 1);
        assert_eq!(hit.to, frame().to);
        assert_eq!(hit.from, [10.6, 20., 4.3]);
        let mut values = [0.99, 0.5, 0.25, 0.75].into_iter();
        let miss = shot(frame(), &mut || {
            values.next().expect("only actual Source draws")
        })
        .unwrap();
        assert!(!miss.hit);
        assert!(values.next().is_none());
        assert_eq!(miss.to[..2], [28., 20.]);
        assert!(miss.to[2] < frame().to[2]);
    }
    #[test]
    fn invalid_or_unarmed_inputs_do_not_consume_a_choice() {
        for frame in [
            ShotFrame {
                stars: 1,
                ..frame()
            },
            ShotFrame {
                speed: f64::NAN,
                ..frame()
            },
        ] {
            assert!(shot(frame, &mut || panic!("refusal must precede RNG")).is_err());
        }
        assert_eq!(
            GunDifficulty::from_source(Some("easy")),
            GunDifficulty::Easy
        );
        assert_eq!(
            GunDifficulty::from_source(Some("foreign")),
            GunDifficulty::Normal
        );
    }
    #[test]
    fn last_streak_is_drawn_before_expiry_and_never_occupies_a_new_shot_slot(){
        let mut traces=Tracers::default();
        let short=Shot{from:[0.;3],to:[1.,0.,0.],hit:false};
        traces.fire(short).unwrap();
        traces.update(0.04).unwrap();
        assert_eq!(traces.len(),1);
        traces.update(0.04).unwrap();
        assert!(traces.is_empty());
        assert_eq!(traces.pictures().next().unwrap().streak,1.);
        traces.fire(short).unwrap();
        assert_eq!(traces.pictures().count(),1);
        traces.update(0.08).unwrap();
        traces.update(0.).unwrap();
        assert_eq!(traces.pictures().count(),0);
    }
    #[test]
    fn source_visible_tracer_lifecycle_is_bounded_and_pause_does_not_advance_it(){
        let mut traces=Tracers::default();for n in 0..TRACERS+1{traces.fire(Shot{from:[n as f64,0.,1.3],to:[n as f64+10.,0.,1.1],hit:true}).unwrap();}
        assert_eq!(traces.len(),TRACERS);assert_eq!(traces.pictures().next().unwrap().muzzle,[1.,0.,1.3]);
        traces.update(0.).unwrap();assert_eq!(traces.pictures().next().unwrap().flash,1.);
        traces.update(1./60.).unwrap();let picture=traces.pictures().next().unwrap();assert!(picture.streak>0.&&picture.flash>0.);
        for _ in 0..6{traces.update(1./60.).unwrap();}assert!(traces.is_empty());
    }

}
