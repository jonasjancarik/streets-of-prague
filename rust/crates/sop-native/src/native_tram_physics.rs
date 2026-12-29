//! Collision-only snapshots of the real Source service, before Traffic.
//! Three logical sections are independent of visual section count/detail.
use super::*;
use anyhow::Context;
use crate::native_physics::actors::{Inputs,Key as ActorKey,Primitive,Snapshot,TramKey};
use sop_core::{play::Ground,support::Support,trams::{Kind,STEP,SECTION,TramId}};

#[derive(Clone,Copy)]
struct Profile{half:[f64;3],offset:[f64;3]}
#[derive(Clone)]
struct Retained{id:TramId,support:[Support;3],snapshots:[Snapshot;3]}
pub(super) struct Physics{
    profiles:[[Profile;3];5],
    retained:Vec<Retained>,
    staged:Vec<Retained>,
    pub needed:Vec<[f64;4]>,
    pub clock:Option<f64>,
    pub hold:Option<&'static str>,
    waiting_at:Option<(TramId,[f64;2])>,
    pub peak_trams:usize,
    _memory:GraphMemory,
}
fn kind(k:Kind)->usize{match k{Kind::T15=>0,Kind::T3=>1,Kind::T14=>2,Kind::Kt8=>3,Kind::T52=>4}}
impl Physics{
    pub fn new(models:&PreparedTrams,budget:&GraphBudget)->Result<Self>{
        ensure!(models.metadata.kinds.len()==5,"actual five tram model profiles");
        let empty=Profile{half:[0.;3],offset:[0.;3]};let mut profiles=[[empty;3];5];
        for(i,k)in models.metadata.kinds.iter().enumerate(){
            let mut bottom=f64::INFINITY;let mut roof=f64::NEG_INFINITY;
            for s in &k.sections{bottom=bottom.min(s.layout["bottom"].as_f64().context("actual tram body bottom")?);roof=roof.max(s.layout["roof"].as_f64().context("actual tram body roof")?);}
            ensure!([bottom,roof].into_iter().all(f64::is_finite)&&bottom>=0.&&roof>bottom&&roof<parking::ROOF_LIMIT,"actual tram body vertical profile");
            // Source has three collision sections even for the two-body T3.
            // Missing visual-middle correspondence uses that authentic kind's
            // enclosing body floor/roof, never pantograph draw bounds.
            profiles[i].fill(Profile{half:[SECTION/2.,(roof-bottom)/2.,parking::HALF_WIDTH],offset:[0.,(roof+bottom)/2.,0.]});
            let mut bands:[Option<(f64,f64)>;3]=[None;3];
            for s in &k.sections{
                let c=k.length/2.-s.front-s.length/2.;let part=(((c/STEP).round()as i32)+1).clamp(0,2)as usize;
                let b=s.layout["bottom"].as_f64().unwrap();let r=s.layout["roof"].as_f64().unwrap();
                let(old_b,old_r)=bands[part].unwrap_or((b,r));bands[part]=Some((old_b.min(b),old_r.max(r)));
            }
            for(part,band)in bands.into_iter().enumerate(){if let Some((b,r))=band{profiles[i][part]=Profile{half:[SECTION/2.,(r-b)/2.,parking::HALF_WIDTH],offset:[0.,(r+b)/2.,0.]};}}
        }
        let bytes=2*MAX_TRAMS*size_of::<Retained>()+3*MAX_TRAMS*size_of::<[f64;4]>();
        let memory=budget.reserve_memory(bytes)?;
        Ok(Self{profiles,retained:Vec::with_capacity(MAX_TRAMS),staged:Vec::with_capacity(MAX_TRAMS),needed:Vec::with_capacity(MAX_TRAMS*3),clock:None,hold:None,waiting_at:None,peak_trams:0,_memory:memory})
    }
    pub fn heap_bytes(&self)->usize{(self.retained.capacity()+self.staged.capacity())*size_of::<Retained>()+self.needed.capacity()*size_of::<[f64;4]>()}
    pub fn reset(&mut self){self.retained.clear();self.staged.clear();self.needed.clear();self.clock=None;self.hold=None;self.waiting_at=None;}
    #[allow(clippy::too_many_arguments,reason="Actual service, frame, shared terrain and reserved peer union; no copied actor owner")]
    pub fn prepare(&mut self,service:&Service,epoch:u32,rider:Option<TramId>,clock:f64,world:&impl Ground,near:&impl Fn(f64,f64,f64)->bool,input:&mut Inputs,reserved:usize)->Result<Option<&'static str>>{
        ensure!(epoch>0&&clock.is_finite(),"actual tram physics epoch/clock");
        self.needed.clear();self.staged.clear();self.hold=None;self.waiting_at=None;
        let selected=|v:&sop_core::trams::Actor|rider==Some(v.id)||v.parts.iter().any(|p|near(p.x,p.y,v.speed));
        // Immutable centres and service poses stay fixed through preparation.
        // Query them once, then use the same cohort for bounds and all bogies.
        let actors=service.actors();
        let mut included=[false;sop_core::trams::MAX_TRAMS];
        ensure!(actors.len()<=included.len(),"tram service roster capacity");
        for (flag,v) in included.iter_mut().zip(actors.iter()){*flag=selected(v);}
        let cohort=||actors.iter().zip(included.iter()).filter_map(|(v,on)|on.then_some(v));
        let count=cohort().count();
        self.peak_trams=self.peak_trams.max(count);
        // Check the whole union before terrain work or any partial group append.
        if count>MAX_TRAMS||count*3>input.remaining().saturating_sub(reserved){self.hold=Some("actual_tram_whole_group_capacity");return Ok(self.hold);}
        for v in cohort(){for p in v.parts{let extent=SECTION/2.+2.+v.speed.abs()/60.;self.needed.push([p.x-extent,p.y-extent,p.x+extent,p.y+extent]);}}
        for v in cohort(){
            let mut supports=self.retained.iter().find(|r|r.id==v.id).map_or_else(||std::array::from_fn(|_|Support::default()),|r|r.support.clone());
            let profiles=self.profiles[kind(v.kind)];
            let velocity=[v.parts[1].angle.cos()*v.speed,0.,-v.parts[1].angle.sin()*v.speed];
            let mut rows=[None;3];
            for part in 0..3{
                let c=v.station+(part as f64-1.)*STEP;let pivot=SECTION/2.-1.6;
                let a=service.path_at(v,c+pivot);let b=service.path_at(v,c-pivot);let p=v.parts[part];
                for at in [[p.x,p.y],[a.x,a.y],[b.x,b.y]]{
                    if !world.ready(at[0],at[1]){
                        self.waiting_at=Some((v.id,at));
                        self.hold=Some("actual_tram_bogie_support");
                        return Ok(self.hold);
                    }
                }
                supports[part].track_tram(world,p.x,p.y);
                let hf=supports[part].sample_bogie(world,a.x,a.y);let hb=supports[part].sample_bogie(world,b.x,b.y);
                if ![hf,hb].into_iter().all(f64::is_finite){self.hold=Some("actual_tram_bogie_height");return Ok(self.hold);}
                let pitch=(hf-hb).atan2(2.*pivot);
                let matrix=glam::DMat4::from_translation(glam::dvec3(p.x,(hf+hb)/2.,-p.y))*glam::DMat4::from_rotation_y(p.angle)*glam::DMat4::from_rotation_z(pitch);
                rows[part]=Some(Snapshot{key:ActorKey::Tram(TramKey::for_prepared_actor(epoch,v.id,part).context("actual tram full key")?),primitive:Primitive::Box{half:profiles[part].half,offset:profiles[part].offset},matrix:matrix.to_cols_array_2d(),velocity,angular_velocity:[0.;3],mass:0.});
            }
            self.staged.push(Retained{id:v.id,support:supports,snapshots:rows.map(Option::unwrap)});
        }
        // Preparation is read-only with respect to actors/RNG. Publish the entire
        // compatible group only once all required real support is available.
        for r in &self.staged{input.push_tram_group(r.snapshots).map_err(|e|anyhow::anyhow!("actual tram atomic group: {e:?}"))?;}
        std::mem::swap(&mut self.retained,&mut self.staged);self.staged.clear();self.clock=Some(clock);Ok(None)
    }
    pub fn height(&self,id:TramId,part:usize)->Option<f64>{self.retained.iter().find(|r|r.id==id).and_then(|r|r.snapshots.get(part)).map(|r|r.matrix[3][1])}
    pub fn contains(&self,id:TramId)->bool{self.retained.iter().any(|r|r.id==id)}
    pub fn status(&self)->serde_json::Value{serde_json::json!({"clock":self.clock,"hold":self.hold,"waiting_at":self.waiting_at,"selected_trams":self.retained.len(),"selected_parts":3*self.retained.len(),"peak_selected_trams":self.peak_trams,"retained_bytes":self.heap_bytes(),"frozen":self.retained.iter().map(|r|serde_json::json!({"id":r.id,"parts":r.snapshots})).collect::<Vec<_>>(),"authority":"source_frozen_before_traffic_one_later_service_update","scope":"exact_selected_occupied_retained_support_union_not_global_population"})}
}
