//! Borrowed actual tile owners for Native parking preparation. There is no
//! raster copy, ready-floor fallback, escaping Arc or actor allocation here.
use super::Receipt;
use crate::{MapIndex, streaming::Ticket, tile_job::PreparedTile};
use anyhow::{Context, Result, ensure};
use sop_core::{network::RawStreetEdge, tree_escape::Shape};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Page<'a> {
    world: &'a Arc<crate::bounded::World>,
    furniture: Option<&'a Arc<crate::native_benches::Receipt>>,
    navigation: &'a crate::navigation::Input,
    source_digest: [u8; 32],
    receipt: &'a Receipt,
    ticket: Ticket,
    tree_revision: u64,
    pristine:Option<&'a super::pristine::Pristine>,
}
impl<'a> Page<'a> {
    /// The host must supply its CURRENT cache ticket, not an earlier generation.
    /// Any requested physics source must authenticate the same World/map/
    /// digest, independently of render visibility or GPU upload. Unrequested
    /// far-tile IR is not required merely to create logical parking offers;
    /// actual local body admission still requires the current Scene source.
    pub fn from_prepared(
        index: &Arc<MapIndex>,
        ticket: Ticket,
        prepared: &'a PreparedTile,
    ) -> Result<Self> {
        let receipt = prepared
            .parking
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking input: {e}"))?;
        let world = &prepared.world;
        ensure!(
            ticket.generation > 0
                && ticket.tile == receipt.tile()
                && receipt.owns_index(index)
                && Arc::ptr_eq(index, &world.index)
                && prepared.source_digest != [0; 32]
                && receipt.bounds() == world.bounds
                && world.tiles.len() == 1
                && world.source_ground,
            "parking actual map/ticket/World source"
        );
        if let Some(physics) = prepared
            .physics
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking physics: {e}"))?
        {
            physics.check_world(index, world, ticket.tile, prepared.source_digest)?;
        }
        ensure!(
            world.standing_request == crate::standing_trees::Request::Requested,
            "parking actual standing recipe not requested"
        );
        let standing = world
            .standing
            .as_ref()
            .context("parking actual standing recipe preparing")?;
        prepared
            .navigation
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking actual graph: {e}"))?;
        let furniture = prepared.benches.as_ref()
            .map_err(|e| anyhow::anyhow!("parking furniture: {e}"))?.as_ref();
        if let Some(grid) = furniture {
            ensure!(grid.tile()==ticket.tile && grid.source_digest()==prepared.source_digest
                && grid.owns(world,grid.catalogue()), "parking furniture owner");
        }
        Ok(Self {
            furniture,
            world,
            navigation: prepared
                .navigation
                .as_ref()
                .expect("authenticated parking graph"),
            source_digest: prepared.source_digest,
            receipt,
            ticket,
            tree_revision: standing.occupancy_revision(),
            pristine:None,
        })
    }
    pub fn ticket(self) -> Ticket {
        self.ticket
    }
    pub fn source_digest(self) -> [u8; 32] {
        self.source_digest
    }
    pub fn receipt(self) -> &'a Receipt {
        self.receipt
    }
    pub fn world(self) -> &'a Arc<crate::bounded::World> {
        self.world
    }
    pub fn navigation(self) -> &'a crate::navigation::Input {
        self.navigation
    }
    pub fn candidate_epoch(self)->Option<u32>{self.pristine.map(|p|p.epoch())}
    pub fn current(self) -> bool {
        if let Some(p)=self.pristine{return p.owns(self.world);}
        self.world
            .standing
            .as_ref()
            .is_some_and(|s| s.occupancy_revision() == self.tree_revision)
    }
    pub fn contains(self, point: [f64; 2]) -> bool {
        let b = self.receipt.bounds();
        point.into_iter().all(f64::is_finite)
            && point[0] >= b[0]
            && point[0] < b[2]
            && point[1] >= b[1]
            && point[1] < b[3]
    }
    /// Source parking receives shade.sample AFTER its kerb/road/grade wrappers.
    /// Use the same accepted Native terrain, never the pre-kerb lamp sampler.
    pub fn height(self, point: [f64; 2]) -> Result<f64> {
        ensure!(
            self.current()
                && point.into_iter().all(f64::is_finite)
                && point[0] >= self.receipt.bounds()[0] - 5.
                && point[0] <= self.receipt.bounds()[2] + 5.
                && point[1] >= self.receipt.bounds()[1] - 5.
                && point[1] <= self.receipt.bounds()[3] + 5.,
            "parking current terrain owner"
        );
        let height = self.world.parking_source_height(point[0], point[1]);
        ensure!(height.is_finite(), "parking actual terrain preparing");
        Ok(height)
    }
    // tiles.ts parks against the worker grid before detachment and before
    // presentation. A published/visible bench list would be too late.
    fn furnished(self, [x,y]: [f64;2])->bool {
        self.furniture.is_some_and(|grid| grid.parking_solid(x,y))
    }
    /// The Native environment retains its actual accepted geometry raster and
    /// overlays. This is intentionally not called an exact TS tileGrid receipt.
    pub fn native_solid(self, point: [f64; 2]) -> Result<bool> {
        ensure!(
            self.current() && point.into_iter().all(f64::is_finite),
            "parking current solid owner"
        );
        Ok(self.contains(point) && (self.furnished(point) || self.pristine.map_or_else(
            ||self.world.placement_raw(point[0],point[1],0)!=0,
            |p|p.blocked(self.world,point[0],point[1]))))
    }
    pub fn drive(self) -> &'a [RawStreetEdge] {
        &self.navigation.drive
    }
    pub fn walk(self) -> &'a [RawStreetEdge] {
        &self.navigation.walk
    }
    /// Source stampTrunks' actual snapped obstacle circles, and only trees with
    /// an exclusively owned empty-base cell. Aliased trunkCells values are
    /// visited once per actual tree. Existing contribution counters avoid a
    /// second raster or pairwise scan of all trees.
    pub fn visit_trunks(self, mut each: impl FnMut(Shape) -> Result<()>) -> Result<()> {
        ensure!(self.current(), "parking trunk revision changed");
        let world = &self.world;
        let standing = world
            .standing
            .as_ref()
            .expect("authenticated parking standing");
        let b = self.receipt.bounds();
        let mut work = 0usize;
        for (i, matrix) in standing.instances.matrices.iter().enumerate() {
            if self.pristine.is_none()&&standing.down(i) {
                continue;
            }
            let x = f64::from(matrix[12]);
            let y = -f64::from(matrix[14]);
            let radius = 0.35
                + 0.06
                    * crate::source_math::hypot3([
                        f64::from(matrix[0]),
                        f64::from(matrix[1]),
                        f64::from(matrix[2]),
                    ]);
            let col = ((x - b[0]) * 2.).floor();
            let row = ((b[3] - y) * 2.).floor();
            let shape = Shape {
                x: (col + 0.5) / 2. + b[0],
                y: b[3] - (row + 0.5) / 2.,
                radius: radius + std::f64::consts::FRAC_1_SQRT_2 / 2.,
            };
            let extent = (radius * 2.).ceil() as i32;
            ensure!((0..=64).contains(&extent), "parking actual trunk radius");
            let mut exposed = false;
            'cells: for j in -extent..=extent {
                for k in -extent..=extent {
                    work = work.checked_add(1).context("parking trunk work overflow")?;
                    ensure!(work <= 2_000_000, "parking actual trunk work bound");
                    if crate::source_math::hypot2(f64::from(j), f64::from(k)) > radius * 2. {
                        continue;
                    }
                    let p = [shape.x + f64::from(k) / 2., shape.y - f64::from(j) / 2.];
                    if self.contains(p) && !self.furnished(p)
                        && !if self.pristine.is_some(){world.parking_pristine_base_blocked(p[0],p[1])}else{world.parking_base_blocked(p[0],p[1])}
                        && self.pristine.map_or_else(||standing.occupancy.contributions(p[0],p[1]),|fresh|fresh.trunks.contributions(p[0],p[1])) == 1
                    {
                        exposed = true;
                        break 'cells;
                    }
                }
            }
            if exposed {
                each(shape)?;
            }
        }
        ensure!(self.current(), "parking trunk revision changed");
        Ok(())
    }
}

/// Charged immutable worker pin. Native reserves pin_bytes BEFORE this
/// clones any Arc/input, and retains that credit through publication/cancel.
pub struct Home {
    furniture: Option<Arc<crate::native_benches::Receipt>>,
    world: Arc<crate::bounded::World>,
    navigation: crate::navigation::Input,
    receipt: Receipt,
    ticket: Ticket,
    source_digest: [u8; 32],
    tree_revision: u64,
    shelter_revision: Option<u64>,
    sign_revision:u64,
    pristine:Option<Box<super::pristine::Pristine>>,
    bytes: usize,
}
impl Home {
    pub fn pin_bytes(prepared: &PreparedTile) -> Result<usize> {
        let receipt = prepared
            .parking
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking input: {e}"))?;
        let navigation = prepared
            .navigation
            .as_ref()
            .map_err(|e| anyhow::anyhow!("parking graph: {e}"))?;
        crate::streaming::checked_bytes([
            std::mem::size_of::<Self>(),
            prepared.ground_world_pin_bytes(),
            prepared.benches.as_ref().map_err(|e| anyhow::anyhow!("parking furniture: {e}"))?
                .as_ref().map_or(0, |grid| grid.retained_bytes()),
            receipt.retained_bytes(),
            navigation.retained_bytes(),
        ])
    }
    pub fn pin(
        index: &Arc<MapIndex>,
        ticket: Ticket,
        prepared: &PreparedTile,
        available: usize,
    ) -> Result<Self> {
        let page = Page::from_prepared(index, ticket, prepared)?;
        let bytes = Self::pin_bytes(prepared)?;
        ensure!(bytes <= available, "parking prepaid home worker pin");
        Ok(Self {
            furniture: page.furniture.cloned(),
            world: Arc::clone(page.world),
            navigation: crate::navigation::Input {
                drive: page.navigation.drive.clone(),
                walk: page.navigation.walk.clone(),
            },
            receipt: Receipt(Arc::clone(&page.receipt.0)),
            ticket,
            source_digest: page.source_digest,
            tree_revision: page.tree_revision,
            shelter_revision: page.world.shelters.as_ref().map(|s| s.revision()),
            sign_revision:page.world.traffic_sign_revision(),
            bytes,
            pristine:None,
        })
    }
    pub fn pristine_pin_bytes(prepared:&PreparedTile)->Result<usize>{Self::pin_bytes(prepared)?.checked_add(super::pristine::Pristine::BYTES).context("parking pristine pin bytes")}
    pub fn pin_pristine(index:&Arc<MapIndex>,epoch:u32,ticket:Ticket,prepared:&PreparedTile,available:usize)->Result<Self>{
        let bytes=Self::pristine_pin_bytes(prepared)?;ensure!(available>=bytes,"parking prepaid complete pristine candidate pin");
        let mut home=Self::pin(index,ticket,prepared,available)?;
        home.pristine=Some(Box::new(super::pristine::Pristine::prepare(&home.world,epoch,super::pristine::Pristine::BYTES)?));home.bytes=bytes;Ok(home)
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn page(&self) -> Page<'_> {
        Page {
            furniture: self.furniture.as_ref(),
            world: &self.world,
            navigation: &self.navigation,
            receipt: &self.receipt,
            ticket: self.ticket,
            source_digest: self.source_digest,
            tree_revision: self.tree_revision,
            pristine:self.pristine.as_deref(),
        }
    }
    pub fn current(&self) -> bool {
        self.page().current()
            && (self.pristine.is_some()||(self.shelter_revision == self.world.shelters.as_ref().map(|s| s.revision())&&self.sign_revision==self.world.traffic_sign_revision()))
    }
    pub fn matches(&self, index: &Arc<MapIndex>, ticket: Ticket, prepared: &PreparedTile) -> bool {
        self.current()
            && ticket == self.ticket
            && self.source_digest == prepared.source_digest
            && Arc::ptr_eq(index, &self.world.index)
            && Arc::ptr_eq(&self.world, &prepared.world)
            && prepared.benches.as_ref().is_ok_and(|grid| match (&self.furniture,grid) {
                (Some(a),Some(b))=>Arc::ptr_eq(a,b), (None,None)=>true, _=>false,
            })
            && prepared
                .parking
                .as_ref()
                .is_ok_and(|r| self.receipt.same_owner(r))
    }
}

/// Publication witness; it does not pin an obsolete World after a cold job.
/// The host retains its actual accepted support tickets until actor handoff.
/// Later tree/shelter changes do not regenerate already-created parked cars.
pub struct Stamp {
    furniture: Option<std::sync::Weak<crate::native_benches::Receipt>>,
    catalogue: Option<std::sync::Weak<crate::native_bins::Catalogue>>,
    map:std::sync::Weak<MapIndex>,
    json_sha256:[u8;32],
    ticket: Ticket,
    source_digest: [u8; 32],
    world: std::sync::Weak<crate::bounded::World>,
    receipt: std::sync::Weak<super::Snapshot>,
    tree_revision: u64,
    shelter_revision: Option<u64>,
    sign_revision:u64,
    candidate_epoch:Option<u32>,
}
impl Home {
    pub fn stamp(&self) -> Result<Stamp> {
        ensure!(self.current(), "parking current accepted source stamp");
        Ok(Stamp {
            furniture: self.furniture.as_ref().map(Arc::downgrade),
            catalogue: self.furniture.as_ref().map(|grid| Arc::downgrade(grid.catalogue())),
            map:Arc::downgrade(&self.world.index),
            json_sha256:self.receipt.json_sha256(),
            ticket: self.ticket,
            source_digest: self.source_digest,
            world: Arc::downgrade(&self.world),
            receipt: Arc::downgrade(&self.receipt.0),
            tree_revision: self.tree_revision,
            shelter_revision: self.shelter_revision,
            sign_revision:self.sign_revision,
            candidate_epoch:self.pristine.as_ref().map(|p|p.epoch()),
        })
    }
}
impl Stamp {
    /// A real SAME-cache replacement plus identical authenticated Source input,
    /// never a bare generation retarget. No parked constructor/ID is repeated.
    pub fn follow_published(&mut self,index:&Arc<MapIndex>,cache:&crate::streaming::Cache<PreparedTile>,replacement:&crate::streaming::Replacement)->Result<bool>{
        if self.ticket==replacement.next(){return Ok(true);}
        if self.ticket!=replacement.old(){return Ok(false);}
        ensure!(cache.replacement_published(replacement)&&self.map.ptr_eq(&Arc::downgrade(index)),"parking actual same-cache/map source replacement");
        let prepared=cache.resident(replacement.next().tile).filter(|r|r.ticket==replacement.next()).and_then(|r|r.payload.as_ref()).context("parking replacement current payload")?;
        let page=Page::from_prepared(index,replacement.next(),prepared)?;
        ensure!(page.source_digest==self.source_digest&&page.receipt.json_sha256()==self.json_sha256,"parking replacement changed actual Source recipe");
        ensure!(match (&self.catalogue,page.furniture) {
            (Some(a),Some(grid))=>a.ptr_eq(&Arc::downgrade(grid.catalogue())),
            (None,None)=>true, _=>false,
        }, "parking replacement changed furniture catalogue");
        self.furniture=page.furniture.map(Arc::downgrade);
        self.ticket=replacement.next();self.world=Arc::downgrade(page.world);self.receipt=Arc::downgrade(&page.receipt.0);
        self.tree_revision=page.tree_revision;self.shelter_revision=page.world.shelters.as_ref().map(|s|s.revision());self.sign_revision=page.world.traffic_sign_revision();Ok(true)
    }
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn owns_payload(
        &self,
        index: &Arc<MapIndex>,
        ticket: Ticket,
        prepared: &PreparedTile,
    ) -> bool {
        self.ticket == ticket
            && self.source_digest == prepared.source_digest
            && Arc::ptr_eq(index, &prepared.world.index)
            && self.world.ptr_eq(&Arc::downgrade(&prepared.world))
            && prepared.benches.as_ref().is_ok_and(|grid| match (&self.furniture,grid) {
                (Some(a),Some(b))=>a.ptr_eq(&Arc::downgrade(b)), (None,None)=>true, _=>false,
            })
            && prepared
                .parking
                .as_ref()
                .is_ok_and(|r| self.receipt.ptr_eq(&Arc::downgrade(&r.0)))
    }
    pub fn matches(&self, index: &Arc<MapIndex>, ticket: Ticket, prepared: &PreparedTile) -> bool {
        self.owns_payload(index, ticket, prepared)
            && (self.candidate_epoch.is_some()||(prepared
                .world
                .standing
                .as_ref()
                .is_some_and(|s| s.occupancy_revision() == self.tree_revision)
            && prepared.world.shelters.as_ref().map(|s| s.revision()) == self.shelter_revision&&prepared.world.traffic_sign_revision()==self.sign_revision))
    }
}
