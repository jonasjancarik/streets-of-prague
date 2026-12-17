//! One current Native Source post snapshot for cold tile-car construction.
//! Every point comes from its actual existing owner; no new mover/post/raster.
use crate::{native_stop_bank::Platforms,native_signal_placement,native_street_lamps};
#[cfg(feature="rapier-physics")]
use crate::{native_physics_main,native_wire_poles};
use anyhow::{Context,Result,ensure};
#[cfg(feature="rapier-physics")]
use sop_world::native_wire_poles::LiveSource;
use sop_world::parking_inputs::{context::Page,producer::Post};
use std::mem::size_of;
#[path="native_live_posts.rs"]
mod live;
pub(crate) use live::Probe;
pub struct Snapshot {
    pub candidate_epoch:Option<u32>,
    pub posts: Vec<Post>,
    pub stamp: u64,
}
pub struct Sources<'a> {
    pub epoch: u32,
    pub page: Page<'a>,
    pub lamps: &'a native_street_lamps::State,
    pub lamp_source: &'a native_street_lamps::Placement,
    #[cfg(feature="rapier-physics")]
    pub wires: &'a native_wire_poles::State,
    #[cfg(feature="rapier-physics")]
    pub physics: &'a native_physics_main::State,
    pub wire_receipt: &'a std::sync::Arc<sop_world::native_wires::Receipt>,
    pub signals: Option<&'a native_signal_placement::State>,
    pub stops: Option<Platforms<'a>>,
    #[cfg(feature="rapier-physics")]
    pub stream: &'a crate::streaming::Streaming,
}
/// Parking considers standing fixings only. Detached obstacles retain
/// their own physical contacts, never a second upright proxy.
pub(crate) fn platform_posts(platforms:Platforms<'_>, b:[f64;4],
    mut down:impl FnMut(u32)->Result<bool>, mut visit:impl FnMut(Post)->Result<()>)->Result<()>{
    platforms.visit(|key,point,_|{
        let [x,y]=point;
        if x<b[0] || x>b[2] || y<b[1] || y>b[3] || down(key)? {return Ok(());}
        visit(Post{point,radius:0.25})
    })
}
fn hash(posts: &[Post]) -> u64 {
    let mut value = 0xcbf29ce484222325u64;
    for p in posts {
        for n in p.point.into_iter().chain([p.radius]) {
            for b in n.to_bits().to_le_bytes() {
                value = (value ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        }
    }
    value
}
impl Sources<'_> {
    fn extra(&self, mut visit: impl FnMut(Post) -> Result<()>) -> Result<()> {
        let page = self.page;
        let w = page.world();
        let bounds = page.receipt().bounds();
        let b = [
            bounds[0] - 10.,
            bounds[1] - 10.,
            bounds[2] + 10.,
            bounds[3] + 10.,
        ];
        ensure!(
            self.wire_receipt.owns_world(w)
                && self.wire_receipt.tile == page.ticket().tile
                && self.wire_receipt.source_digest == page.source_digest(),
            "parking current wire-pole recipe"
        );
        for (ordinal, row) in self.wire_receipt.geometry.standing.iter().enumerate() {
            if row.x < b[0] || row.x > b[2] || row.y < b[1] || row.y > b[3] {
                continue;
            }
            #[cfg(feature = "rapier-physics")]
            if self.page.candidate_epoch().is_none()&&self.wires.lamp_shadow_down(
                u64::from(self.epoch),
                self.physics,
                LiveSource {
                    ticket: page.ticket(),
                    world: w,
                    receipt: self.wire_receipt,
                },
                u32::try_from(ordinal)?,
            )? {
                continue;
            }
            #[cfg(not(feature = "rapier-physics"))]
            let _ = ordinal;
            visit(Post {
                point: [row.x, row.y],
                radius: sop_world::tram_wires::POLE_R,
            })?;
        }
        if let Some(signals) = self.signals {
            ensure!(signals.parking_recipe_owns(&w.index),"parking actual signal source map");
            let mut result = Ok(());
            signals.parking_posts(b, |point,id| {
                if result.is_ok() {
                    #[cfg(not(feature="rapier-physics"))]
                    {let _=id; result=visit(Post { point, radius:0.1 });}
                    #[cfg(feature="rapier-physics")]
                    {result = self.stream.signal_delta(u64::from(self.epoch),self.physics,id).and_then(|delta| {
                        if delta.is_some() {Ok(())} else {visit(Post { point, radius: 0.1 })}
                    });}
                }
            })?;
            result?;
        }
        // Initial Source World/parkCars completes before BusStops is created
        // (main.ts 546/555 then852). Only later live births see placed stop posts.
        if self.page.candidate_epoch().is_none()&&let Some(stops) = self.stops {
            platform_posts(stops,b,|key|{
                #[cfg(feature="rapier-physics")]
                {Ok(self.stream.stop_post_pose(u64::from(self.epoch),self.physics,key)?.is_some_and(|m|m.delta.is_some()))}
                #[cfg(not(feature="rapier-physics"))]
                {let _=key; Ok(false)}
            },visit)?;
        }
        Ok(())
    }
    pub(crate) fn visit(&self, mut visit: impl FnMut(Post) -> Result<()>) -> Result<()> {
        let mut result = Ok(());
        let mut add=|post| {if result.is_ok(){result=visit(post);}};
        if let Some(epoch)=self.page.candidate_epoch(){
            ensure!(epoch==self.epoch,"parking same actual pristine candidate epoch");
            self.lamps.visit_pristine_parking_posts(self.lamp_source,self.page.world(),&mut add)?;
        }else{
        self.lamps.visit_parking_posts(
            self.lamp_source,
            self.epoch,
            self.page.world(),
            &mut add,
        )?;
        }
        result?;
        self.extra(visit)
    }
    /// Revalidate the actual copied points/radii, without a second Vec or a
    /// hash-only authorization. No emitter, placement or gameplay clock runs.
    pub fn matches(&self, expected: &[Post]) -> Result<bool> {
        let mut count = 0usize;
        let mut same = true;
        self.visit(|post| {
            same &= expected
                .get(count)
                .is_some_and(|p| p.point == post.point && p.radius == post.radius);
            count = count.checked_add(1).context("parking post witness count")?;
            Ok(())
        })?;
        Ok(same && count == expected.len() && self.page.current())
    }
    pub fn snapshot_bytes(&self) -> Result<usize> {
        let mut count = 0usize;
        self.visit(|_| {
            count = count.checked_add(1).context("parking current post count")?;
            Ok(())
        })?;
        count
            .checked_mul(size_of::<Post>())
            .and_then(|n| n.checked_add(size_of::<Snapshot>()))
            .context("parking current post snapshot bytes")
    }
    pub fn snapshot(&self, available: usize) -> Result<Snapshot> {
        let bytes = self.snapshot_bytes()?;
        ensure!(
            bytes <= available,
            "parking prepaid full current post snapshot"
        );
        let count = (bytes - size_of::<Snapshot>()) / size_of::<Post>();
        let mut posts = Vec::new();
        posts.try_reserve_exact(count)?;
        self.visit(|post| {
            ensure!(
                posts.len() < count,
                "parking post cohort changed while copying"
            );
            posts.push(post);
            Ok(())
        })?;
        ensure!(
            posts.len() == count && self.page.current(),
            "parking current Source post owner changed"
        );
        Ok(Snapshot {
            candidate_epoch:self.page.candidate_epoch(),
            stamp: hash(&posts),
            posts,
        })
    }
}
/// Exact existing clearance result, with a bounded rejection label for observation.
pub enum Clearance { Pending, Blocked(&'static str), Clear }
/// Borrowed current live furniture/ground owners for the rare Source pavement
/// departure check. No render visibility, copied raster or second World owner.
pub struct DepartureContext<'a>{pub loose_original:Option<&'a sop_core::driving::Car>,pub epoch:u32,pub stream:&'a crate::streaming::Streaming,pub ground:&'a crate::streaming::GroundView<'a>,pub lamps:&'a native_street_lamps::State,pub signals:Option<&'a native_signal_placement::State>,pub physics:&'a crate::native_physics_main::State,pub stops:Option<Platforms<'a>>}
impl DepartureContext<'_>{
    pub fn clear(&self,source:&native_street_lamps::Placement,p:[f64;2],n:[f64;2],half:f64)->Result<Clearance>{
        use sop_core::play::Ground;
        #[cfg(not(feature="rapier-physics"))]let _=self.physics;
        let a=[p[0]+n[0]*half,p[1]+n[1]*half];let b=[p[0]-n[0]*half,p[1]-n[1]*half];
        if [p,a,b].into_iter().any(|q|!self.ground.ready(q[0],q[1])){return Ok(Clearance::Pending);}
        if self.ground.grid_at(a[0],a[1])!=0||self.ground.grid_at(b[0],b[1])!=0{return Ok(Clearance::Blocked("Source solid ground sides"));}
        let mut covered=false;let radius=half+0.2;
        let probe=Probe::departure(p,radius);
        let sections=self.stream.has_section_fences();
        if sections {
            match self.ground.crowd_fence(p[0],p[1],radius,0.,&|_,_|true) {
                Ok(true)=>return Ok(Clearance::Blocked("Source pavement fence")),
                Err(_)=>return Ok(Clearance::Pending),
                Ok(false)=>{}
            }
        }
        #[cfg(feature="rapier-physics")]
        {
            let mut board=false;
            if !probe.boards(self.physics,self.epoch,|_|{board=true;Ok(())})?{return Ok(Clearance::Pending);}
            if board{return Ok(Clearance::Blocked("Source standing post"));}
        }
        for resident in self.stream.cache.residents(){let Some(prepared)=&resident.payload else{continue;};let bounds=prepared.world.bounds;if p[0]+radius<bounds[0]-10.||p[1]+radius<bounds[1]-10.||p[0]-radius>bounds[2]+10.||p[1]-radius>bounds[3]+10.{
                if probe.overlaps_worker(&prepared.world) {
                    let page = Page::from_prepared(self.stream.index(), resident.ticket, prepared)?;
                    let mut blocked = false;
                    if !probe.worker_posts(page, |_| { blocked = true; Ok(()) })? {
                        return Ok(Clearance::Pending);
                    }
                    if blocked { return Ok(Clearance::Blocked("Source standing post")); }
                }
                continue;
            }
            // Current CPU payloads are authenticated below independently of GPU art.
            if prepared.world.standing.is_none() || !self.lamps.parking_recipe_ready(source,&prepared.world){return Ok(Clearance::Pending);}
            let page=Page::from_prepared(self.stream.index(),resident.ticket,prepared)?;let Some(wire)=self.stream.parking_wire_receipt(resident.ticket)else{return Ok(Clearance::Pending);};
            if p[0]>=bounds[0]&&p[0]<bounds[2]&&p[1]>=bounds[1]&&p[1]<bounds[3]{covered=true;}
            if !sections && prepared.world.pavement_fences_blocked(p[0],p[1],radius){return Ok(Clearance::Blocked("Source pavement fence"));}
            let context=Sources{epoch:self.epoch,page,lamps:self.lamps,lamp_source:source,#[cfg(feature="rapier-physics")]wires:&self.stream.wire_poles,#[cfg(feature="rapier-physics")]physics:self.physics,#[cfg(feature="rapier-physics")]stream:self.stream,wire_receipt:wire,signals:self.signals,stops:self.stops};
            let mut blocked=false;
            if !context.visit_live(probe,|_|{blocked=true;Ok(())})?{return Ok(Clearance::Pending);}
            if blocked{return Ok(Clearance::Blocked("Source standing post"));}
        }
        if covered{Ok(Clearance::Clear)}else{Ok(Clearance::Pending)}
    }
}
