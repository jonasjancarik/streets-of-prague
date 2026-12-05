//! Source PavementDrivers policy and the same-car Traffic.adopt boundary.
use super::*;
#[derive(Clone,Debug)]
pub struct PavementRun { pub edge:Arc<DriveEdge>,pub station:f64,pub run:f64,offset:f64,merge:f64,half:f64,length:f64 }
impl PavementRun {
    /// One genuine Source run draw. The caller retains this exact choice on IO holds.
    pub fn choose(car:&Car,edge:Arc<DriveEdge>,station:f64,random:&mut dyn FnMut()->f64)->Result<Option<Self>,NetworkError>{
        if !station.is_finite()||!(0. ..=edge.path().length()).contains(&station)||car.two_wheel().is_some(){return Err(NetworkError::Invalid("pavement Source edge/station/body"));}
        let run=(10.+sample(random)?*20.).min(edge.path().length()-station-20.-8.);
        let p=edge.path().at(station);if run<6.||(car.h-p.ang).cos()<0.9{return Ok(None);}
        let offset=(car.x-p.x)*p.ang.sin()-(car.y-p.y)*p.ang.cos();let merge=clamp(offset.abs()*3.,8.,20.);let d=car.dimensions();
        Ok(Some(Self{edge,station,run,offset,merge,half:d.width/2.,length:d.length}))
    }
    pub fn distance(&self)->f64{self.run+self.merge+self.length/2.}
    pub fn half_width(&self)->f64{self.half}
    pub fn check_others_until(&self)->f64{self.length/2.+self.run}
    /// Source centre and normal; neither this query nor admission moves the car.
    pub fn point(&self,distance:f64)->([f64;2],[f64;2]){let p=self.edge.path().at(self.station+distance);let u=clamp((self.run+self.merge-distance)/self.merge,0.,1.);let side=self.offset*u*u*(3.-2.*u);let n=[p.ang.sin(),-p.ang.cos()];([p.x+n[0]*side,p.y+n[1]*side],n)}
}
pub struct PavementAdoption {id:CityActorId,ids:CityIds,route:Route,cruise:f64,kerb:Kerb}
#[derive(Debug)]
pub struct PavementReturn {pub vehicle:CityVehicle,pub error:NetworkError}
impl Traffic {
    /// No identity/Car replacement. Route and its genuine RNG draws are complete
    /// before the host removes the car from its current linear owner.
    pub fn prepare_pavement(&self,g:&DriveGraph,ids:&CityIds,id:CityActorId,car:&Car,run:&PavementRun,random:&mut dyn FnMut()->f64)->Result<PavementAdoption,NetworkError>{
        if !self.owns_graph(g)||!self.ids.same_namespace(ids)||!ids.is_parked_pool()||!ids.is_live(id)||!CityVehicle::supported_player_four_wheel(car)||!g.owns_edge(&run.edge)||run.edge.refs()==0||self.agents.iter().any(|a|a.vehicle.id()==id){return Err(NetworkError::Invalid("actual pavement adoption owner/route"));}
        if self.agents.len()==self.limits.agents{return Err(NetworkError::Limit("pavement Traffic capacity"));}
        let route=Route::new(g,run.edge.clone(),run.station,&mut RouteChoice{random,pick:None},RouteOptions::default(),SearchLimits::default())?;
        let cruise=0.95+sample(random)?*0.25;
        Ok(PavementAdoption{id,ids:ids.clone(),route,cruise,kerb:Kerb{off:run.offset,left:run.run+run.merge,merge:run.merge}})
    }
    #[allow(clippy::result_large_err,reason="Refusal retains the same canonical car and linear lease")]
    pub fn adopt_pavement(&mut self,mut vehicle:CityVehicle,prepared:PavementAdoption)->Result<(),PavementReturn>{
        if vehicle.id()!=prepared.id||!vehicle.has_city_owner(&prepared.ids)||!vehicle.source_parked_origin()||!vehicle.has_empty_cabin()||self.agents.len()==self.limits.agents||self.agents.iter().any(|a|a.vehicle.id()==vehicle.id()) {return Err(PavementReturn{vehicle,error:NetworkError::Invalid("pavement same-car adoption changed")});}
        vehicle.support.hint=Some(crate::support::Hint::Kind(crate::support::Kind::Ground));vehicle.cabin=match vehicle.cabin{CabinProvenance::SourceParkedReturned{epoch,sequence}=>CabinProvenance::SourcePavementDriverReturned{epoch,sequence},_=>CabinProvenance::Unknown};
        self.agents.push(Agent{vehicle,route:prepared.route,speed:0.,cruise:prepared.cruise,stuck:0.,jam:0.,ignore:0.,off:0.,off_v:None,notice:None,controller:Default::default(),kerb:Some(prepared.kerb),bus:None,hired:false,refuse:None});Ok(())
    }
}
