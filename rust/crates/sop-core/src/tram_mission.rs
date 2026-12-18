//! jobs.ts Tram shift / missions.ts serve. Read-only actual service observations;
//! no tram, passenger, clock, boarding or money authority lives here.
use crate::taxi_mission::{Error, Place};
use std::sync::Arc;
pub const STOPS:u8=5;
pub const LIMIT:f64=240.;
pub const MAX_NAME:usize=4096; // Existing authenticated tram-service text bound.
pub const BRIEFING:[&str;2]=[
    "That tram has passengers and a timetable, whoever is driving it.",
    "Stop at every stop, open the doors, wait for people to get on and off. 5 stops and we’ll call it a shift.",
];
#[derive(Clone,Copy)]
pub struct Stop<'a>{pub key:u32,pub name:&'a str,pub point:[f64;2]}
/// Native creates this only from the same currently driven real TramId. The
/// borrowed scope/labels keep that immutable service owner live for the call.
#[derive(Clone,Copy)]
pub struct Observation<'a>{pub epoch:u64,pub scope:&'a Arc<()>,pub vehicle:crate::trams::TramId,pub point:[f64;2],pub doors:bool,pub at:Option<u32>,pub next:Option<Stop<'a>>,pub on:usize,pub off:usize}
impl Observation<'_>{
    pub fn validate(&self)->Result<(),Error>{
        if self.epoch==0||self.point.iter().any(|v|!v.is_finite()||v.abs()>1e7)||self.next.is_some_and(|s|s.name.len()>MAX_NAME||s.name.chars().any(char::is_control)||s.point.iter().any(|v|!v.is_finite()||v.abs()>1e7))||self.on.checked_add(self.off).is_none(){return Err(Error::Invalid("actual tram mission observation"));}Ok(())
    }
}
#[derive(Debug)]
pub struct Serve{scope:Option<Arc<()>>,pub served:u8,pub open:Option<u32>,last:Option<u32>,next_key:Option<u32>,next:Place}
#[derive(Clone,Copy)]
pub struct Tick{pub closed:bool,pub pay:f64,pub done:bool}
impl Serve{
    pub fn new(observation:Observation<'_>)->Result<Self,Error>{
        Self::for_launch(Some(observation))
    }
    // A direct mission launch can precede takeover. Bind to the first
    // validated service observation, never to a fabricated cab or stop.
    pub(crate) fn for_launch(observation:Option<Observation<'_>>)->Result<Self,Error>{
        let mut name=String::new();name.try_reserve_exact(MAX_NAME).map_err(|_|Error::Limit("tram job label"))?;
        let mut out=Self{scope:None,served:0,open:None,last:None,next_key:None,next:Place{name,x:0.,y:0.}};
        out.observe(observation)?;Ok(out)
    }
    pub fn bound(&self) -> bool { self.scope.is_some() }
    pub fn retained_bytes(&self)->usize{self.next.name.capacity()+16}
    pub fn target(&self)->Option<&Place>{self.next_key.filter(|key|Some(*key)!=self.last).map(|_|&self.next)}
    fn observe(&mut self,observation:Option<Observation<'_>>)->Result<(),Error>{
        if let Some(t)=observation{
            t.validate()?;
            let scope = self.scope.get_or_insert_with(|| t.scope.clone());
            if !Arc::ptr_eq(scope,t.scope){return Err(Error::Invalid("foreign tram service scope"));}
            if let Some(next)=t.next{self.next_key=Some(next.key);self.next.name.clear();self.next.name.push_str(next.name);[self.next.x,self.next.y]=next.point;return Ok(());}
        }
        self.next_key=None;self.next.name.clear();Ok(())
    }
    pub fn tick(&mut self,observation:Option<Observation<'_>>)->Result<Tick,Error>{
        self.observe(observation)?;
        let mut out=Tick{closed:false,pay:0.,done:false};
        let Some(t)=observation else{return Ok(out);};
        if t.doors&&self.open.is_none(){self.open=t.at;}
        if !t.doors&&let Some(open)=self.open.take()&&Some(open)!=self.last{
                let heads=t.on.checked_add(t.off).ok_or(Error::Invalid("tram passenger count"))?;
                out.pay=60.+6.*heads as f64;
                if !out.pay.is_finite(){return Err(Error::Invalid("tram stop pay"));}
                self.served+=1;self.last=Some(open);out.closed=true;
        }
        out.done=self.served>=STOPS;Ok(out)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn genuine_door_edges_pay_each_named_stop_once_and_keep_service_scope(){
        let scope=Arc::new(());let mut t=Observation{epoch:2,scope:&scope,vehicle:crate::trams::TramId(1),point:[1.,2.],doors:false,at:None,next:None,on:0,off:0};
        let mut s=Serve::new(t).unwrap();let capacity=s.next.name.capacity();let mut paid=0.;
        for key in 0..5{t.at=Some(key);t.on=3;t.off=2;t.doors=true;assert!(!s.tick(Some(t)).unwrap().closed);t.doors=false;let r=s.tick(Some(t)).unwrap();assert!(r.closed);paid+=r.pay;assert_eq!(r.done,key==4);t.doors=true;s.tick(Some(t)).unwrap();t.doors=false;assert!(!s.tick(Some(t)).unwrap().closed);}
        assert_eq!(paid,450.);assert_eq!(s.served,5);assert_eq!(s.next.name.capacity(),capacity);
        let foreign=Arc::new(());t.scope=&foreign;assert!(s.tick(Some(t)).is_err());
    }
}
