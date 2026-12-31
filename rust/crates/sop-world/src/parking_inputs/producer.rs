//! Complete Source parked-Car producer over an authenticated real home World
//! plus JSON-only adjacent inputs. No IDs, bodies, session RNG or GPU ownership.
use super::{
    clearance,
    context::{Home, Page},
    demand,
    neighbors::Neighborhood,
    obstacles, offers, placement, stops,
};
use crate::MapIndex;
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveGraph, GraphBudget},
    tree_escape::Shape,
};
use std::{mem::size_of, sync::Arc};
/// Actual standing post point/radius snapshot from the current host producers.
/// The snapshot's source revisions are checked again by Native before publish.
#[derive(Clone, Copy, Debug)]
pub struct Post {
    pub point: [f64; 2],
    pub radius: f64,
}
/// Extents of actual worker coordinates, including posts beyond their
/// authoring tile. Removal and repair only change the live narrow phase.
pub struct PostBounds {
    lo: [f32; 2],
    hi: [f32; 2],
}
impl PostBounds {
    pub(crate) fn empty() -> Self {
        Self { lo: [f32::INFINITY; 2], hi: [f32::NEG_INFINITY; 2] }
    }
    pub(crate) fn include(&mut self, xy: [f32; 2]) -> Result<()> {
        ensure!(xy.into_iter().all(f32::is_finite), "nonfinite standing post");
        for (i, v) in xy.into_iter().enumerate() {
            self.lo[i] = self.lo[i].min(v);
            self.hi[i] = self.hi[i].max(v);
        }
        Ok(())
    }
    /// Closed map-coordinate bounds of all pivots, including off-tile posts.
    pub fn region(&self) -> Option<[[f64; 2]; 2]> {
        (self.lo[0] <= self.hi[0]).then(|| [self.lo.map(f64::from), self.hi.map(f64::from)])
    }
    pub fn overlaps(&self, region: [[f64; 2]; 2]) -> bool {
        (0..2).all(|i| f64::from(self.lo[i]) <= region[1][i] && f64::from(self.hi[i]) >= region[0][i])
    }
}
pub fn touches(car: &Car, post: Post) -> bool {
    let (c, s) = (car.h.cos(), car.h.sin());
    let dx = post.point[0] - car.x;
    let dy = post.point[1] - car.y;
    let d = car.dimensions();
    let x = (dx * c + dy * s).abs() - d.length / 2. - 0.15;
    let y = (-dx * s + dy * c).abs() - d.width / 2. - 0.15;
    crate::source_math::hypot2(x.max(0.), y.max(0.)) < post.radius
}
struct Environment<'a> {
    terraces:&'a crate::terraces::Parking,
    home: Page<'a>,
    obstacles: &'a [Shape],
    posts: &'a [Post],
    zones: &'a stops::Zones,
    index: &'a Arc<MapIndex>,
}
impl placement::Environment for Environment<'_> {
    fn terrace(&self,p:[f64;2])->bool{self.terraces.near(p)}
    fn inside(&self, p: [f64; 2]) -> bool {
        self.home.contains(p)
    }
    fn solid(&mut self, p: [f64; 2]) -> Result<bool> {
        if !self.home.contains(p) {
            return Ok(false);
        }
        Ok(self.home.native_solid(p)?
            || obstacles::passage(self.home.receipt().inputs(), p)
            || self.zones.forbidden(self.index, p)?)
    }
    fn height(&mut self, p: [f64; 2]) -> Result<f64> {
        self.home.height(p)
    }
    fn posts_clear(&mut self, car: &Car) -> Result<bool> {
        let d = car.dimensions();
        let bound = (d.length + d.width) / 2. + 2. * 0.15 + 1.;
        Ok(!self.posts.iter().any(|&p| {
            let reach = bound + p.radius;
            (car.x - p.point[0]).abs() <= reach
                && (car.y - p.point[1]).abs() <= reach
                && touches(car, p)
        }))
    }
    fn obstacles(&self) -> &[Shape] {
        self.obstacles
    }
    fn current(&self) -> bool {
        self.home.current() && self.zones.owns(self.index)
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Counts {
    pub offers: usize,
    pub lot_offers: usize,
    pub accepted: usize,
    pub four_wheel: usize,
    pub moto: usize,
    pub pavement: usize,
    pub draws: u64,
    pub prepared_bytes: usize,
    pub shared_graph_bytes: usize,
}
/// A real data-dependent refusal BEFORE constructor/RNG. The Native cold
/// owner may acquire this credit and retry the unchanged unpublished inputs.
#[derive(Debug)]
pub struct NeedCredit {
    pub bytes: usize,
}
impl std::fmt::Display for NeedCredit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "parking actual constructor credit: {}", self.bytes)
    }
}
impl std::error::Error for NeedCredit {}
pub struct Output {
    pub cars: placement::Prepared,
    pub counts: Counts,
}
pub struct Frame<'a> {
    pub terraces:&'a crate::terraces::Parking,
    pub home: &'a Home,
    pub index: &'a Arc<MapIndex>,
    pub neighbors: &'a Neighborhood<'a>,
    pub posts: &'a [Post],
    pub zones: &'a stops::Zones,
    pub graph_budget: &'a GraphBudget,
    pub night: bool,
}
/// `available` excludes the already prepaid Home/neighbor/post/zone pins. Every
/// subsequent phase subtracts the still-live preceding buffers. The temporary
/// topology reserves real shared GraphMemory through the supplied budget; it
/// is dropped before returning fresh Car data to the existing ownership host.
pub fn prepare(frame: Frame<'_>, available: usize) -> Result<Output> {
    let Frame {
        terraces,
        home,
        index,
        neighbors,
        posts,
        zones,
        graph_budget,
        night,
    } = frame;
    let page = home.page();
    ensure!(
        home.current()
            && page.receipt().owns_index(index)
            && neighbors.complete(index)
            && zones.owns(index),
        "parking actual complete Source input owners"
    );
    ensure!(
        posts
            .iter()
            .all(|p| p.point.into_iter().chain([p.radius]).all(f64::is_finite) && p.radius > 0.),
        "parking actual standing post snapshot"
    );
    let mut graph = DriveGraph::with_budget(graph_budget.clone());
    let _batch = neighbors.add_drive(index, &mut graph, available)?;
    let own_count = page.drive().len();
    let own_bytes = own_count
        .checked_mul(size_of::<Arc<sop_core::network::DriveEdge>>())
        .and_then(|n| n.checked_add(size_of::<Vec<Arc<sop_core::network::DriveEdge>>>()))
        .context("parking own edge reference bytes")?;
    ensure!(own_bytes <= available, "parking prepaid own source edges");
    let mut own = Vec::new();
    own.try_reserve_exact(own_count)?;
    for raw in page.drive() {
        own.push(
            graph
                .get(&raw.id)
                .context("parking actual own edge missing from complete graph")?
                .clone(),
        );
    }
    let mut used = own_bytes;
    let demand = demand::Demand::prepare(neighbors.demand_buildings(), available - used)?;
    used = used
        .checked_add(demand.retained_bytes())
        .context("parking demand overlap")?;
    let offers = offers::prepare(page.receipt().inputs(), &own, available - used)?;
    used = used
        .checked_add(offers.retained_bytes())
        .context("parking offer overlap")?;
    let corridor =
        clearance::Clearance::prepare(&graph, page.receipt().bounds(), available - used)?;
    used = used
        .checked_add(corridor.retained_bytes())
        .context("parking corridor overlap")?;
    let obstacles = obstacles::prepare(page, available - used)?;
    used = used
        .checked_add(size_of::<Vec<Shape>>() + obstacles.capacity() * size_of::<Shape>())
        .context("parking obstacle overlap")?;
    let mut environment = Environment {
        terraces,
        home: page,
        obstacles: &obstacles,
        posts,
        zones,
        index,
    };
    let required = used
        .checked_add(placement::credit_bytes(
            page.receipt().inputs(),
            &offers,
            &own,
        )?)
        .context("parking full placement phase bytes")?;
    if required > available {
        return Err(NeedCredit { bytes: required }.into());
    }
    let cars = placement::prepare(
        placement::Frame {
            source: page.receipt(),
            index,
            offers: &offers,
            own_edges: &own,
            clearance_edges: graph.edges(),
            corridor: &corridor,
            demand: &demand,
            environment: &mut environment,
            night,
        },
        available - used,
    )?;
    ensure!(
        home.current(),
        "parking World changed during actual preparation"
    );
    let four_wheel = cars
        .cars
        .iter()
        .filter(|p| p.car.four_wheel().is_some())
        .count();
    let moto = cars
        .cars
        .iter()
        .filter(|p| {
            matches!(
                p.car.kind(),
                sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Moto)
            )
        })
        .count();
    ensure!(
        four_wheel + moto == cars.cars.len(),
        "parking actual Source constructor family union"
    );
    let counts = Counts {
        offers: offers.slots.len(),
        lot_offers: offers.lot_count,
        accepted: cars.cars.len(),
        four_wheel,
        moto,
        pavement: cars.cars.iter().filter(|p| p.pavement.is_some()).count(),
        draws: cars.draws,
        prepared_bytes: cars.retained_bytes(),
        shared_graph_bytes: graph_budget.usage().bytes,
    };
    Ok(Output { cars, counts })
}
