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
    navigation: &'a crate::navigation::Input,
    source_digest: [u8; 32],
    receipt: &'a Receipt,
    ticket: Ticket,
    tree_revision: u64,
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
        Ok(Self {
            world,
            navigation: prepared
                .navigation
                .as_ref()
                .expect("authenticated parking graph"),
            source_digest: prepared.source_digest,
            receipt,
            ticket,
            tree_revision: standing.revision(),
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
    pub fn current(self) -> bool {
        self.world
            .standing
            .as_ref()
            .is_some_and(|s| s.revision() == self.tree_revision)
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
    /// The Native environment retains its actual accepted geometry raster and
    /// overlays. This is intentionally not called an exact TS tileGrid receipt.
    pub fn native_solid(self, point: [f64; 2]) -> Result<bool> {
        ensure!(
            self.current() && point.into_iter().all(f64::is_finite),
            "parking current solid owner"
        );
        Ok(self.contains(point) && self.world.blocked(point[0], point[1]))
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
            if standing.down(i) {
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
                    if self.contains(p)
                        && !world.parking_base_blocked(p[0], p[1])
                        && standing.occupancy.contributions(p[0], p[1]) == 1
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
    world: Arc<crate::bounded::World>,
    navigation: crate::navigation::Input,
    receipt: Receipt,
    ticket: Ticket,
    source_digest: [u8; 32],
    tree_revision: u64,
    shelter_revision: Option<u64>,
    sign_revision:u64,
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
        })
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn page(&self) -> Page<'_> {
        Page {
            world: &self.world,
            navigation: &self.navigation,
            receipt: &self.receipt,
            ticket: self.ticket,
            source_digest: self.source_digest,
            tree_revision: self.tree_revision,
        }
    }
    pub fn current(&self) -> bool {
        self.page().current()
            && self.shelter_revision == self.world.shelters.as_ref().map(|s| s.revision())
            && self.sign_revision==self.world.traffic_sign_revision()
    }
    pub fn matches(&self, index: &Arc<MapIndex>, ticket: Ticket, prepared: &PreparedTile) -> bool {
        self.current()
            && ticket == self.ticket
            && self.source_digest == prepared.source_digest
            && Arc::ptr_eq(index, &self.world.index)
            && Arc::ptr_eq(&self.world, &prepared.world)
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
    ticket: Ticket,
    source_digest: [u8; 32],
    world: std::sync::Weak<crate::bounded::World>,
    receipt: std::sync::Weak<super::Snapshot>,
    tree_revision: u64,
    shelter_revision: Option<u64>,
    sign_revision:u64,
}
impl Home {
    pub fn stamp(&self) -> Result<Stamp> {
        ensure!(self.current(), "parking current accepted source stamp");
        Ok(Stamp {
            ticket: self.ticket,
            source_digest: self.source_digest,
            world: Arc::downgrade(&self.world),
            receipt: Arc::downgrade(&self.receipt.0),
            tree_revision: self.tree_revision,
            shelter_revision: self.shelter_revision,
            sign_revision:self.sign_revision,
        })
    }
}
impl Stamp {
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
            && prepared
                .parking
                .as_ref()
                .is_ok_and(|r| self.receipt.ptr_eq(&Arc::downgrade(&r.0)))
    }
    pub fn matches(&self, index: &Arc<MapIndex>, ticket: Ticket, prepared: &PreparedTile) -> bool {
        self.owns_payload(index, ticket, prepared)
            && prepared
                .world
                .standing
                .as_ref()
                .is_some_and(|s| s.revision() == self.tree_revision)
            && prepared.world.shelters.as_ref().map(|s| s.revision()) == self.shelter_revision
            && prepared.world.traffic_sign_revision()==self.sign_revision
    }
}
