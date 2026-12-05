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
const READ: usize = 512 * 1024;
const NEIGHBORS: usize = 9;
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
struct Raw {
    tile: TileId,
    bytes: Vec<u8>,
}
pub(crate) struct Work {
    pub key: Key,
    pub home: Home,
    index: Arc<MapIndex>,
    source: Assets,
    posts: Vec<Post>,
    pub post_stamp: u64,
    night: bool,
    graph: GraphBudget,
    cancel: Arc<AtomicBool>,
    permit: Arc<TemporaryCpu>,
    extra: [Option<TemporaryCpu>; 2],
    raw: Vec<Raw>,
    buses: Option<Vec<u8>>,
}
pub(crate) struct Start {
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
pub(crate) struct Completed {
    pub key: Key,
    pub home: Home,
    pub post_stamp: u64,
    pub output: producer::Output,
    permit: Arc<TemporaryCpu>,
    extra: [Option<TemporaryCpu>; 2],
}
/// A data-dependent credit wait is not a permanent source error or a new
/// constructor attempt. No tile RNG has been consumed at this boundary.
pub(crate) enum ResultKind {
    Complete(Completed),
    MoreCredit { work: Work, bytes: usize },
    Failed { key: Key, error: String },
}
impl Work {
    /// Encoded neighbors, their typed original parking/navigation cohorts and
    /// existing metadata peak are all covered before the first read/parse.
    /// Actual constructor bounds are derived before RNG; MoreCredit retains
    /// this exact home/JSON/post choice while Main obtains the extra loan.
    pub fn initial_credit(home_bytes: usize, post_bytes: usize) -> Result<usize> {
        sop_world::streaming::checked_bytes([
            home_bytes,
            post_bytes,
            size_of::<Self>(),
            NEIGHBORS * size_of::<Raw>(),
            NEIGHBORS * READ * 2,
            BUS_READ * 2,
            32 * 1024 * 1024,
            NEIGHBORS * READ * 32,
            BUS_READ * 32,
        ])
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
            graph,
            cancel,
            permit,
        } = start;
        ensure!(
            epoch > 0 && serial > 0 && home.current() && home.page().receipt().owns_index(&index),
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
            graph,
            cancel,
            permit,
            extra: [None, None],
            raw,
            buses: None,
        })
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
    pub async fn read(mut self) -> Result<Self> {
        ensure!(!self.cancelled(), "parking Source job cancelled");
        let dynamic = self.source.dynamic_country().is_some()
            && (-1..=1).any(|di| {
                (-1..=1).any(|dj| {
                    let Some((i, j)) = self
                        .key
                        .tile
                        .0
                        .checked_add(di)
                        .zip(self.key.tile.1.checked_add(dj))
                    else {
                        return false;
                    };
                    let t = TileId(i, j);
                    self.index.contains_tile(t)
                        && (!self.index.tiles.iter().any(|p| {
                            i64::from(p[0]) == i64::from(t.0) && i64::from(p[1]) == i64::from(t.1)
                        }) || self
                            .index
                            .countryside
                            .as_ref()
                            .is_some_and(|c| c.partial(t.0, t.1)))
                })
            });
        // Metadata32M intentionally strips lots/buildings/rails. Full parking
        // must use the existing genuinely paid full-DTO worker scope instead.
        let scoped = if dynamic {
            Some(self.source.scoped_country(
                self.index.clone(),
                self.key.tile,
                self.cancel.clone(),
                crate::assets::dynamic_country::Credit::Worker(self.permit.as_ref()),
            )?)
        } else {
            None
        };
        for di in -1..=1 {
            for dj in -1..=1 {
                let tile = TileId(
                    self.key
                        .tile
                        .0
                        .checked_add(di)
                        .context("parking neighbor i overflow")?,
                    self.key
                        .tile
                        .1
                        .checked_add(dj)
                        .context("parking neighbor j overflow")?,
                );
                if !self.index.contains_tile(tile) {
                    continue;
                }
                ensure!(!self.cancelled(), "parking adjacent source read cancelled");
                let path = format!("tiles/{}_{}.json", tile.0, tile.1);
                let bytes = match &scoped {
                    Some(source) => source.read_bounded(&path, READ).await?,
                    None => self.source.read_bounded(&path, READ).await?,
                };
                ensure!(
                    bytes.capacity() <= READ * 2 + 1024,
                    "parking bounded adjacent read allocation"
                );
                self.raw.push(Raw { tile, bytes });
            }
        }
        self.buses = optional(&self.source, "buses.json", BUS_READ).await?;
        ensure!(!self.cancelled(), "parking completed source read cancelled");
        drop(scoped);
        Ok(self)
    }
    fn used_inputs(
        &self,
        metadata: &[Metadata],
        zones: &parking_inputs::stops::Zones,
    ) -> Result<usize> {
        sop_world::streaming::checked_bytes([
            self.home.bytes(),
            size_of::<Self>(),
            self.posts.capacity() * size_of::<Post>(),
            self.raw.capacity() * size_of::<Raw>(),
            self.raw.iter().map(|r| r.bytes.capacity()).sum(),
            self.buses.as_ref().map_or(0, Vec::capacity),
            metadata.len() * size_of::<Metadata>(),
            metadata.iter().map(Metadata::retained_bytes).sum(),
            zones.retained_bytes(),
        ])
    }
    fn prepare(&self) -> Result<producer::Output> {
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
        let mut metadata = Vec::new();
        metadata.try_reserve_exact(self.raw.len())?;
        let mut used = base + metadata.capacity() * size_of::<Metadata>();
        for r in &self.raw {
            let m = Metadata::prepare_checked(
                &self.index,
                r.tile,
                &r.bytes,
                self.bytes()
                    .checked_sub(used)
                    .context("parking adjacent typed credit")?,
                &|| self.cancelled(),
            )?;
            if r.tile == self.key.tile {
                ensure!(
                    m.receipt.json_sha256() == self.home.page().receipt().json_sha256(),
                    "parking home/neighbor actual JSON revision"
                );
            }
            used = used
                .checked_add(m.retained_bytes())
                .context("parking adjacent typed overlap")?;
            metadata.push(m);
        }
        let zones = if let Some(bytes) = &self.buses {
            parking_inputs::stops::Zones::prepare(
                &self.index,
                bytes,
                self.bytes()
                    .checked_sub(used)
                    .context("parking bus parsed credit")?,
            )?
        } else {
            parking_inputs::stops::Zones::absent(&self.index)
        };
        let mut neighbors = Neighborhood::new(self.key.tile);
        for m in &metadata {
            neighbors.insert(Neighbor::metadata(m))?;
        }
        let used = self.used_inputs(&metadata, &zones)?;
        let result = producer::prepare(
            producer::Frame {
                home: &self.home,
                index: &self.index,
                neighbors: &neighbors,
                posts: &self.posts,
                zones: &zones,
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
        result
    }
    pub fn run(self) -> ResultKind {
        match self.prepare() {
            Ok(output) => ResultKind::Complete(Completed {
                key: self.key,
                home: self.home,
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
                } else {
                    ResultKind::Failed {
                        key: self.key,
                        error: format!("{e:#}"),
                    }
                }
            }
        }
    }
}

async fn optional(source: &Assets, path: &str, limit: usize) -> Result<Option<Vec<u8>>> {
    match source.read_bounded(path, limit).await {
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
    pub home: Home,
    pub post_stamp: u64,
    pub output: producer::Output,
    _credit: [Option<TemporaryCpu>; 3],
}
impl Completed {
    pub fn retain(self) -> Result<Recipe> {
        let Self {
            key,
            home,
            post_stamp,
            output,
            permit,
            mut extra,
        } = self;
        let mut credit = [
            Some(
                Arc::try_unwrap(permit)
                    .map_err(|_| anyhow::anyhow!("parking completed worker still borrowed"))?,
            ),
            extra[0].take(),
            extra[1].take(),
        ];
        let mut needed = sop_world::streaming::checked_bytes([
            home.bytes(),
            output.cars.retained_bytes(),
            size_of::<Recipe>(),
        ])?;
        ensure!(
            credit
                .iter()
                .flatten()
                .map(TemporaryCpu::bytes)
                .sum::<usize>()
                >= needed,
            "parking retained completed recipe credit"
        );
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
            home,
            post_stamp,
            output,
            _credit: credit,
        })
    }
    pub fn key(&self) -> &Key {
        &self.key
    }
}
