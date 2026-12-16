//! Bounded complete-map Source stop pictures. Stops/world own placement; fixed
//! linear label/print leases own only image readiness, never actors or physics.
use crate::native_departures::Prepared;
use sop_world::timetables::buses::StopView;
use anyhow::{Context, Result, ensure};
use sop_core::{Camera, play::Ground};
use sop_render::{
    Renderer,
    stop_signs::{Binding, Instance, Slot},
};
use sop_world::{
    models::stop_bank::{Bank, DECODE_CREDIT, Decoded, CITY_LABEL_SLOTS as LABEL_SLOTS, PRINT_SLOTS},
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
/// The retained mounting point outlives the source tile while a case
/// falls. Its rigid delta is relative to that original rest transform.
#[derive(Clone, Copy)]
pub(crate) struct Mount {
    pub root:[f64;3],
    pub delta:Option<[[f32;4];4]>,
}
fn case_matrix(world:&impl Ground,point:[f64;2],mount:Option<Mount>)->Result<[[f64;4];4]> {
    let [x,y]=point;
    let [east,h,south]=mount.map_or_else(||[x,sop_core::support::guess(world,x,y).1,-y],|m|m.root);
    ensure!(east==x && south== -y && h.is_finite(),"actual stop mounting point");
    let mut root=glam::DMat4::from_translation(glam::dvec3(x,h,-y));
    if let Some(delta)=mount.and_then(|m|m.delta) {
        root=glam::Mat4::from_cols_array_2d(&delta).as_dmat4()*root;
    }
    Ok(root.to_cols_array_2d())
}
#[derive(Clone,Copy)]
pub(crate) struct Sites<'a> {
    view: StopView,
    pub(crate) buses: &'a Prepared,
    pub(crate) trams: &'a [crate::native_stop_waiting::TramSign],
    delta: &'a dyn Fn(u32)->Result<Option<Mount>>,
}
struct Site { x:f64, y:f64, angle:f64, placed:bool }
#[cfg(not(target_arch="wasm32"))]
#[derive(Clone,Copy)]
pub(crate) struct StopPosts<'a> {
    pub bank: &'a Bank,
    pub template: &'a sop_world::models::stop_signs::PreparedStopSigns,
    pub platforms: Platforms<'a>,
}
/// Only positions and Source catalogue ordinals. Parking and collision
/// admission consult the same placed signs without borrowing texture leases.
#[cfg(not(target_arch="wasm32"))]
#[derive(Clone,Copy)]
pub(crate) struct Platforms<'a> {
    pub buses: &'a sop_world::timetables::buses::Stops,
    pub trams: &'a [crate::native_stop_waiting::TramSign],
    pub view: StopView,
}
#[cfg(not(target_arch="wasm32"))]
impl Platforms<'_> {
    pub fn shown(&self,point:[f64;2])->bool{
        self.view.shows(point[0],point[1])
    }
    pub fn visit(self,mut f:impl FnMut(u32,[f64;2],f64)->Result<()>)->Result<()> {
        for (i,s) in self.buses.in_view(self.view) {
            if s.placed {f(i as u32,[s.x,s.y],s.angle)?;}
        }
        for (i,s) in self.trams.iter().enumerate(){
            let (point,angle,placed)=s.site();
            if placed && self.shown(point){f((self.buses.stops.len()+i) as u32,point,angle)?;}
        }
        Ok(())
    }
}
impl Sites<'_> {
    fn get(self,key:u32)->Result<Site> {
        let n=key as usize;
        if let Some(s)=self.buses.stops.stops.get(n){
            return Ok(Site{x:s.x,y:s.y,angle:s.angle,placed:s.placed});
        }
        let ([x,y],angle,placed)=self.trams.get(n-self.buses.stops.stops.len())
            .context("live tram placement owner")?.site();
        Ok(Site{x,y,angle,placed})
    }
}
struct Key {
    scope: Arc<()>,
    serial: u64,
    key: u32,
    slot: Slot,
}
struct Lease(Arc<Key>);
#[derive(Clone)]
pub struct Workers(Arc<[AtomicBool; 2]>);
impl Default for Workers {
    fn default() -> Self {
        Self(Arc::new(std::array::from_fn(|_| AtomicBool::new(false))))
    }
}
pub(crate) struct Job {
    owner: Workers,
    slot: usize,
}
impl Workers {
    pub fn pending(&self) -> usize {
        self.0.iter().filter(|v| v.load(Ordering::Acquire)).count()
    }
    pub fn reserve(&self) -> Option<Job> {
        self.0.iter().enumerate().find_map(|(slot, b)| {
            b.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .ok()
                .map(|_| Job {
                    owner: self.clone(),
                    slot,
                })
        })
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.owner.0[self.slot].store(false, Ordering::Release);
    }
}
struct ReadyImage{data:Decoded,_cpu:TemporaryCpu}
impl std::ops::Deref for ReadyImage{type Target=Decoded;fn deref(&self)->&Decoded{&self.data}}
struct Cell {
    key: Weak<Key>,
    data: Option<Arc<ReadyImage>>,
    pending: bool,
    cancel: Option<Arc<AtomicBool>>,
}
impl Cell {
    fn new() -> Self {
        Self {
            key: Weak::new(),
            data: None,
            pending: false,
            cancel: None,
        }
    }
}
pub struct Work {
    key: Arc<Key>,
    bank: Arc<Bank>,
    path: Arc<PathBuf>,
    cancel: Arc<AtomicBool>,
    _cpu: TemporaryCpu,
    _resident: Arc<TemporaryCpu>,
    _job: Job,
}
pub struct Completed {
    key: Arc<Key>,
    result: Result<Decoded, String>,
    _cpu: TemporaryCpu,
    _resident: Arc<TemporaryCpu>,
    _job: Job,
}
impl Work {
    /// Same accepted key/bank and cancellation flag as the Native range read.
    #[cfg(target_arch="wasm32")]
    pub fn range(&self)->Result<(usize,u64,usize,u64)>{
        ensure!(!self.cancel.load(Ordering::Acquire),"stop image cancelled");
        let row=&self.bank.signs[self.key.key as usize];
        let id=match self.key.slot{Slot::Label(_)=>row.label,Slot::Print(_)=>row.print};
        let image=self.bank.images.get(id).context("actual stop range")?;
        Ok((id,image.offset,image.bytes,self.bank.images_bytes))
    }
    /// Called only with the bounded206 bytes for range(); decode_image retains
    /// the exact existing compressed SHA/RGBA/owner checks. Errors still ACK
    /// this SAME linear key and keep its loans until completion is dropped.
    #[cfg(target_arch="wasm32")]
    pub fn complete_range(self,bytes:Result<Vec<u8>>)->Completed{
        let result=bytes.and_then(|bytes|{let(id,_,len,_)=self.range()?;ensure!(bytes.len()==len,"stop exact compressed range");self.bank.decode_image(id,&bytes,&||self.cancel.load(Ordering::Acquire))}).map_err(|e|format!("{e:#}"));
        Completed{key:self.key,result,_cpu:self._cpu,_resident:self._resident,_job:self._job}
    }
    pub fn run(self) -> Completed {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ensure!(!self.cancel.load(Ordering::Acquire), "stop image cancelled");
            let s = &self.bank.signs[self.key.key as usize];
            let id = match self.key.slot {
                Slot::Label(_) => s.label,
                Slot::Print(_) => s.print,
            };
            read_image(&self.bank, &self.path, id, &self.cancel)
        }))
        .map_err(|_| "stop image worker panicked".to_owned())
        .and_then(|r| r.map_err(|e| format!("{e:#}")));
        Completed {
            key: self.key,
            result,
            _cpu: self._cpu,
            _resident: self._resident,
            _job: self._job,
        }
    }
}
pub fn read_image(
    bank: &Bank,
    path: &std::path::Path,
    id: usize,
    cancel: &AtomicBool,
) -> Result<Decoded> {
    let image = bank.images.get(id).context("actual stop range")?;
    ensure!(!cancel.load(Ordering::Acquire), "stop range cancelled");
    let mut file = std::fs::File::open(path)?;
    ensure!(
        file.metadata()?.len() == bank.images_bytes,
        "stop bank range file changed"
    );
    file.seek(SeekFrom::Start(image.offset))?;
    let mut compressed = vec![0; image.bytes];
    file.read_exact(&mut compressed)?;
    bank.decode_image(id, &compressed, &|| cancel.load(Ordering::Acquire))
}
struct Pool {
    scope: Arc<()>,
    serial: u64,
    label_limit: usize,
    labels: [Cell; LABEL_SLOTS],
    prints: [Cell; PRINT_SLOTS],
}
impl Pool {
    fn new() -> Self {
        Self {
            scope: Arc::new(()),
            serial: 0,
            label_limit: LABEL_SLOTS,
            labels: std::array::from_fn(|_| Cell::new()),
            prints: std::array::from_fn(|_| Cell::new()),
        }
    }
    fn cell(&self, slot: Slot) -> &Cell {
        match slot {
            Slot::Label(n) => &self.labels[n],
            Slot::Print(n) => &self.prints[n],
        }
    }
    fn cell_mut(&mut self, slot: Slot) -> &mut Cell {
        match slot {
            Slot::Label(n) => &mut self.labels[n],
            Slot::Print(n) => &mut self.prints[n],
        }
    }
    fn reserve(&mut self, key: u32, print: bool) -> Result<Option<Lease>> {
        let cells = if print {
            &mut self.prints[..]
        } else {
            &mut self.labels[..self.label_limit]
        };
        let Some(n) = cells.iter().position(|c| c.key.strong_count() == 0) else {
            return Ok(None);
        };
        self.serial = self
            .serial
            .checked_add(1)
            .context("stop image lease sequence")?;
        let owner = Arc::new(Key {
            scope: self.scope.clone(),
            serial: self.serial,
            key,
            slot: if print {
                Slot::Print(n)
            } else {
                Slot::Label(n)
            },
        });
        cells[n] = Cell {
            key: Arc::downgrade(&owner),
            data: None,
            pending: false,
            cancel: None,
        };
        Ok(Some(Lease(owner)))
    }
    fn valid(&self, l: &Lease) -> bool {
        Arc::ptr_eq(&self.scope, &l.0.scope)
            && self
                .cell(l.0.slot)
                .key
                .upgrade()
                .is_some_and(|k| Arc::ptr_eq(&k, &l.0))
    }
    fn needs(&self, l: &Lease) -> bool {
        self.valid(l) && {
            let c = self.cell(l.0.slot);
            c.data.is_none() && !c.pending
        }
    }
    fn ready(&self, l: &Lease, r: &Renderer, b: &Bank) -> bool {
        self.valid(l)
            && self.cell(l.0.slot).data.is_some()
            && r.stop_image_ready(b, l.0.key, l.0.slot)
    }
    fn pending(&self) -> usize {
        self.labels
            .iter()
            .chain(&self.prints)
            .filter(|c| c.pending)
            .count()
    }
    fn cancel_retired(&self) {
        for c in self.labels.iter().chain(&self.prints) {
            if c.key.strong_count() == 1
                && c.pending
                && let Some(flag) = &c.cancel
            {
                flag.store(true, Ordering::Release);
            }
        }
    }
    fn work(
        &mut self,
        l: &Lease,
        bank: Arc<Bank>,
        path: Arc<PathBuf>,
        cpu: TemporaryCpu,
        resident: Arc<TemporaryCpu>,
        job: Job,
    ) -> Result<Work> {
        ensure!(self.needs(l), "actual stop image lease/work owner");
        let cancel = Arc::new(AtomicBool::new(false));
        let c = self.cell_mut(l.0.slot);
        c.pending = true;
        c.cancel = Some(cancel.clone());
        Ok(Work {
            key: l.0.clone(),
            bank,
            path,
            cancel,
            _cpu: cpu,
            _resident: resident,
            _job: job,
        })
    }
    fn complete(&mut self, c: Completed) -> Result<bool> {
        if !Arc::ptr_eq(&self.scope, &c.key.scope)
            || self
                .cell(c.key.slot)
                .key
                .upgrade()
                .is_none_or(|k| !Arc::ptr_eq(&k, &c.key))
        {
            return Ok(false);
        }
        let cell = self.cell_mut(c.key.slot);
        ensure!(cell.pending, "duplicate stop image completion");
        cell.pending = false;
        cell.cancel = None;
        if Arc::strong_count(&c.key) == 1 {
            return Ok(false);
        }
        let mut cpu=c._cpu;
        let data=c.result.map_err(anyhow::Error::msg)?;
        let bytes=std::mem::size_of::<ReadyImage>()+2*std::mem::size_of::<usize>()+data.texture.rgba.capacity();
        cpu.shrink_to(bytes)?;
        cell.data=Some(Arc::new(ReadyImage{data,_cpu:cpu}));
        Ok(true)
    }
    fn cpu_bytes(&self) -> usize {
        self.labels
            .iter()
            .chain(&self.prints)
            .filter_map(|s| s.data.as_ref())
            .map(|d| d.texture.rgba.capacity())
            .sum()
    }
}
// Keep a bounded, distance-ordered cohort. The slot budget can fill even
// before the tram catalogue is visited. A closer platform must still enter.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Request {
    speculative: bool,
    distance_bits: u64,
    key: u32,
}
impl Request {
    fn insert(list: &mut Vec<Self>, limit: usize, visible: bool, key: u32, distance: f64) {
        // hypot is nonnegative, so bits have the same ordering as distance.
        let row = Self { speculative: !visible, distance_bits: distance.to_bits(), key };
        let i = list.partition_point(|old| *old < row);
        if i >= limit { return; }
        if list.len() == limit { list.pop(); }
        list.insert(i, row);
    }
}
struct Record {
    rank: usize,
    want_print: bool,
    key: u32,
    label: Lease,
    print: Option<Lease>,
}
#[derive(Default, serde::Serialize)]
pub struct Status {
    pub requested: usize,
    pub tram_visible: usize,
    pub tram_catalogue_pending: bool,
    pub expected_visible: usize,
    pub visible: usize,
    pub printed: usize,
    pub missing_labels: usize,
    pub missing_prints: usize,
    pub pending_placement: usize,
    pub pending_support: usize,
    pub overflow: bool,
    pub capacity_hold: usize,
    pub preparing: usize,
    pub decoded_bytes: usize,
    pub uploads: u64,
    pub reconciles: u64,
}
pub struct Runtime {
    pub bank: Arc<Bank>,
    path: Arc<PathBuf>,
    pool: Pool,
    resident: Arc<TemporaryCpu>,
    workers: Workers,
    records: Vec<Record>,
    wanted: Vec<Request>,
    bindings: Vec<Binding>,
    instances: Vec<Instance>,
    until: f64,
    cell: Option<[i64; 3]>,
    pub status: Status,
}
impl Runtime {
    #[cfg(target_arch="wasm32")]
    pub(crate) fn image_credit_bytes(&self)->usize{self.pool.labels.iter().chain(&self.pool.prints).filter_map(|c|c.data.as_ref()).map(|d|d._cpu.bytes()).sum()}
    pub fn retained_bytes_bound(path:&std::path::Path)->usize{
        std::mem::size_of::<Self>()+LABEL_SLOTS*(std::mem::size_of::<Record>()+std::mem::size_of::<Request>()+std::mem::size_of::<Binding>()+std::mem::size_of::<Instance>()+2*(std::mem::size_of::<Key>()+2*std::mem::size_of::<usize>()))
            +std::mem::size_of::<PathBuf>()+2*path.as_os_str().len()+64+8*std::mem::size_of::<usize>()
    }
    pub fn new(
        bank: Arc<Bank>,
        path: PathBuf,
        resident: Arc<TemporaryCpu>,
        workers: Workers,
    ) -> Self {
        Self {
            bank,
            path: Arc::new(path),
            pool: Pool::new(),
            resident,
            workers,
            records: Vec::with_capacity(LABEL_SLOTS),
            wanted: Vec::with_capacity(LABEL_SLOTS),
            bindings: Vec::with_capacity(LABEL_SLOTS),
            instances: Vec::with_capacity(LABEL_SLOTS),
            until: 0.,
            cell: None,
            status: Default::default(),
        }
    }
    pub fn reset(&mut self) {
        self.records.clear();
        self.wanted.clear();
        self.bindings.clear();
        self.instances.clear();
        self.status = Status {
            uploads: self.status.uploads,
            reconciles: self.status.reconciles,
            ..Default::default()
        };
        self.pool = Pool::new();
        self.cell = None;
        self.until = 0.;
    }
    pub fn complete(&mut self, c: Completed) -> Result<bool> {
        self.pool.complete(c)
    }
    fn reconcile(&mut self, p: Sites<'_>, at: [f64; 2], dt: f64) -> Result<()> {
        self.until -= dt;
        let cell = [(at[0] / 20.).floor() as i64, (at[1] / 20.).floor() as i64, (p.view.reach / 20.).floor() as i64];
        if self.cell == Some(cell) && self.until > 0. {
            return Ok(());
        }
        self.cell = Some(cell);
        self.until = 0.25;
        self.status.reconciles = self
            .status
            .reconciles
            .checked_add(1)
            .context("stop reconcile sequence")?;
        self.wanted.clear();
        self.status.overflow = false;
        let capacity = sop_world::models::stop_bank::label_slots(1 + usize::from(self.bank.tram_shared.is_some()));
        // A retired decoder can keep a slot pinned. The bus-only template
        // has fewer physical layers than the combined template, even then.
        self.pool.label_limit = capacity;
        let mut visible_count = 0;
        let outer = p.view.expanded(50.);
        let mut request = |key:usize,x:f64,y:f64| {
            let visible = p.view.shows(x,y);
            visible_count += usize::from(visible);
            Request::insert(&mut self.wanted, capacity, visible, key as u32,
                (x-at[0]).hypot(y-at[1]));
        };
        for (key,s) in p.buses.stops.in_view(outer) {request(key,s.x,s.y);}
        for (i,t) in p.trams.iter().enumerate(){
            let ([x,y],_,_)=t.site();
            if outer.shows(x,y) {request(p.buses.stops.stops.len()+i,x,y);}
        }
        self.status.overflow = visible_count > capacity;
        self.status.requested = visible_count.max(self.wanted.len());
        self.records.retain(|r| self.wanted.iter().any(|w| w.key == r.key));
        self.pool.cancel_retired();
        self.status.capacity_hold = 0;
        let mut prints = 0;
        for (rank, row) in self.wanted.iter().enumerate() {
            let key = row.key;
            let index = if let Some(i) = self.records.iter().position(|r|r.key == key) {
                i
            } else if let Some(label) = self.pool.reserve(key, false)? {
                self.records.push(Record {key, label, rank, want_print:false, print:None});
                self.records.len()-1
            } else {
                self.status.capacity_hold += 1;
                continue;
            };
            let rec = &mut self.records[index];
            rec.rank = rank;
            let distance = f64::from_bits(row.distance_bits);
            rec.want_print = prints < PRINT_SLOTS && distance < if rec.print.is_some() {100.} else {80.};
            if rec.want_print {
                prints += 1;
            } else {
                rec.print = None;
            }
        }
        self.pool.cancel_retired();
        self.records.sort_unstable_by_key(|r| r.rank);
        for r in &mut self.records {
            if r.want_print && r.print.is_none() {
                r.print = self.pool.reserve(r.key, true)?;
                if r.print.is_none() { self.status.capacity_hold += 1; }
            }
        }
        // Render in original catalogue order independent of worker timing.
        self.records.sort_unstable_by_key(|r| r.key);
        Ok(())
    }
    pub fn work(&mut self, cache: &Cache<PreparedTile>) -> Result<Option<Work>> {
        if self.pool.pending() >= 2 {
            return Ok(None);
        }
        let lease = self.records.iter()
            .filter_map(|r| std::iter::once(&r.label).chain(r.print.iter())
                .find(|l| self.pool.needs(l)).map(|l| (r.rank, l)))
            .min_by_key(|(rank, _)| *rank).map(|(_, l)| l);
        let Some(l) = lease else {
            return Ok(None);
        };
        let Some(job) = self.workers.reserve() else {
            return Ok(None);
        };
        let Some(cpu) = cache.reserve_temporary_cpu(DECODE_CREDIT) else {
            return Ok(None);
        };
        self.pool
            .work(
                l,
                self.bank.clone(),
                self.path.clone(),
                cpu,
                self.resident.clone(),
                job,
            )
            .map(Some)
    }
    #[allow(
        dead_code,
        clippy::too_many_arguments,
        reason = "Legacy shared eight-argument host contract; Native uses explicit Look"
    )]
    pub fn refresh(
        &mut self,
        p: &Prepared,
        catalog: [u8; 32],
        world: &impl Ground,
        r: &mut Renderer,
        camera: Camera,
        aspect: f32,
        street: bool,
        dt: f64,
    ) -> Result<()> {
        // Legacy shared hosts published the exact wear uniform1.0. Keep that
        // appearance and every refresh phase; Native opts in explicitly below.
        self.refresh_with_look(p, catalog, world, r, camera, aspect, street, true, dt, StopView::from_city(([camera.eye[0], -camera.eye[2]],90.)), &[], &|_|Ok(None))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual stop owners/camera with explicit Native Look preference"
    )]
    pub fn refresh_with_look(
        &mut self,
        p: &Prepared,
        catalog: [u8; 32],
        world: &impl Ground,
        r: &mut Renderer,
        camera: Camera,
        aspect: f32,
        street: bool,
        look: bool,
        dt: f64,
        view: StopView,
        trams: &[crate::native_stop_waiting::TramSign],
        delta: &dyn Fn(u32)->Result<Option<Mount>>,
    ) -> Result<()> {
        ensure!(
            self.bank.catalog == catalog && self.bank.bus_count() == p.stops.stops.len(),
            "same complete source stop catalog"
        );
        let trams=if self.bank.tram_shared.is_some(){trams}else{&[]};
        let pending=self.bank.tram_shared.is_some() && trams.is_empty();
        if self.status.tram_catalogue_pending!=pending {self.cell=None;}
        self.status.tram_catalogue_pending=pending;
        let p=Sites{buses:p,trams,delta,view};
        self.reconcile(p, view.centre, dt)?;
        self.pool.cancel_retired();
        self.publish(p, world, r, camera, aspect, street, look)?;
        // The retired cohort has already stopped consuming its old slots. Upload a
        // single image/at most2MiB staging per turn, then republish the same frame.
        let upload = r
            .stop_upload_available()
            .then(|| {
                self.records
                    .iter()
                    .filter_map(|a| std::iter::once(&a.label).chain(a.print.iter()).find_map(|l| {
                        let c = self.pool.cell(l.0.slot);
                        c.data
                            .as_ref()
                            .filter(|_| !r.stop_image_ready(&self.bank, l.0.key, l.0.slot))
                            .map(|d| (a.rank, l.0.key, l.0.slot, d))
                    }))
                    .min_by_key(|row| row.0)
                    .map(|(_, key, slot, d)| (key, slot, d.clone()))
            })
            .flatten();
        if let Some((key, slot, data)) = upload {
            r.upload_stop_image(&self.bank, key, slot, &data)?;
            self.status.uploads += 1;
            self.publish(p, world, r, camera, aspect, street, look)?;
        }
        self.status.preparing = self.pool.pending();
        self.status.decoded_bytes = self.pool.cpu_bytes();
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One actual retained Source stop publication"
    )]
    fn publish(
        &mut self,
        p: Sites<'_>,
        world: &impl Ground,
        r: &mut Renderer,
        camera: Camera,
        aspect: f32,
        street: bool,
        look: bool,
    ) -> Result<()> {
        self.bindings.clear();
        self.instances.clear();
        self.status.expected_visible = 0;
        self.status.tram_visible = 0;
        self.status.missing_labels = 0;
        self.status.missing_prints = 0;
        self.status.pending_placement = 0;
        self.status.pending_support = 0;
        for rec in &self.records {
            let s = p.get(rec.key)?;
            if !p.view.shows(s.x,s.y) {
                continue;
            }
            self.status.expected_visible += 1;
            if !s.placed {
                self.status.pending_placement += 1;
                continue;
            }
            if !world.ready(s.x, s.y) {
                self.status.pending_support += 1;
                continue;
            }
            if !self.pool.ready(&rec.label, r, &self.bank) {
                self.status.missing_labels += 1;
                continue;
            }
            let Slot::Label(label) = rec.label.0.slot else {
                unreachable!()
            };
            let printed = rec
                .print
                .as_ref()
                .filter(|l| self.pool.ready(l, r, &self.bank))
                .map(|l| match l.0.slot {
                    Slot::Print(n) => n,
                    _ => unreachable!(),
                });
            if street && (s.x - p.view.centre[0]).hypot(s.y - p.view.centre[1]) < 55. && printed.is_none()
            {
                self.status.missing_prints += 1;
            }
            let root=case_matrix(world,[s.x,s.y],(p.delta)(rec.key)?)?;
            self.bindings.push(Binding {
                key: rec.key,
                label,
                printed,
            });
            if rec.key as usize >= p.buses.stops.stops.len() {self.status.tram_visible+=1;}
            self.instances.push(Instance {key:rec.key,root,angle:s.angle});
        }
        r.update_stop_bank(
            &self.bank,
            &self.bindings,
            camera,
            aspect,
            street,
            f32::from(look),
            &self.instances,
            p.view.centre,
        )?;
        self.status.visible = self.instances.len();
        self.status.printed = r.stop_sign_status().map_or(0, |s| s.printed);
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"all_map_signs":self.bank.signs.len(),"bus_signs":self.bank.bus_count(),"tram_signs":self.bank.signs.len()-self.bank.bus_count(),"status":self.status,"ready":!self.status.tram_catalogue_pending&&self.cell.is_some()&&!self.status.overflow&&self.status.capacity_hold==0&&self.status.expected_visible==self.status.visible&&self.status.missing_prints==0,"records":self.records.iter().map(|r|serde_json::json!({"key":r.key,"label_slot":match r.label.0.slot{Slot::Label(n)=>n,_=>unreachable!()},"print_slot":r.print.as_ref().map(|l|match l.0.slot{Slot::Print(n)=>n,_=>unreachable!()}),"lease":r.label.0.serial})).collect::<Vec<_>>(),"visible_keys":self.instances.iter().map(|r|r.key).collect::<Vec<_>>(),"placements":self.instances.iter().map(|r|serde_json::json!({"key":r.key,"point":[r.root[3][0],-r.root[3][2]],"height":r.root[3][1],"angle":r.angle})).collect::<Vec<_>>()})
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        for c in self.labels.iter().chain(&self.prints) {
            if let Some(flag) = &c.cancel {
                flag.store(true, Ordering::Release);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stop_mount_uses_source_height_at_and_keeps_the_rest_frame_after_impact() {
        struct Deck(bool,f64);
        impl Ground for Deck {
            fn height(&self,_:f64,_:f64)->f64{10.}
            fn solid(&self,_:f64,_:f64)->bool{self.0}
            fn each_level(&self,_:f64,_:f64,visit:&mut dyn FnMut(i32,f64)){
                visit(-1,5.);
                visit(2,20.);
                visit(1,self.1);
            }
        }
        let point=[15.,7.];
        for (blocked,level,expected) in [(true,14.,14.),(false,14.,10.),(false,11.49,11.49),(false,11.5,10.)] {
            let pose=case_matrix(&Deck(blocked,level),point,None).unwrap();
            assert_eq!(pose[3],[15.,expected,-7.,1.]);
        }
        let mount=Mount{root:[15.,14.,-7.],delta:Some(glam::Mat4::from_translation(glam::vec3(2.,-1.,3.)).to_cols_array_2d())};
        let world=Deck(false,20.);
        assert_eq!(case_matrix(&world,point,Some(mount)).unwrap()[3],[17.,13.,-4.,1.]);
        assert!(case_matrix(&world,[15.,8.],Some(mount)).is_err());
    }
    #[test]
    fn retired_work_pins_slot_until_ack_and_releases_cancelled_credit() {
        let cache = Cache::<PreparedTile>::new(Default::default()).unwrap();
        let mut pool = Pool::new();
        let lease = pool.reserve(1627, false).unwrap().unwrap();
        let slot = lease.0.slot;
        let key = lease.0.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let c = pool.cell_mut(slot);
            c.pending = true;
            c.cancel = Some(cancel.clone());
        }
        let rest = (1..LABEL_SLOTS)
            .map(|key| pool.reserve(key as u32, false).unwrap().unwrap())
            .collect::<Vec<_>>();
        assert!(pool.reserve(999, false).unwrap().is_none());
        drop(lease);
        pool.cancel_retired();
        assert!(cancel.load(Ordering::Acquire));
        assert!(pool.reserve(999, false).unwrap().is_none());
        let completed = Completed {
            key,
            result: Err("cancelled actual image".into()),
            _cpu: cache.reserve_temporary_cpu(DECODE_CREDIT).unwrap(),
            _resident: Arc::new(cache.reserve_temporary_cpu(1024).unwrap()),
            _job: Workers::default().reserve().unwrap(),
        };
        assert!(!pool.complete(completed).unwrap());
        let reused = pool.reserve(999, false).unwrap().unwrap();
        assert!(matches!((slot,reused.0.slot),(Slot::Label(a),Slot::Label(b))if a==b));
        assert!(pool.valid(&reused));
        drop(rest);
    }
    #[test]
    fn foreign_scope_cannot_release_another_live_slot() {
        let mut old = Pool::new();
        let a = old.reserve(0, true).unwrap().unwrap();
        let new = Pool::new();
        assert!(!new.valid(&a));
        assert!(old.valid(&a));
        assert!(old.needs(&a));
    }
    #[test]
    fn retired_jobs_remain_globally_bounded_until_completion_drop() {
        let workers = Workers::default();
        let a = workers.reserve().unwrap();
        let b = workers.reserve().unwrap();
        let new_scene = workers.clone();
        assert!(new_scene.reserve().is_none());
        drop(a);
        let c = new_scene.reserve().unwrap();
        assert!(workers.reserve().is_none());
        drop((b, c));
        assert!(workers.reserve().is_some());
    }
}

#[test]
fn dense_interchange_admits_late_visible_stops_before_padding_and_far_labels() {
    let mut list = Vec::with_capacity(3);
    for (key, visible, distance) in [(0,false,2.),(1,true,90.),(2,true,25.),(3,true,25.),(4,true,10.)] {
        Request::insert(&mut list, 3, visible, key, distance);
    }
    assert_eq!(list.iter().map(|r|r.key).collect::<Vec<_>>(), [4,2,3]);
    assert_eq!(list.capacity(), 3);
    let mut pool = Pool::new();
    pool.label_limit = 1;
    let first = pool.reserve(1, false).unwrap().unwrap();
    let decoder = first.0.clone();
    drop(first);
    assert!(pool.reserve(2, false).unwrap().is_none());
    drop(decoder);
    assert!(pool.reserve(2, false).unwrap().is_some());
}
