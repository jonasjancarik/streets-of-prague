//! Paid Source per-tile parking cold job. This owns authentic encoded/typed
//! inputs and returns fresh canonical Car data, never a body or second mover.
use crate::assets::Assets;
use anyhow::{Context, Result, ensure};
use sop_core::network::GraphBudget;
use sop_world::{
    MapIndex,
    parking_inputs::{
        self,
        context::Home,
        neighbors::{Metadata, Neighbor, Neighborhood},
        producer::{self, Post},
    },
    streaming::{TemporaryCpu, TileId},
};
use std::{
    mem::size_of,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
// This is an aggregate worker/escaping-owner invoice, not one decoded tile.
// Every JSON/World keeps its existing individual read/decoded guard. The host
// reserves this WHOLE amount in the same Cache ledger before any allocation.
fn checked_loan_bytes(parts:impl IntoIterator<Item=usize>,available:usize)->Result<usize>{
    let bytes=parts.into_iter().try_fold(0usize,|sum,n|sum.checked_add(n).context("parking aggregate byte count overflow"))?;
    ensure!(bytes<=available,"parking aggregate exceeds actual worker/retained loan");Ok(bytes)
}
const ORDINARY_READ: usize = 512 * 1024;
const READ: usize = sop_world::tile_job::physics_budget::METADATA;
const NEIGHBORS: usize = 9;
const ENCODED_POOL: usize = NEIGHBORS * (ORDINARY_READ * 2 + 1024);

/// Charge actual Vec capacity from the shared cohort before the next
/// read. Leave room for the transport's final growth and EOF check.
fn next_read_limit(held: usize) -> Result<usize> {
    let room = ENCODED_POOL.checked_sub(held).context("parking encoded cohort exhausted")?;
    let limit = room.saturating_sub(1024) / 2;
    ensure!(limit > 0, "parking adjacent transport exhausted");
    Ok(limit.min(READ))
}

fn adjacent_limit(raw: &[Raw]) -> Result<usize> {
    next_read_limit(checked_loan_bytes(raw.iter().map(|r| r.bytes.capacity()), ENCODED_POOL)?)
}
const BUS_READ: usize = sop_world::bus_service::READ_LIMIT;
#[derive(Clone)]
pub(crate) struct Key {
    pub epoch: u32,
    pub serial: u64,
    pub tile: TileId,
    map: Weak<MapIndex>,
}
impl Key {
    pub fn owns(&self, epoch: u32, index: &Arc<MapIndex>) -> bool {
        self.epoch == epoch && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn same(&self, other: &Self) -> bool {
        self.epoch == other.epoch
            && self.serial == other.serial
            && self.tile == other.tile
            && self.map.ptr_eq(&other.map)
    }
}
#[path="native_parking_reuse.rs"]
mod reuse;
pub(crate) use reuse::Previous;
// Immutable stop geometry can cross parking jobs. Each worker still
// reads the current optional source, including absence and parse failures.
pub(crate) struct PaidZones {
    zones: parking_inputs::stops::Zones,
    credit: TemporaryCpu,
}
impl PaidZones {
    fn matches(&self, map: &Arc<MapIndex>, bytes: &[u8], permit: &TemporaryCpu) -> bool {
        self.credit.same_cache_as(permit)
            && self.zones.owns(map)
            && self.zones.source_digest() == sop_world::asset_hash::sha256(bytes)
    }

    fn retain<T>(
        cache: &sop_world::streaming::Cache<T>,
        zones: parking_inputs::stops::Zones,
    ) -> Option<Arc<Self>> {
        let bytes = zones.retained_bytes().checked_add(size_of::<Self>() + 64)?;
        let credit = cache.reserve_temporary_cpu(bytes)?;
        Some(Arc::new(Self { zones, credit }))
    }
}
struct Raw {
    tile: TileId,
    bytes: Vec<u8>,
}
pub(crate) struct Work {
    terraces:sop_world::terraces::Parking,
    pub key: Key,
    pub home: Home,
    index: Arc<MapIndex>,
    source: Assets,
    posts: Vec<Post>,
    pub post_stamp: u64,
    night: bool,
    graph: GraphBudget,
    cancel: Arc<AtomicBool>,
    raw: Vec<Raw>,
    pub previous:Option<Previous>,
    decoded:Vec<Metadata>,
    buses: Option<Vec<u8>>,
    pub zones: Option<Arc<PaidZones>>,
    permit: Arc<TemporaryCpu>,
    extra: [Option<TemporaryCpu>; 2],
}
pub(crate) struct Start {
    pub terraces:sop_world::terraces::Parking,
    pub epoch: u32,
    pub serial: u64,
    pub home: Home,
    pub index: Arc<MapIndex>,
    pub source: Assets,
    pub snapshot: crate::native_parking_context::Snapshot,
    pub night: bool,
    pub graph: GraphBudget,
    pub cancel: Arc<AtomicBool>,
    pub permit: Arc<TemporaryCpu>,
}
pub(crate) struct Failure {
    pub key: Key,
    pub error: String,
    pub retired: bool,
    _permit: Arc<TemporaryCpu>,
    _extra: [Option<TemporaryCpu>; 2],
}
pub(crate) struct Completed {
    pub key: Key,
    pub home: Home,
    pub posts: Vec<Post>,
    pub post_stamp: u64,
    pub output: producer::Output,
    fresh_zones: Option<parking_inputs::stops::Zones>,
    decoded:Vec<Metadata>,
    permit: Arc<TemporaryCpu>,
    extra: [Option<TemporaryCpu>; 2],
}
/// A data-dependent credit wait is not a permanent source error or a new
/// constructor attempt. No tile RNG has been consumed at this boundary.
pub(crate) enum ResultKind {
    Complete(Completed),
    MoreCredit { work: Work, bytes: usize },
    GraphCredit { work: Work },
    Failed(Failure),
}
impl ResultKind {
    // Keep the paid bank local to this completion event. A queued credit
    // waiter must never compete for memory with its own optional acceleration.
    pub fn take_retry_inputs(&mut self) -> Option<Previous> {
        match self {
            Self::MoreCredit { work, .. } => work.previous.take(),
            _ => None,
        }
    }
    pub fn key(&self)->&Key{match self{
        Self::Complete(done)=>done.key(),
        Self::MoreCredit{work,..}|Self::GraphCredit{work}=>&work.key,
        Self::Failed(done)=>&done.key,
    }}
}
impl Work {
    /// Fund the bounded encoded reads and existing generator peak first.
    /// Typed DTO overlap is quoted from the SAME actual bytes before parsing.
    /// Actual constructor bounds are derived before RNG; MoreCredit retains
    /// this exact home/JSON/post choice while Main obtains the extra loan.
    pub fn initial_credit(home_bytes: usize, post_bytes: usize) -> Result<usize> {
        checked_loan_bytes([
            home_bytes,
            post_bytes,
            size_of::<Self>() + size_of::<ResultKind>() + 1024 + size_of::<[usize;8]>(),
            NEIGHBORS * size_of::<Raw>(),
            ENCODED_POOL,
            BUS_READ * 2 + 1024,
            32 * 1024 * 1024,
        ],sop_world::tile_job::physics_budget::WORKER_BYTES)
    }
    fn typed_credit(base:usize,lengths:impl IntoIterator<Item=usize>,bus:Option<usize>)->Result<usize>{
        let mut bytes=base.checked_add(32*1024*1024).context("parking typed staging overflow")?;
        for (count,length) in lengths.into_iter().enumerate(){
            ensure!(length<=READ && count<NEIGHBORS,"parking actual typed input bounds");
            bytes=bytes.checked_add(length.checked_mul(32).context("parking typed DTO bound overflow")?)
                .and_then(|n|n.checked_add(size_of::<Metadata>())).context("parking typed cohort overflow")?;
        }
        if let Some(length)=bus{bytes=bytes.checked_add(parking_inputs::stops::Zones::preparation_bytes(length)?).context("parking bus typed overlap")?;}
        checked_loan_bytes([bytes],sop_world::tile_job::physics_budget::WORKER_BYTES)
    }
    pub fn new(start: Start) -> Result<Self> {
        let Start {
            epoch,
            serial,
            home,
            index,
            source,
            snapshot,
            night,
            terraces,
            graph,
            cancel,
            permit,
        } = start;
        ensure!(
            epoch > 0 && serial > 0 && home.current() && home.page().receipt().owns_index(&index)
                && snapshot.candidate_epoch==home.page().candidate_epoch()
                && snapshot.candidate_epoch.is_none_or(|e|e==epoch),
            "parking actual cold source scope"
        );
        let posts_bytes = snapshot.posts.capacity() * size_of::<Post>()
            + size_of::<crate::native_parking_context::Snapshot>();
        ensure!(
            Self::initial_credit(home.bytes(), posts_bytes)? <= permit.bytes(),
            "parking prepaid complete cold job"
        );
        let mut raw = Vec::new();
        raw.try_reserve_exact(NEIGHBORS)?;
        let key = Key {
            epoch,
            serial,
            tile: home.page().ticket().tile,
            map: Arc::downgrade(&index),
        };
        Ok(Self {
            key,
            home,
            index,
            source,
            posts: snapshot.posts,
            post_stamp: snapshot.stamp,
            night,
            terraces,
            graph,
            cancel,
            permit,
            extra: [None, None],
            raw,
            previous:None,
            decoded:Vec::new(),
            buses: None,
            zones: None,
        })
    }
    pub fn join_credit(&self)->Arc<TemporaryCpu>{self.permit.clone()}
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire) || !self.home.current()
    }
    pub fn bytes(&self) -> usize {
        self.permit.bytes()
            + self
                .extra
                .iter()
                .flatten()
                .map(TemporaryCpu::bytes)
                .sum::<usize>()
    }
    /// Keep the original Arc loan/worker slot alive. These two sequential
    /// increases are the typed-JSON phase and actual constructor phase; no
    /// additional workers or attempts are admitted by extending this owner.
    pub fn add_credit(&mut self, permit: TemporaryCpu, required: usize) -> Result<()> {
        ensure!(
            !self.cancelled()
                && self
                    .bytes()
                    .checked_add(permit.bytes())
                    .is_some_and(|n| n >= required),
            "parking same-job additional credit"
        );
        let slot = self
            .extra
            .iter_mut()
            .find(|p| p.is_none())
            .context("parking cold phase credit slots exhausted")?;
        *slot = Some(permit);
        Ok(())
    }
    // A local home, all adjacent files and the optional bus input already
    // share one worker loan. Keep that loan through the last read and run
    // the constructor on this same blocking lane. No publication here.
    pub fn local(&self) -> bool {
        matches!(self.source, Assets::Local(_))
    }
    fn read_local(&mut self) -> Result<()> {
        let _phase = crate::native_cpu_phase("parking_worker_local_read");
        let Assets::Local(root) = &self.source else { anyhow::bail!("non-local parking read"); };
        ensure!(!self.cancelled(), "parking Source job cancelled");
        for tile in adjacent(&self.index, self.key.tile) {
            let tile = tile?;
            ensure!(!self.cancelled(), "parking adjacent source read cancelled");
            let path = format!("tiles/{}_{}.json", tile.0, tile.1);
            let bytes = local_bytes(root, &path, adjacent_limit(&self.raw)?)?;
            self.raw.push(Raw { tile, bytes });
        }
        ensure!(!self.cancelled(), "parking bus read cancelled");
        self.buses = optional_bytes(local_bytes(root, "buses.json", BUS_READ))?;
        ensure!(!self.cancelled(), "parking completed source read cancelled");
        Ok(())
    }
    pub fn run_local(mut self) -> ResultKind {
        match self.read_local() {
            Ok(()) => self.run(),
            Err(e) => ResultKind::Failed(self.failure(e)),
        }
    }
    async fn read_inner(&mut self, scratch: Option<&TemporaryCpu>) -> Result<()> {
        ensure!(!self.cancelled(), "parking Source job cancelled");
        let dynamic = self.source.dynamic_country().is_some()
            && self.source.needs_country_worker(self.key.tile);
        // Metadata32M intentionally strips lots/buildings/rails. Full parking
        // must use the existing genuinely paid full-DTO worker scope instead.
        let scoped = if dynamic {
            Some(self.source.scoped_country(
                self.index.clone(),
                self.key.tile,
                self.cancel.clone(),
                crate::assets::dynamic_country::Credit::Worker(self.permit.as_ref()),
            )?.with_scratch(scratch)?)
        } else {
            None
        };
        for tile in adjacent(&self.index, self.key.tile) {
            let tile = tile?;
            ensure!(!self.cancelled(), "parking adjacent source read cancelled");
            let path = format!("tiles/{}_{}.json", tile.0, tile.1);
            let limit = adjacent_limit(&self.raw)?;
            let bytes = match &scoped {
                Some(source) => source.read_bounded(&path, limit).await?,
                None => self.source.read_bounded(&path, limit).await?,
            };
            ensure!(
                bytes.capacity() <= limit * 2 + 1024,
                "parking bounded adjacent read allocation"
            );
            self.raw.push(Raw { tile, bytes });
        }
        self.buses = optional(&self.source, "buses.json", BUS_READ).await?;
        ensure!(!self.cancelled(), "parking completed source read cancelled");
        drop(scoped);
        Ok(())
    }
    pub fn country_scratch<T>(&self, cache: &sop_world::streaming::Cache<T>) -> Option<TemporaryCpu> {
        self.source.country_scratch(cache, self.key.tile)
    }
    pub async fn read(mut self, scratch: Option<TemporaryCpu>) -> Result<Self, Failure> {
        match self.read_inner(scratch.as_ref()).await {
            Ok(()) => Ok(self),
            Err(error) => Err(self.failure(error)),
        }
    }
    fn failure(self, error: anyhow::Error) -> Failure {
        use std::fmt::Write;
        struct Text(String);
        impl std::fmt::Write for Text {
            fn write_str(&mut self, text: &str) -> std::fmt::Result {
                let mut n = (1024 - self.0.len()).min(text.len());
                while !text.is_char_boundary(n) {
                    n -= 1;
                }
                self.0.push_str(&text[..n]);
                Ok(())
            }
        }
        let mut text = Text(String::with_capacity(1024));
        let _ = write!(&mut text, "{error:#}");
        Failure {
            retired: self.cancelled(),
            key: self.key,
            error: text.0,
            _permit: self.permit,
            _extra: self.extra,
        }
    }
    fn used_inputs(
        &self,
        metadata: &[Metadata],
        zones: &parking_inputs::stops::Zones,
    ) -> Result<usize> {
        checked_loan_bytes([
            self.home.bytes(),
            size_of::<Self>(),
            self.posts.capacity() * size_of::<Post>(),
            self.raw.capacity() * size_of::<Raw>(),
            self.raw.iter().map(|r| r.bytes.capacity()).sum(),
            self.buses.as_ref().map_or(0, Vec::capacity),
            std::mem::size_of_val(metadata),
            metadata.iter().map(Metadata::retained_bytes).sum(),
            zones.retained_bytes(),
        ],self.bytes())
    }
    fn prepare(&mut self) -> Result<(producer::Output, Option<parking_inputs::stops::Zones>)> {
        let decode = crate::native_cpu_phase("parking_worker_inputs");
        ensure!(!self.cancelled(), "parking Source preparation cancelled");
        let base = self.home.bytes()
            + size_of::<Self>()
            + self.posts.capacity() * size_of::<Post>()
            + self.raw.capacity() * size_of::<Raw>()
            + self.raw.iter().map(|r| r.bytes.capacity()).sum::<usize>()
            + self.buses.as_ref().map_or(0, Vec::capacity);
        ensure!(
            base < self.bytes(),
            "parking actual retained source input invoice"
        );
        // This is the existing maximal per-byte DTO/parser allowance, now
        // applied to the authenticated bytes actually read. No typed allocation
        // or Source constructor/RNG occurs before this same-job credit barrier.
        let hit = self.zones.as_ref().filter(|z| self.buses.as_ref()
            .is_some_and(|bytes| z.matches(&self.index, bytes, &self.permit)));
        let parse = self.buses.as_ref().filter(|_| hit.is_none());
        let needed=Self::typed_credit(base,self.raw.iter().map(|r|r.bytes.len()),parse.map(Vec::len))?;
        if needed>self.bytes(){
            // The host can still fund this exact read in its completion event.
            return Err(producer::NeedCredit{bytes:needed}.into());
        }
        // Keep Source i-major/j-minor order even if the previous job used a
        // different centre. Transfer only after funding the full cold path.
        // On a constructor credit retry the identical bytes are still owned.
        let mut used = base + self.raw.len() * size_of::<Metadata>();
        if self.decoded.is_empty() {
            let mut previous=self.previous.take();
            self.decoded.try_reserve_exact(self.raw.len())?;
            ensure!(self.decoded.capacity()==self.raw.len(),"parking typed row storage");
            for r in &self.raw {
                ensure!(!self.cancelled(),"parking adjacent preparation cancelled");
                let available=self.bytes().checked_sub(used).context("parking adjacent typed credit")?;
                let m=match previous.as_mut().and_then(|bank|bank.take(&self.index,r,&self.permit,available)){
                    Some(m)=>m,
                    None=>Metadata::prepare_checked(&self.index,r.tile,&r.bytes,available,&|| self.cancelled())?,
                };
                if r.tile == self.key.tile {
                    ensure!(
                        m.receipt.json_sha256() == self.home.page().receipt().json_sha256(),
                        "parking home/neighbor actual JSON revision"
                    );
                }
                used=used.checked_add(m.retained_bytes()).context("parking adjacent typed overlap")?;
                self.decoded.push(m);
            }
        } else {
            ensure!(self.decoded.len()==self.raw.len(),"parking incomplete retry cohort");
            for m in &self.decoded {
                used=used.checked_add(m.retained_bytes()).context("parking retry overlap")?;
            }
        }
        let metadata=&self.decoded;
        let fresh = if let Some(bytes) = parse {
            Some(parking_inputs::stops::Zones::prepare(
                &self.index,
                bytes,
                self.bytes()
                    .checked_sub(used)
                    .context("parking bus parsed credit")?,
            )?)
        } else { None };
        let absent = parking_inputs::stops::Zones::absent(&self.index);
        let zones = fresh.as_ref().or_else(||hit.map(|z| &z.zones)).unwrap_or(&absent);
        let mut neighbors = Neighborhood::new(self.key.tile);
        for m in metadata {
            neighbors.insert(Neighbor::metadata(m))?;
        }
        let used = self.used_inputs(metadata, zones)?;
        drop(decode);
        let _constructor = crate::native_cpu_phase("parking_worker_constructor");
        let result = producer::prepare(
            producer::Frame {
                terraces:&self.terraces,
                home: &self.home,
                index: &self.index,
                neighbors: &neighbors,
                posts: &self.posts,
                zones,
                graph_budget: &self.graph,
                night: self.night,
            },
            self.bytes()
                .checked_sub(used)
                .context("parking final source constructor credit")?,
        );
        if let Err(e) = &result
            && let Some(need) = e.downcast_ref::<producer::NeedCredit>()
        {
            return Err(producer::NeedCredit {
                bytes: used + need.bytes,
            }
            .into());
        }
        ensure!(
            !self.cancelled(),
            "parking prepared Source result cancelled"
        );
        Ok((result?, fresh))
    }
    pub fn run(mut self) -> ResultKind {
        match self.prepare() {
            Ok((output, fresh_zones)) => ResultKind::Complete(Completed {
                fresh_zones,
                decoded:self.decoded,
                key: self.key,
                home: self.home,
                posts: self.posts,
                post_stamp: self.post_stamp,
                output,
                permit: self.permit,
                extra: self.extra,
            }),
            Err(e) => {
                if let Some(credit) = e.downcast_ref::<producer::NeedCredit>() {
                    ResultKind::MoreCredit {
                        bytes: credit.bytes,
                        work: self,
                    }
                } else if e.chain().any(|cause| {
                    matches!(
                        cause.downcast_ref::<sop_core::network::NetworkError>(),
                        Some(sop_core::network::NetworkError::Limit(
                            "retained graph budget"
                        ))
                    )
                }) {
                    ResultKind::GraphCredit { work: self }
                } else {
                    ResultKind::Failed(self.failure(e))
                }
            }
        }
    }
}

fn adjacent(index: &MapIndex, centre: TileId) -> impl Iterator<Item=Result<TileId>> + '_ {
    (-1..=1).flat_map(move |di| (-1..=1).map(move |dj| (di,dj)))
        .filter_map(move |(di,dj)| {
            let Some(i) = centre.0.checked_add(di) else { return Some(Err(anyhow::anyhow!("parking neighbor i overflow"))); };
            let Some(j) = centre.1.checked_add(dj) else { return Some(Err(anyhow::anyhow!("parking neighbor j overflow"))); };
            let tile = TileId(i,j);
            index.contains_tile(tile).then_some(Ok(tile))
        })
}
fn local_bytes(root: &std::path::Path, path: &str, limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    ensure!(limit <= sop_world::MAX_ASSET_BYTES, "asset byte limit exceeds world budget");
    sop_world::validate_path(path)?;
    let file = std::fs::File::open(root.join(path)).with_context(|| format!("read {}",root.join(path).display()))?;
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "asset exceeds byte budget: {path}");
    ensure!(bytes.capacity() <= limit * 2 + 1024, "parking bounded local allocation");
    Ok(bytes)
}
async fn optional(source: &Assets, path: &str, limit: usize) -> Result<Option<Vec<u8>>> {
    optional_bytes(source.read_bounded(path, limit).await)
}
fn optional_bytes(result: Result<Vec<u8>>) -> Result<Option<Vec<u8>>> {
    match result {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error)
            if error.chain().any(|e| {
                e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    || e.downcast_ref::<reqwest::Error>()
                        .is_some_and(|e| e.status() == Some(reqwest::StatusCode::NOT_FOUND))
            }) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
/// A completed recipe returns the cold worker slot without refunding its real
/// retained data. It retains SAME cache credit through publication/retirement.
pub(crate) struct Recipe {
    pub key: Key,
    pub stamp: parking_inputs::context::Stamp,
    pub post_stamp: u64,
    pub output: producer::Output,
    _credit: [Option<TemporaryCpu>; 3],
}
impl Completed {
    pub fn take_previous<T>(&mut self, cache:&sop_world::streaming::Cache<T>)->Option<Previous>{
        Previous::retain(cache,std::mem::take(&mut self.decoded))
    }
    pub fn take_zones<T>(&mut self, cache: &sop_world::streaming::Cache<T>) -> Option<Arc<PaidZones>> {
        PaidZones::retain(cache, self.fresh_zones.take()?)
    }
    pub fn retain(self) -> Result<Recipe> {
        let Self {
            key,
            home,
            posts,
            post_stamp,
            output,
            fresh_zones,
            decoded,
            permit,
            mut extra,
        } = self;
        drop(decoded);
        drop(fresh_zones);
        let mut credit = [
            Some(
                Arc::try_unwrap(permit)
                    .map_err(|_| anyhow::anyhow!("parking completed worker still borrowed"))?,
            ),
            extra[0].take(),
            extra[1].take(),
        ];
        let available=credit.iter().flatten().try_fold(0usize,|sum,p|sum.checked_add(p.bytes()).context("parking completed loan overflow"))?;
        let mut needed = checked_loan_bytes([
            output.cars.retained_bytes(),
            size_of::<Recipe>(),
        ],available)?;
        ensure!(
            credit
                .iter()
                .flatten()
                .map(TemporaryCpu::bytes)
                .sum::<usize>()
                >= needed,
            "parking retained completed recipe credit"
        );
        let stamp = home.stamp()?;
        drop(home);
        drop(posts);
        for item in &mut credit {
            if let Some(p) = item {
                let retained = needed.min(p.bytes());
                p.shrink_to(retained)?;
                needed -= retained;
                if retained == 0 {
                    *item = None;
                }
            }
        }
        Ok(Recipe {
            key,
            stamp,
            post_stamp,
            output,
            _credit: credit,
        })
    }
    pub fn key(&self) -> &Key {
        &self.key
    }
}

impl Failure {
    pub fn worker_join(key:Key,credit:Arc<TemporaryCpu>)->Self{
        Self{key,error:"actual Source parking CPU worker join failed".into(),retired:false,_permit:credit,_extra:[None,None]}
    }
}
#[cfg(test)]
mod worker_invoice_tests{
    use super::*;
    #[test]
    fn complete_parking_worker_quote_keeps_the_single_tile_guard_and_real_loan(){
        let worker=sop_world::tile_job::physics_budget::WORKER_BYTES;
        // The read phase fits the real captured191,245,600B headroom. It
        // grants no right to parse nine maximal DTOs or consume constructor RNG.
        let quote=Work::initial_credit(4*1024*1024,0).unwrap();
        assert!(quote<64*1024*1024);
        assert!(quote<191_245_600);
        let typed=Work::typed_credit(quote,[ORDINARY_READ;NEIGHBORS],Some(BUS_READ)).unwrap();
        assert!(typed>256*1024*1024 && typed<=worker);
        assert!(sop_world::streaming::checked_bytes([typed]).is_err(),"individual decoded-tile guard stays unchanged");
        let smaller=Work::typed_credit(quote,[16*1024;NEIGHBORS],Some(64*1024)).unwrap();
        assert!(smaller<191_245_600 && smaller<typed);
        assert!(Work::typed_credit(quote,[ORDINARY_READ+1, 180_000],None).is_ok());
        assert_eq!(next_read_limit(0).unwrap(),READ);
        assert_eq!(next_read_limit(ENCODED_POOL-2*ORDINARY_READ-1024).unwrap(),ORDINARY_READ);
        assert!(next_read_limit(ENCODED_POOL).is_err());
        assert!(Work::typed_credit(quote,[READ+1],None).is_err());
        assert!(Work::typed_credit(quote,[1;NEIGHBORS+1],None).is_err());
        assert_eq!(checked_loan_bytes([quote-1,1],quote).unwrap(),quote);
        assert!(checked_loan_bytes([quote,1],quote).is_err(),"actual retained loan cannot be exceeded");
        assert!(Work::initial_credit(worker,0).is_err(),"qualified384MiB worker cap stays unchanged");
        assert!(checked_loan_bytes([usize::MAX,1],usize::MAX).is_err());
    }
    #[test]
    fn production_stop_geometry_reuse_requires_same_cache_index_and_input() {
        use sop_world::streaming::{Budget, Cache};
        let root = std::path::PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC")
            .unwrap_or_else(|| format!("{}/../../../public", env!("CARGO_MANIFEST_DIR")).into()))
            .join("data/praha_now");
        let raw = std::fs::read(root.join("index.json")).unwrap();
        let index = Arc::new(MapIndex::decode(&raw).unwrap());
        let other = Arc::new(MapIndex::decode(&raw).unwrap());
        let mut input = std::fs::read(root.join("buses.json")).unwrap();
        let quote = parking_inputs::stops::Zones::preparation_bytes(input.len()).unwrap();
        let make = || Cache::<()>::new(Budget {tiles:49,jobs:2,cpu_bytes:128*1024*1024,gpu_bytes:1024*1024}).unwrap();
        let cache = make();
        let permit = cache.reserve_temporary_cpu(quote).unwrap();
        let started = std::time::Instant::now();
        let zones = parking_inputs::stops::Zones::prepare(&index, &input, quote).unwrap();
        let cold = started.elapsed();
        assert!(zones.count() > 0);
        let paid = PaidZones::retain(&cache, zones).unwrap();
        let started = std::time::Instant::now();
        assert!(paid.matches(&index, &input, &permit));
        eprintln!("Prague stops {} cold {:?} authenticated {:?} retained {}B", paid.zones.count(), cold, started.elapsed(), paid.credit.bytes());
        assert!(!paid.matches(&other, &input, &permit));
        assert!(!paid.matches(&index, &input, &make().reserve_temporary_cpu(1).unwrap()));
        input.push(b' ');
        assert!(!paid.matches(&index, &input, &permit));
        let in_flight = paid.clone();
        let charged = paid.credit.bytes();
        drop(paid);
        assert_eq!(cache.counts().cpu_bytes, quote + charged);
        drop(in_flight);
        assert_eq!(cache.counts().cpu_bytes, quote);
    }

    #[tokio::test]
    async fn local_parking_matches_ordered_async_bytes_and_limits() -> Result<()> {
        let root=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from)
            .unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"))
            .join("data/praha_now");
        let assets=Assets::Local(root.clone());
        let index=MapIndex::decode(&std::fs::read(root.join("index.json"))?)?;
        let mut elapsed=[std::time::Duration::ZERO;2];
        let mut total=0;
        for centre in [TileId(50,58),TileId(55,54),TileId(55,58)] {
            let ids=adjacent(&index,centre).collect::<Result<Vec<_>>>()?;
            assert_eq!(ids.len(),9);
            assert!(ids.windows(2).all(|p|(p[0].0,p[0].1)<(p[1].0,p[1].1)));
            let files=ids.iter().map(|t|(format!("tiles/{}_{}.json",t.0,t.1),READ))
                .chain(std::iter::once(("buses.json".to_owned(),BUS_READ)));
            for (file,limit) in files {
                for round in 0..2 {
                    let before=std::time::Instant::now();
                    let a=assets.read_bounded(&file,limit).await?;
                    let split=std::time::Instant::now();
                    let b=local_bytes(&root,&file,limit)?;
                    let end=std::time::Instant::now();
                    assert_eq!(a,b);
                    if round==1 {elapsed[0]+=split-before;elapsed[1]+=end-split;total+=b.len();}
                }
            }
        }
        eprintln!("parking 3 ordered neighborhoods {total} bytes async/local {elapsed:?}");
        assert!(local_bytes(&root,"tiles/55_58.json",1).is_err());
        assert!(local_bytes(&root,"../index.json",READ).is_err());
        assert!(optional_bytes(local_bytes(&root,"absent-parking-file.json",READ))?.is_none());
        assert!(optional_bytes(local_bytes(&root,"buses.json",1)).is_err());
        Ok(())
    }

    #[test]
    fn actual_private_parking_homes_survive_credit_retry_and_reject_obsolete_completion(){
        parking_publication_fixture("ujezd_now", [2, 1], false);
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    #[ignore = "requires SOP_SURVEY_DATA pointing to assembled December Prague with technicalLots"]
    fn prague_parking_rejects_replaced_result_and_newly_occupied_space() {
        parking_publication_fixture("praha_now", [60, 62], true);
    }

    fn parking_publication_fixture(map: &str, origin: [i32; 2], check_replacement: bool) {
        use sop_world::{AssetSource,tile_job::TileBytes,tile_sources::TileSources,streaming::{Budget,Cache,Demand,Ticket}};
        use std::{future::Future,task::{Context as TaskContext,Poll,Waker}};
        struct Files(std::path::PathBuf);
        impl AssetSource for Files{
            async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
            async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
        }
        fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("immediate real file fixture")}}
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let files = if check_replacement {
            Files(std::env::var_os("SOP_SURVEY_DATA").expect("assembled Prague survey").into())
        } else {
            Files(public.join("data").join(map))
        };
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let sources=Arc::new(ready(TileSources::fetch(&files)).unwrap());
        let mut cache=Cache::new(Budget{tiles:49,jobs:2,cpu_bytes:768*1024*1024,gpu_bytes:512*1024*1024}).unwrap();
        let [x, y] = origin;
        let tiles=[TileId(x,y),TileId(x,y+1)];
        cache.reconcile(tiles.map(|tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        let build = |id| {
            let bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap()
                .with_source_ground()
                .with_standing_request(sop_world::standing_trees::Request::Requested);
            let bytes = if check_replacement {
                bytes.with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            } else { bytes };
            bytes.build_with_sources(index.clone(), Some(sources.clone())).unwrap()
        };
        for ticket in cache.requests() {
            let tile = build(ticket.tile);
            let bytes = tile.cpu_budget_bytes;
            assert!(cache.finish(ticket, Ok((tile, bytes))));
        }
        let graph=GraphBudget::new(sop_core::network::GraphLimits::default());
        let target=[(x as f64+0.5)*index.tile-index.origin[0],(y as f64+0.5)*index.tile-index.origin[1]];
        let mut keep=[None;49];for (out,tile) in keep.iter_mut().zip(tiles){*out=Some(tile);}
        let mut cohort=crate::native_parking_cohort::Cohort::live(&index,&cache,&graph,(2,target,false,851),&[None;49],&keep).unwrap().unwrap();
        let mut claimed=[None;49];
        assert!(crate::streaming::claim_parking_sources(&cache,&index,&mut claimed,cohort.tickets()).unwrap());
        assert_eq!(claimed.iter().flatten().count(),2);
        let ticket=cohort.next().unwrap();let tile=cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
        let snapshot=crate::native_parking_context::Snapshot{candidate_epoch:None,posts:Vec::new(),stamp:0};
        let post_bytes=std::mem::size_of_val(&snapshot)+snapshot.posts.capacity()*size_of::<Post>();
        let home_bytes=Home::pin_bytes(tile).unwrap();let initial=Work::initial_credit(home_bytes,post_bytes).unwrap();
        let underpaid=Work::initial_credit(home_bytes,0).unwrap();
        assert_eq!(initial-underpaid,post_bytes,"even an empty post vector retains its actual Snapshot header");
        eprintln!("actual parking fixture paid Snapshot={post_bytes}B; initial={initial}B; former underpayment={underpaid}B");
        let permit=Arc::new(cache.reserve_temporary_cpu(initial).unwrap());
        let home=Home::pin(&index,ticket,tile,home_bytes).unwrap();
        let work=Work::new(Start{terraces:Default::default(),epoch:2,serial:852,home,index:index.clone(),source:Assets::new(&files.0.to_string_lossy()).unwrap(),snapshot,night:false,graph:graph.clone(),cancel:Arc::new(AtomicBool::new(false)),permit:permit.clone()}).unwrap();
        let key=work.key.clone();cohort.begin(&work,&index).unwrap();
        let lengths=tiles.map(|t|std::fs::metadata(files.0.join(format!("tiles/{}_{}.json",t.0,t.1))).unwrap().len()as usize);
        let required=Work::typed_credit(initial,lengths,None).unwrap();assert!(required>initial);
        cohort.finish(ResultKind::MoreCredit{work,bytes:required},&index,&cache,None,&graph).unwrap();
        assert_eq!(cohort.needed_cpu(),Some(required-initial));
        let headroom=cache.cpu_headroom();
        let other=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        assert!(cohort.resume_cpu_if_funded(&other,&cache).unwrap().is_none());
        assert_eq!(cache.cpu_headroom(),headroom);
        let pressure=cache.reserve_temporary_cpu(headroom).unwrap();
        assert!(cohort.resume_cpu_if_funded(&index,&cache).unwrap().is_none());
        assert_eq!(cohort.needed_cpu(),Some(required-initial));
        drop(pressure);
        let retry=cohort.resume_cpu_if_funded(&index,&cache).unwrap().unwrap();
        assert_eq!(cache.cpu_headroom(),headroom-(required-initial));
        assert!(retry.key.same(&key));
        assert!(cohort.resume_cpu_if_funded(&index,&cache).unwrap().is_none());
        assert!(cohort.owns_pending(&key,&index));
        assert_eq!(cohort.needed_cpu(),None);
        assert_eq!(cohort.status()["wait"],"actual Source parked-car source worker");
        // Both the active input and the earlier/next private home remain CPU
        // demand, independently of any main/GPU interest.
        cache.reconcile(claimed.iter().flatten().map(|t|Demand{tile:t.tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        assert!(cohort.tickets_current(&cache));for t in claimed.iter().flatten(){let r=cache.resident(t.tile).unwrap();assert_eq!(r.ticket,*t);assert!(r.cpu_required());}
        let previous=claimed;let wrong=Ticket{generation:ticket.generation+1,..ticket};
        assert!(crate::streaming::claim_parking_sources(&cache,&index,&mut claimed,&[wrong]).is_err());assert_eq!(claimed,previous);
        let mut obsolete=key.clone();obsolete.serial+=1;assert!(!obsolete.same(&key));assert!(!key.owns(3,&index));
        let cancel=retry.cancel_flag();let joined=retry.join_credit();
        cohort.yield_required_world();assert!(cancel.load(Ordering::Acquire));
        crate::streaming::claim_parking_sources(&cache,&index,&mut claimed,&[]).unwrap();
        let late=ResultKind::Failed(Failure::worker_join(key.clone(),joined.clone()));
        assert!(late.key().same(&key));
        assert!(!cohort.owns_pending(late.key(),&index),"the App must discard this result before probing any current posts or wires");
        cohort.finish(late,&index,&cache,None,&graph).unwrap();
        assert!(!cohort.owns_pending(&key,&index));assert!(cohort.error.is_none());
        let before=cache.counts().cpu_bytes;drop(retry);assert_eq!(cache.counts().cpu_bytes,before-(required-initial),"only dropped extra payload refunds; escaped original loan remains");
        drop(permit);assert!(joined.bytes()>=initial);drop(joined);
        #[cfg(feature="rapier-physics")]
        {
            assert!(cohort.after_join(ticket.tile,&index,2,&cache).is_none());
            let tile=cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
            let home=Home::pin(&index,ticket,tile,home_bytes).unwrap();
            let snapshot=crate::native_parking_context::Snapshot{candidate_epoch:None,posts:Vec::new(),stamp:0};
            let permit=Arc::new(cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WORKER_BYTES).unwrap());
            let work=Work::new(Start{terraces:Default::default(),epoch:2,serial:cohort.next_serial().unwrap(),home,index:index.clone(),source:Assets::new(&files.0.to_string_lossy()).unwrap(),snapshot,night:false,graph:graph.clone(),cancel:Arc::new(AtomicBool::new(false)),permit}).unwrap();
            cohort.begin(&work,&index).unwrap();
            assert!(work.local());
            cohort.finish(work.run_local(),&index,&cache,Some(true),&graph).unwrap();
            let next=cohort.after_join(ticket.tile,&index,2,&cache).unwrap();
            assert_eq!(next,cohort.tickets()[1]);
            assert!(!cohort.ready());
            assert!(cohort.after_join(next.tile,&index,2,&cache).is_none());
            assert!(cohort.after_join(ticket.tile,&other,2,&cache).is_none());
            assert!(cohort.after_join(ticket.tile,&index,3,&cache).is_none());

        }
        #[cfg(feature="rapier-physics")]
        if check_replacement {
            let next = cohort.next().unwrap();
            // A real worker has completed but its result is still in the
            // event queue. Publish a new generation before delivering it.
            let prepare = |cache: &Cache<sop_world::tile_job::PreparedTile>, ticket: Ticket, serial| {
                let tile = cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
                let home = Home::pin(&index, ticket, tile, Home::pin_bytes(tile).unwrap()).unwrap();
                let snapshot = crate::native_parking_context::Snapshot {
                    candidate_epoch: None, posts: Vec::new(), stamp: 0,
                };
                let permit = Arc::new(cache.reserve_temporary_cpu(
                    sop_world::tile_job::physics_budget::WORKER_BYTES).unwrap());
                Work::new(Start {
                    terraces: Default::default(), epoch: 2, serial, home, index: index.clone(),
                    source: Assets::new(&files.0.to_string_lossy()).unwrap(), snapshot,
                    night: false, graph: graph.clone(), cancel: Arc::new(AtomicBool::new(false)), permit,
                }).unwrap()
            };
            let old = prepare(&cache, next, cohort.next_serial().unwrap());
            let cancelled = old.cancel_flag();
            cohort.begin(&old, &index).unwrap();
            let late = old.run_local();
            assert!(matches!(&late, ResultKind::Complete(_)));
            let replacement = cache.begin_replacement(next, 0).unwrap();
            let updated = build(next.tile);
            let bytes = updated.cpu_budget_bytes;
            let previous = cache.prepare_replacement(&replacement, bytes, 0).unwrap().publish(updated);
            cohort.follow_published(&cache, &replacement).unwrap();
            drop(previous);
            assert!(cancelled.load(Ordering::Acquire));
            cohort.finish(late, &index, &cache, Some(true), &graph).unwrap();
            assert_eq!(cohort.next(), Some(replacement.next()));
            assert_eq!(cohort.recipes().count(), 1);
            let fresh = prepare(&cache, replacement.next(), cohort.next_serial().unwrap());
            cohort.begin(&fresh, &index).unwrap();
            let result = fresh.run_local();
            cohort.finish(result, &index, &cache, Some(true), &graph).unwrap();
            assert!(cohort.ready() && cohort.tickets_current(&cache));

            // Move the occupancy probe into a real generated space at
            // publication, after preparation but before allocating live IDs.
            let positions = |c: &crate::native_parking_cohort::Cohort| c.recipes()
                .flat_map(|r| r.output.cars.cars.iter().map(|p| [p.car.x, p.car.y]))
                .collect::<Vec<_>>();
            let before = positions(&cohort);
            let car = *before.first().expect("real generated parking space");
            // Withhold only the far corner of this actual car's support.
            // No contact, or a now-loaded floor, must clear the request.
            struct Street(Option<[f64; 2]>);
            impl sop_core::play::Ground for Street {
                fn ready(&self, x: f64, y: f64) -> bool { self.0 != Some([x, y]) }
                fn height(&self, _: f64, _: f64) -> f64 { 0. }
                fn solid(&self, _: f64, _: f64) -> bool { false }
            }
            let p = cohort.recipes().flat_map(|r| &r.output.cars.cars).next().unwrap();
            let bounds = sop_core::play::native_car::readiness_region(&p.car, 0.05).unwrap();
            let gap = Street(Some(bounds[1]));
            let h = p.ground;
            let prop = |c: &sop_core::driving::Car, z| Ok([c.x, c.y] == car && z == h);
            assert_eq!(cohort.contact_ground(&gap, |_, _| Ok(false)).unwrap(), None);
            assert_eq!(cohort.contact_ground(&gap, prop).unwrap(), Some(bounds));
            assert_eq!(cohort.contact_ground(&Street(None), prop).unwrap(), None);
            assert_eq!(before, positions(&cohort));
            cohort.skip_occupied(|near| near(car));
            assert_eq!(cohort.contact_ground(&gap, prop).unwrap(), None);
            let after = positions(&cohort);
            assert!(!after.contains(&car));
            assert!(!after.is_empty() && after.len() < before.len());
            assert_eq!(after, before.into_iter().filter(|p| after.contains(p)).collect::<Vec<_>>());
            cohort.skip_occupied(|near| near(car));
            assert_eq!(after, positions(&cohort));
        }
        cache.reconcile([]).unwrap();assert!(!cohort.tickets_current(&cache),"real retirement still invalidates an obsolete choice");
    }

}
