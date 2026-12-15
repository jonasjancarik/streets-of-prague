//! Bounded source pavement placement from complete tile graph receipts. Missing
//! road/support data stays pending; no invented flat ground or carriageway.
use crate::{native_departures::Prepared, navigation::Navigation};
#[cfg(not(target_arch="wasm32"))] use crate::streaming::Streaming;
use anyhow::{Result, ensure};
use sop_core::{network::DriveEdge, play::Ground};
use sop_world::{streaming::NearbyTiles, timetables::buses};
use std::sync::Arc;

pub struct Placement {
    nearby: NearbyTiles,
    edges: Vec<Arc<DriveEdge>>,
    view: Option<buses::StopView>,
    next_retry: f64,
    #[cfg(not(target_arch="wasm32"))]
    origin: std::time::Instant,
    #[cfg(target_arch="wasm32")]
    clock: f64,
    cursor: usize,
    pub attempts: u64,
    pub pending_graph: u64,
    pub pending_ground: u64,
    pub pending_road: u64,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            nearby: NearbyTiles::new(4096).expect("bounded stop tile query"),
            edges: Vec::with_capacity(4096),
            view: None,
            next_retry: 0.,
            #[cfg(not(target_arch="wasm32"))]
            origin: std::time::Instant::now(),
            #[cfg(target_arch="wasm32")]
            clock: 0.,
            cursor: 0,
            attempts: 0,
            pending_graph: 0,
            pending_ground: 0,
            pending_road: 0,
        }
    }
}
struct World<'a>(&'a dyn Ground);
impl buses::Ground for World<'_> {
    fn loaded(&mut self, x: f64, y: f64) -> bool {
        self.0.ready(x, y)
    }
    fn on_road(&mut self, x: f64, y: f64) -> Option<bool> {
        self.0.ready(x, y).then(|| self.0.road_at(x, y)).flatten()
    }
    fn solid(&mut self, x: f64, y: f64) -> bool {
        !self.0.ready(x, y) || self.0.solid(x, y)
    }
}
impl Placement {
    #[cfg(not(target_arch="wasm32"))]
    pub fn reset_scene(&mut self){
        self.view=None;
        self.next_retry=0.;
        self.cursor=0;
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn platforms<'a>(&self,buses:Option<&'a Prepared>,waiting:&'a crate::native_stop_waiting::State,
        trams:Option<&crate::native_tram_service::State>)->Result<Option<crate::native_stop_bank::Platforms<'a>>>{
        let (Some(buses),Some(view))=(buses,self.view) else {return Ok(None)};
        Ok(Some(crate::native_stop_bank::Platforms{buses:&buses.stops,trams:waiting.tram_sites(trams)?,view}))
    }
    #[cfg(target_arch="wasm32")]
    pub fn preparation_bytes()->usize{std::mem::size_of::<Self>()+4096*(std::mem::size_of::<(f64,sop_world::streaming::TileId)>()+std::mem::size_of::<Arc<DriveEdge>>())}

    #[cfg(not(target_arch="wasm32"))]
    pub fn update(
        &mut self,
        dt: f64,
        view: buses::StopView,
        prepared: &mut Prepared,
        stream: &Streaming,
        world: &impl Ground,
    ) -> Result<()> {
        self.update_view(dt,view,prepared,&stream.navigation,&stream.coverage,world)
    }
    #[cfg(target_arch="wasm32")]
    pub fn update_with(&mut self,dt:f64,at:[f64;2],prepared:&mut Prepared,nav:&Navigation,coverage:&sop_world::streaming::Coverage,world:&impl Ground)->Result<()>{
        self.update_view(dt,buses::StopView::from_city((at,90.)),prepared,nav,coverage,world)
    }
    fn update_view(&mut self,dt:f64,view:buses::StopView,prepared:&mut Prepared,nav:&Navigation,coverage:&sop_world::streaming::Coverage,world:&impl Ground)->Result<()>{
        ensure!(
            dt.is_finite() && dt >= 0. && view.centre.into_iter().all(f64::is_finite) && view.reach.is_finite() && view.reach>0.,
            "invalid stop placement frame"
        );
        // Source uses performance.now(), independent of passenger speed,
        // paused camera updates and the number of completed physics ticks.
        #[cfg(not(target_arch="wasm32"))]
        let now=self.origin.elapsed().as_secs_f64();
        #[cfg(target_arch="wasm32")]
        let now={self.clock+=dt;self.clock};
        if self.view==Some(view) && now<self.next_retry {return Ok(());}
        if self.view.is_none(){prepared.stops.reset_retries();}
        self.view=Some(view);
        let mut ids=[0;16];
        let (count,next)=prepared.stops.placement_batch(view,now,&mut self.cursor,&mut ids);
        self.next_retry=next;
        for &id in &ids[..count] {
            let stop = &mut prepared.stops.stops[id];
            self.attempts += 1;
            self.edges.clear();
            coverage
                .around([stop.x, stop.y], 30., &mut self.nearby)?;
            if let Ok(near) = nav.near(&self.nearby) {
                // Validate the full bounded candidate set before cloning owners.
                ensure!(near.drive_shared().count() <= 4096, "stop graph edge bound");
                self.edges.extend(near.drive_shared().cloned());
                let result = buses::place(stop, &self.edges, &mut World(world));
                // Do not retain retired graph leases, including on failure.
                self.edges.clear();
                match result? {
                    buses::Placement::Placed | buses::Placement::NoPavement => {}
                    buses::Placement::MissingGraph => self.pending_graph += 1,
                    buses::Placement::MissingGround => self.pending_ground += 1,
                    buses::Placement::MissingRoad => self.pending_road += 1,
                }
            } else {
                self.pending_graph += 1;
            }
        }
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"attempts":self.attempts,"pending_graph":self.pending_graph,
            "pending_ground":self.pending_ground,"pending_road":self.pending_road,
            "query_bytes":self.nearby.retained_bytes()+self.edges.capacity()*std::mem::size_of::<Arc<DriveEdge>>()})
    }
}
