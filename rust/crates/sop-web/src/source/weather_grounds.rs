//! Optional weather-only terrain/water projections, never Collision or Scene data.
use super::*;
use sop_world::bounded::{World, weather_projection::WeatherProjection};
use std::mem::size_of;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Key {
    pub tile: TileId,
    pub epoch: u64,
    pub serial: u64,
}
struct Donor {
    key: Key,
    input: [u8; 32],
    source: Weak<TileSources>,
    projection: Box<WeatherProjection>,
    loan: TemporaryCpu,
}
pub(crate) struct State {
    map: Weak<MapIndex>,
    scene_epoch: Option<u64>,
    epoch: u64,
    serial: u64,
    maximum: usize,
    wanted: Vec<TileId>,
    current: Vec<Donor>,
    pub wait: Option<&'static str>,
    pub error: Option<String>,
    order:Option<Arc<support::Order>>,
    tables: TemporaryCpu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorldOwner {
    Page(Ticket, [u8; 32]),
    Traffic(grounds::Key),
}
impl WorldOwner {
    pub fn tile(self) -> TileId {
        match self {
            Self::Page(t, _) => t.tile,
            Self::Traffic(k) => k.tile,
        }
    }
}
/// Borrow actual accepted Worlds first; a weather projection never becomes a
/// Ground/physics owner. Returned references cannot escape the current picture.
pub(crate) fn world<'a>(
    cache: &'a Cache<PreparedTile>,
    index: &Arc<MapIndex>,
    sources: &Arc<TileSources>,
    grounds: Option<&'a grounds::State>,
    tile: TileId,
) -> Option<(WorldOwner, &'a Arc<World>)> {
    if let Some(r) = cache
        .resident(tile)
        .filter(|r| matches!(r.readiness, Readiness::Coarse | Readiness::Fine))
        && let Some(p) = r.payload.as_ref().filter(|p| {
            Arc::ptr_eq(&p.world.index, index)
                && p.world.tiles.len() == 1
                && p.world.tiles[0].metadata.i == tile.0
                && p.world.tiles[0].metadata.j == tile.1
        })
    {
        return Some((WorldOwner::Page(r.ticket, p.source_digest), &p.world));
    }
    grounds?
        .world(index, sources, tile)
        .map(|(key, w)| (WorldOwner::Traffic(key), w))
}
impl State {
    pub fn new(cache: &Cache<PreparedTile>, index: &Arc<MapIndex>,order:Option<&Arc<support::Order>>) -> Result<Self> {
        ensure!(
            index.area == "ujezd" && index.tiles.len() == 25||index.area=="praha"&&order.is_some_and(|o|o.owns(cache,index)),
            "weather projection actual current browser map domain"
        );
        let maximum = index.tiles.len();
        let capacity=if order.is_some(){0}else{maximum};
        let tables = cache
            .reserve_temporary_cpu(
                size_of::<Self>()
                    + capacity * (size_of::<TileId>() + size_of::<Donor>())
                    + 2048
                    + size_of::<String>()
                    + size_of::<MapIndex>()
                    + 16,
            )
            .context("weather projection table prepayment")?;
        let mut wanted = Vec::new();
        wanted.try_reserve_exact(capacity)?;
        let mut current = Vec::new();
        current.try_reserve_exact(capacity)?;
        ensure!(
            wanted.capacity() == capacity && current.capacity() == capacity,
            "weather projection exact domain capacities"
        );
        Ok(Self {
            map: Arc::downgrade(index),
            scene_epoch: None,
            epoch: 1,
            serial: 0,
            maximum,
            wanted,
            current,
            wait: None,
            error: None,
            order:order.cloned(),
            tables,
        })
    }
    pub fn plan(
        &mut self,
        cache:&Cache<PreparedTile>,
        index: &Arc<MapIndex>,
        coverage: &Coverage,
        scene_epoch: Option<u64>,
        bounds: Option<[[f64; 2]; 2]>,
    ) -> Result<()> {
        ensure!(
            self.map.ptr_eq(&Arc::downgrade(index)),
            "weather projection same map"
        );
        if self.order.is_some(){return self.plan_local(cache,index,scene_epoch,bounds);}
        if self.scene_epoch != scene_epoch {
            self.epoch = self
                .epoch
                .checked_add(1)
                .context("weather projection epoch")?;
            self.scene_epoch = scene_epoch;
            self.current.clear();
            self.error = None;
        }
        self.wanted.clear();
        if let Some(b) = bounds {
            ensure!(
                b.iter().flatten().all(|v| v.is_finite()) && (0..2).all(|a| b[0][a] <= b[1][a]),
                "weather projection actual Source bounds"
            );
            for tile in index.tile_ids() {
                let a = index
                    .tile_bounds(tile)
                    .context("weather projection indexed bounds")?;
                if coverage.contains_tile(tile)
                    && b[1][0] >= a[0]
                    && b[1][1] >= a[1]
                    && b[0][0] < a[2]
                    && b[0][1] < a[3]
                {
                    ensure!(
                        self.wanted.len() < self.maximum,
                        "weather complete indexed union"
                    );
                    self.wanted.push(tile);
                }
            }
        }
        self.current.retain(|d| self.wanted.contains(&d.key.tile));
        Ok(())
    }
    fn plan_local(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,scene_epoch:Option<u64>,bounds:Option<[[f64;2];2]>)->Result<()>{
        let order=self.order.as_ref().context("actual ordered weather support")?;
        ensure!(order.owns(cache,index),"weather support same Cache/index order");
        let mut keys=support::Keys::new(cache)?;
        if let Some(bounds)=bounds{for tile in order.intersections(index,bounds)?{keys.push(cache,tile,self.maximum)?;}}
        let changed=self.scene_epoch!=scene_epoch;
        if !changed&&self.wanted==keys.values{return Ok(());}
        let epoch=if changed{self.epoch.checked_add(1).context("weather support epoch")?}else{self.epoch};
        let capacity=keys.values.capacity();
        ensure!(changed||self.current.iter().filter(|d|keys.values.contains(&d.key.tile)).count()<=capacity,"weather complete retained donor room");
        let bytes=size_of::<Self>().checked_add(capacity.checked_mul(size_of::<TileId>()+size_of::<Donor>()).context("weather table storage")?).and_then(|n|n.checked_add(2048+size_of::<String>()+size_of::<MapIndex>()+16)).context("weather support table quote")?;
        let extra=bytes.checked_sub(keys.loan.bytes()).context("weather staged key ownership")?;
        let mut tables=cache.reserve_temporary_cpu(extra).context("weather old/new donor tables prepayment")?;
        let mut current=Vec::new();current.try_reserve_exact(capacity)?;
        ensure!(current.capacity()==capacity,"weather exact donor capacity");
        let paid=keys.loan.bytes();keys.loan.move_bytes_to(&mut tables,paid)?;
        let wanted=std::mem::take(&mut keys.values);
        for donor in self.current.drain(..){if !changed&&wanted.contains(&donor.key.tile){current.push(donor);}}
        let old=std::mem::replace(&mut self.wanted,wanted);drop(old);
        let old=std::mem::replace(&mut self.current,current);drop(old);
        let old=std::mem::replace(&mut self.tables,tables);drop(old);
        self.epoch=epoch;self.scene_epoch=scene_epoch;if changed{self.error=None;}
        Ok(())
    }
    pub fn current(&self, key: Key) -> bool {
        key.epoch == self.epoch && self.wanted.contains(&key.tile)
    }
    pub fn next(
        &mut self,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        cache: &Cache<PreparedTile>,
        grounds: Option<&grounds::State>,
    ) -> Result<Option<Key>> {
        if self.error.is_some() {
            return Ok(None);
        }
        for &tile in &self.wanted {
            if world(cache, index, sources, grounds, tile).is_some()
                || self.projection(index, sources, tile).is_some()
            {
                continue;
            }
            self.serial = self
                .serial
                .checked_add(1)
                .context("weather projection request serial")?;
            return Ok(Some(Key {
                tile,
                epoch: self.epoch,
                serial: self.serial,
            }));
        }
        Ok(None)
    }
    pub fn projection(
        &self,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        tile: TileId,
    ) -> Option<(Key, &WeatherProjection)> {
        self.current
            .iter()
            .find(|d| {
                self.current(d.key)
                    && d.key.tile == tile
                    && d.projection.owns(index, tile)
                    && d.source.ptr_eq(&Arc::downgrade(sources))
            })
            .map(|d| (d.key, d.projection.as_ref()))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Real purpose/key/map/source/input and same-Cache publication proof"
    )]
    pub fn publish(
        &mut self,
        key: Key,
        index: &Arc<MapIndex>,
        sources: &Arc<TileSources>,
        projection: WeatherProjection,
        input: [u8; 32],
        mut loan: TemporaryCpu,
        cache: &Cache<PreparedTile>,
    ) -> Result<()> {
        ensure!(
            self.current(key)
                && projection.owns(index, key.tile)
                && cache.owns_temporary_cpu(&loan),
            "weather projection authenticated same-Cache owner"
        );
        let bytes = projection.retained_bytes()?;
        ensure!(
            bytes
                .checked_add(size_of::<WeatherProjection>())
                .is_some_and(|n| n <= loan.bytes()),
            "weather projection retained/boxing overlap invoice"
        );
        let slot = self.current.iter().position(|d| d.key.tile == key.tile);
        ensure!(
            slot.is_some() || self.current.len() < self.maximum,
            "weather complete donor capacity"
        );
        // Heavy World/IR/models died inside the real worker before this same loan shrinks.
        let projection = Box::new(projection);
        loan.shrink_to(bytes)?;
        let donor = Donor {
            key,
            input,
            source: Arc::downgrade(sources),
            projection,
            loan,
        };
        if let Some(i) = slot {
            self.current[i] = donor;
        } else {
            self.current.push(donor);
        }
        self.wait = None;
        Ok(())
    }
    /// Only these optional CPU projections can yield to real mandatory work;
    /// current accepted mist geometry and every actual Ground/Scene owner remain.
    pub fn release_for(
        &mut self,
        cache: &Cache<PreparedTile>,
        bytes: usize,
    ) -> Option<TemporaryCpu> {
        loop {
            if let Some(loan) = cache.reserve_temporary_cpu(bytes) {
                return Some(loan);
            }
            self.current.pop()?;
        }
    }
    pub fn fail(&mut self, error: &anyhow::Error) -> Result<()> {
        use std::fmt::Write;
        struct Text(String);
        impl std::fmt::Write for Text {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                if self.0.len() + s.len() > 1024 {
                    return Err(std::fmt::Error);
                }
                self.0.push_str(s);
                Ok(())
            }
        }
        let mut text = String::new();
        text.try_reserve_exact(1024)?;
        ensure!(
            text.capacity() == 1024,
            "weather diagnostic exact allocation"
        );
        let mut text = Text(text);
        if write!(&mut text, "{error:#}").is_err() {
            text.0.clear();
            text.0
                .push_str("weather projection worker failure exceeds bounded diagnostic");
        }
        self.error = Some(text.0);
        Ok(())
    }
    pub fn bytes(&self) -> usize {
        self.tables.bytes() + self.current.iter().map(|d| d.loan.bytes()).sum::<usize>()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"purpose":"weather_only","scene_epoch":self.scene_epoch,"epoch":self.epoch,"wanted":self.wanted,"capacity":self.maximum,"cpu_bytes":self.bytes(),"wait":self.wait,"error":self.error,"donors":self.current.iter().map(|d|serde_json::json!({"key":d.key,"input":d.input,"source_inputs":d.projection.source_inputs(),"bytes":d.loan.bytes()})).collect::<Vec<_>>()})
    }
}
