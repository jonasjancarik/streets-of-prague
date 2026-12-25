//! Source parkCarsSteps on a genuine Native environment. The output owns fresh
//! canonical Car data only: no City ID, mover, body, gameplay RNG or event.
use super::{
    Inputs,
    clearance::Clearance,
    demand::{Demand, occupancy},
    offers::{Prepared as Offers, Slot},
    pavement,
    random::{self, Kind, Random},
};
use crate::{bounded::in_polygon, source_math::hypot2};
use anyhow::{Context, Result, ensure};
use sop_core::{driving::Car, network::DriveEdge, tree_escape::Shape, vehicle::FourWheelClass};
use std::{collections::BTreeMap, mem::size_of, sync::Arc};
/// Native supplies the SAME current World/tickets, trunk/landing/aisle recipe,
/// lamp/wire posts and complete bus-stop exclusions. Missing is an error, never
/// a flat/empty fallback. All pages remain owned throughout this cold call.
pub trait Environment {
    fn terrace(&self,_point:[f64;2])->bool{false}
    fn inside(&self, point: [f64; 2]) -> bool;
    fn solid(&mut self, point: [f64; 2]) -> Result<bool>;
    fn height(&mut self, point: [f64; 2]) -> Result<f64>;
    fn posts_clear(&mut self, car: &Car) -> Result<bool>;
    fn obstacles(&self) -> &[Shape];
    fn current(&self) -> bool;
}
pub struct Parked {
    pub car: Car,
    pub paint: &'static str,
    pub ground: f64,
    pub pose:Option<sop_core::presentation::Transform>,
    /// Actual Source onPavement edge/station, for the later natural driver.
    pub pavement: Option<(Arc<DriveEdge>, f64)>,
}
pub struct Prepared {
    pub cars: Vec<Parked>,
    pub wanted: f64,
    pub zoned: usize,
    pub draws: u64,
}
impl Prepared {
    /// Same conservative complete fresh-Car payload used by existing source
    /// constructors, plus the actual retained vector storage. Caller keeps its
    /// paid cache permit until same-lease publication/transfer releases it.
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.cars.capacity() * size_of::<Parked>() + self.cars.len() * 8192
    }
}
fn sample(random: &mut dyn FnMut() -> f64) -> Result<f64> {
    let r = random();
    ensure!(
        r.is_finite() && (0. ..1.).contains(&r),
        "parking actual constructor random"
    );
    Ok(r)
}
fn shuffle(values: &mut [usize], random: &mut dyn FnMut() -> f64) -> Result<()> {
    for i in (1..values.len()).rev() {
        let j = (sample(random)? * (i + 1) as f64).floor() as usize;
        values.swap(i, j);
    }
    Ok(())
}
fn zone(input: &Inputs, point: [f64; 2]) -> Option<usize> {
    input
        .sections
        .as_ref()?
        .iter()
        .position(|s| s.polys.iter().any(|p| in_polygon(p, point[0], point[1])))
}
fn cell(point: [f64; 2]) -> [i64; 2] {
    point.map(|v| (v / 5.).floor() as i64)
}
struct Cars {
    values: Vec<Parked>,
    cells: BTreeMap<[i64; 2], Vec<usize>>,
}
impl Cars {
    fn crowded(&self, point: [f64; 2], distance: f64) -> bool {
        let [cx, cy] = cell(point);
        for i in cx - 1..=cx + 1 {
            for j in cy - 1..=cy + 1 {
                if let Some(rows) = self.cells.get(&[i, j]) {
                    for &n in rows {
                        let c = &self.values[n].car;
                        if hypot2(c.x - point[0], c.y - point[1]) < distance {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
    fn touching(&self, car: &Car) -> bool {
        let [cx, cy] = cell([car.x, car.y]);
        let (c, s) = (car.h.cos(), car.h.sin());
        for i in cx - 2..=cx + 2 {
            for j in cy - 2..=cy + 2 {
                if let Some(rows) = self.cells.get(&[i, j]) {
                    for &n in rows {
                        let other = &self.values[n].car;
                        let reach = car.collision_radius() + other.collision_radius() + 0.1;
                        let (oc, os) = (other.h.cos(), other.h.sin());
                        for a in other.collision_offsets() {
                            let p = [other.x + oc * a, other.y + os * a];
                            for b in car.collision_offsets() {
                                if hypot2(p[0] - car.x - c * b, p[1] - car.y - s * b) < reach {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }
    fn push(&mut self, car: Parked) -> Result<()> {
        ensure!(
            self.values.len() < self.values.capacity(),
            "parking prepaid complete Car output"
        );
        let index = self.values.len();
        let key = cell([car.car.x, car.car.y]);
        self.values.push(car);
        self.cells.entry(key).or_default().push(index);
        Ok(())
    }
}
fn construct(slot: Slot, kind: Option<Kind>, random: &mut dyn FnMut() -> f64) -> Result<Parked> {
    // JS default parameter evaluates randomType BEFORE the facing draw.
    let kind = match kind {
        Some(k) => k,
        None => random::kind(random)?,
    };
    let turn = if !slot.forward
        && !slot.with_traffic
        && sample(random)?
            < if slot.angled {
                0.08
            } else if slot.perpendicular {
                0.05
            } else {
                0.5
            } {
        std::f64::consts::PI
    } else {
        0.
    };
    let heading = slot.heading + turn;
    let (car, paint) = match kind {
        Kind::Ordinary(class) => {
            let (profile, paint) = sop_core::traffic::source_constructor_profile(class, random)?;
            (
                Car::from_profile(profile, slot.point[0], slot.point[1], heading)
                    .context("parking actual canonical Car constructor")?,
                paint,
            )
        }
        Kind::Moto => sop_core::traffic::source_cycle_constructor(
            sop_core::two_wheel::Kind::Moto,
            slot.point,
            heading,
            random,
        )?,
    };
    Ok(Parked {
        car,
        paint,
        ground: f64::NAN,
        pose:None,
        pavement: None,
    })
}
#[cfg(test)]
#[path="carriageway_tests.rs"]
mod carriageway_tests;

// Source parking.ts asks a pure "any sample on any carriageway" question.
// Reject a segment against the actual sample bounds once per car. Keep the
// per-point box test too: a kerb can be narrower than the 0.5 m distance floor.
fn on_carriageway(car: &Car, edges: &[Arc<DriveEdge>]) -> bool {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in car.world_samples() {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    for e in edges {
        let raw = e.raw();
        if raw.bridge || raw.tunnel {
            continue;
        }
        let right = raw.kerb.and_then(|v| v[0]).unwrap_or(raw.width / 2.);
        let left = raw.kerb.and_then(|v| v[1]).unwrap_or(raw.width / 2.);
        let reach = right.max(left);
        for pair in raw.pts.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let x0 = a[0].min(b[0]) - reach;
            let x1 = a[0].max(b[0]) + reach;
            if hi[0] < x0 || lo[0] > x1 { continue; }
            let y0 = a[1].min(b[1]) - reach;
            let y1 = a[1].max(b[1]) + reach;
            if hi[1] < y0 || lo[1] > y1 { continue; }
            for point in car.world_samples() {
                if point[0] < x0 || point[0] > x1 || point[1] < y0 || point[1] > y1 {
                    continue;
                }
                let on_left =
                    (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]) > 0.;
                if super::offers::segment_distance(point, a, b)
                    < (if on_left { left } else { right } - 0.8).max(0.5)
                {
                    return true;
                }
            }
        }
    }
    false
}
struct Geometry<'a, E> {
    input: &'a Inputs,
    edges: &'a [Arc<DriveEdge>],
    corridor: &'a Clearance,
    env: &'a mut E,
}
fn place(
    slot: Slot,
    kind: Option<Kind>,
    cars: &mut Cars,
    geometry: &mut Geometry<'_, impl Environment>,
    random: &mut dyn FnMut() -> f64,
) -> Result<bool> {
    let input = geometry.input;
    let edges = geometry.edges;
    let corridor = geometry.corridor;
    let env = &mut *geometry.env;
    let mut parked = construct(slot, kind, random)?;
    let car = &parked.car;
    if slot.bay
        && car
            .four_wheel()
            .is_some_and(|c| matches!(c.class, FourWheelClass::Van | FourWheelClass::Pickup))
    {
        return Ok(false);
    }
    let (c, s) = (car.h.cos(), car.h.sin());
    let r = car.collision_radius();
    for along in car.collision_offsets() {
        let point = [car.x + c * along, car.y + s * along];
        if ![
            [point[0] - r, point[1]],
            [point[0] + r, point[1]],
            [point[0], point[1] - r],
            [point[0], point[1] + r],
        ]
        .into_iter()
        .all(|p| env.inside(p))
        {
            return Ok(false);
        }
    }
    let shape = car.dimensions();
    let (hl, hw) = (shape.length / 2., shape.width / 2.);
    for obstacle in env.obstacles() {
        let dx = obstacle.x - car.x;
        let dy = obstacle.y - car.y;
        // A rotated half box fits inside this L1 bound, with an extra
        // metre to keep every near-boundary decision on the exact path.
        let reach = hl + hw + obstacle.radius + 1.;
        if dx.abs() > reach || dy.abs() > reach { continue; }
        let x = dx * c + dy * s;
        let y = -dx * s + dy * c;
        let d = hypot2((x.abs() - hl).max(0.), (y.abs() - hw).max(0.));
        if d <= obstacle.radius {
            return Ok(false);
        }
    }
    if cars.touching(car) {
        return Ok(false);
    }
    for along in car.collision_offsets() {
        if !corridor.clear([car.x + c * along, car.y + s * along], r)? {
            return Ok(false);
        }
    }
    let near_rail = |point: [f64; 2], distance: f64| {
        input.rails.iter().any(|rail| {
            rail.pts
                .windows(2)
                .any(|p| super::offers::segment_distance(point, p[0], p[1]) < distance)
        })
    };
    if near_rail(slot.point, 4.5) && car.world_samples().any(|p| near_rail(p, 1.65)) {
        return Ok(false);
    }
    for point in car.world_samples().chain(car.outline()) {
        if env.solid(point)? {
            return Ok(false);
        }
    }
    if cars.crowded(slot.point, if slot.bay { 2.4 } else { 4.8 }) || !env.posts_clear(car)? {
        return Ok(false);
    }
    if slot.forward && on_carriageway(car, edges) {
        return Ok(false);
    }
    let (dx, dy) = (c / 2., s / 2.);
    let across = env.height([car.x - dy * shape.width, car.y + dx * shape.width])?
        - env.height([car.x + dy * shape.width, car.y - dx * shape.width])?;
    let along = env.height([car.x + dx * shape.length, car.y + dy * shape.length])?
        - env.height([car.x - dx * shape.length, car.y - dy * shape.length])?;
    if across.abs() > 0.30 * shape.width || along.abs() > 0.40 * shape.length {
        return Ok(false);
    }
    let middle = env.height([car.x, car.y])?;
    ensure!(
        middle.is_finite() && across.is_finite() && along.is_finite(),
        "parking actual finite support"
    );
    for a in [-1., 1.] {
        for b in [-1., 1.] {
            let actual = env.height([
                car.x + a * dx * shape.length - b * dy * shape.width,
                car.y + a * dy * shape.length + b * dx * shape.width,
            ])?;
            let expected = middle + (a * along + b * across) / 2.;
            if !actual.is_finite() || (actual - expected).abs() > 0.24 {
                return Ok(false);
            }
        }
    }
    parked.ground = middle;
    parked.pose=Some(accepted_pose(&parked.car,middle,env)?);
    cars.push(parked)?;
    Ok(true)
}
fn taken(demand: &Demand, slot: Slot, night: bool) -> Result<f64> {
    let p = slot.point.map(|v| (v / 20.).floor() * 20. + 10.);
    Ok(occupancy(demand.floors(p)?, night, slot.lot))
}
/// Complete cold placement with original offer/group/shuffle/constructor order.
/// The caller must precredit `available` and retain all actual input owners.
/// A failed/cancelled unpublished result never creates an actor or consumes the
/// session RNG; this independent tile stream is retained in successful output.
pub struct Frame<'a, E> {
    pub source: &'a super::Receipt,
    pub index: &'a Arc<crate::MapIndex>,
    pub offers: &'a Offers,
    pub own_edges: &'a [Arc<DriveEdge>],
    pub clearance_edges: &'a [Arc<DriveEdge>],
    pub corridor: &'a Clearance,
    pub demand: &'a Demand,
    pub environment: &'a mut E,
    pub night: bool,
}
#[derive(Clone, Copy)]
struct Invoice {
    bytes: usize,
    car_capacity: usize,
    pavement_bytes: usize,
    drive_count: usize,
}
fn invoice(input: &Inputs, offers: &Offers, own_edges: &[Arc<DriveEdge>]) -> Result<Invoice> {
    let sections = input.sections.as_deref().unwrap_or(&[]);
    let pavement_count = pavement::count(own_edges)?;
    let drive_count = input.drives.as_ref().map_or(0, Vec::len);
    let max_cars = offers
        .slots
        .len()
        .checked_add(pavement_count)
        .and_then(|n| n.checked_add(drive_count))
        .context("parking complete constructor bound")?;
    let pavement_bytes = pavement_count
        .checked_mul(size_of::<pavement::Pavement>() + size_of::<f64>())
        .and_then(|n| n.checked_add(2 * size_of::<Vec<f64>>()))
        .context("parking pavement phase bytes overflow")?;
    let bound = max_cars
        .checked_mul(8192 + size_of::<Parked>() + 3 * size_of::<usize>())
        .and_then(|n| {
            n.checked_add(
                sections.len() * (size_of::<Vec<usize>>() + 3 * size_of::<usize>())
                    + offers.slots.len() * 4 * size_of::<usize>()
                    + size_of::<Prepared>()
                    + pavement_bytes,
            )
        })
        .context("parking actual placement bytes overflow")?;
    Ok(Invoice {
        bytes: bound,
        car_capacity: max_cars,
        pavement_bytes,
        drive_count,
    })
}
/// Exact same data-dependent complete constructor/index envelope used by
/// prepare, before any private tile RNG or fresh Car allocation.
pub fn credit_bytes(
    input: &Inputs,
    offers: &Offers,
    own_edges: &[Arc<DriveEdge>],
) -> Result<usize> {
    Ok(invoice(input, offers, own_edges)?.bytes)
}
pub fn prepare(frame: Frame<'_, impl Environment>, available: usize) -> Result<Prepared> {
    let Frame {
        source,
        index,
        offers,
        own_edges,
        clearance_edges,
        corridor,
        demand,
        environment: env,
        night,
    } = frame;
    ensure!(
        source.owns_index(index),
        "parking actual constructor map owner"
    );
    let input = source.inputs();
    let area = &index.area;
    let tile = source.tile();
    ensure!(env.current(), "parking actual environment changed");
    let sections = input.sections.as_deref().unwrap_or(&[]);
    let Invoice {
        bytes: bound,
        car_capacity: max_cars,
        pavement_bytes,
        drive_count,
    } = invoice(input, offers, own_edges)?;
    ensure!(
        bound <= available,
        "parking actual whole constructor/index credit"
    );
    let mut counts = vec![0usize; sections.len()];
    let mut order = Vec::with_capacity(sections.len().min(offers.slots.len()));
    let mut assigned = Vec::with_capacity(offers.slots.len());
    let mut free_count = 0;
    for slot in &offers.slots {
        if !env.inside(slot.point) || !input.allows(slot.point) {
            assigned.push(usize::MAX - 1);
            continue;
        }
        if let Some(z) = zone(input, slot.point) {
            if counts[z] == 0 {
                order.push(z);
            }
            counts[z] += 1;
            assigned.push(z);
        } else {
            free_count += 1;
            assigned.push(usize::MAX);
        }
    }
    let mut groups = Vec::with_capacity(sections.len());
    for count in counts {
        groups.push(Vec::with_capacity(count));
    }
    let mut free = Vec::with_capacity(free_count);
    for (i, &z) in assigned.iter().enumerate() {
        if z == usize::MAX {
            free.push(i);
        } else if z < sections.len() {
            groups[z].push(i);
        }
    }
    let mut ordered = Vec::with_capacity(offers.slots.len());
    let mut cars = Cars {
        values: Vec::with_capacity(max_cars),
        cells: BTreeMap::new(),
    };
    let mut drives = (0..drive_count).collect::<Vec<_>>();
    let mut geometry = Geometry {
        input,
        edges: clearance_edges,
        corridor,
        env,
    };
    let mut random = Random::for_tile(area, tile);
    let mut draw = || random.draw();
    let mut wanted = 0.;
    for &z in &order {
        let section = &sections[z];
        let occ = (if night {
            section.occ_night.or(section.occ_day)
        } else {
            section.occ_day
        })
        .unwrap_or(80.)
        .min(130.);
        // TileWorld passes Map(code -> share): the LAST same-code input wins,
        // while Zones.at/bySection retain their original section objects.
        let share = sections
            .iter()
            .rev()
            .find(|s| s.code == section.code)
            .and_then(|s| s.share)
            .unwrap_or(0.);
        let mut want = (section.spaces * share * occ / 100. + 0.5).floor();
        ensure!(want.is_finite(), "parking actual section demand overflow");
        wanted += want;
        ordered.clear();
        ordered.extend(groups[z].iter().copied().filter(|&i| offers.slots[i].lot));
        let split = ordered.len();
        shuffle(&mut ordered, &mut draw)?;
        ordered.extend(groups[z].iter().copied().filter(|&i| !offers.slots[i].lot));
        shuffle(&mut ordered[split..], &mut draw)?;
        for &i in &ordered {
            if want > 0. && place(offers.slots[i], None, &mut cars, &mut geometry, &mut draw)? {
                want -= 1.;
            }
        }
    }
    shuffle(&mut free, &mut draw)?;
    for &i in &free {
        let slot = offers.slots[i];
        if sample(&mut draw)? < taken(demand, slot, night)? {
            place(slot, None, &mut cars, &mut geometry, &mut draw)?;
        }
    }
    let pavement = pavement::prepare(own_edges, &mut draw, pavement_bytes)?;
    for p in pavement {
        let slot = p.slot;
        if input.detailed_at(slot.point) || geometry.env.terrace(slot.point) || !geometry.env.inside(slot.point) {
            continue;
        }
        let chance = if p.only && !p.corner {
            taken(demand, slot, night)?
        } else if p.corner {
            0.2
        } else {
            0.07
        };
        if sample(&mut draw)? > chance || cars.crowded(slot.point, if p.only { 4.8 } else { 5.5 }) {
            continue;
        }
        let kind = if sample(&mut draw)? < if p.only { 0.08 } else { 0.45 } {
            Kind::Ordinary(if sample(&mut draw)? < 0.4 {FourWheelClass::Smallvan} else {FourWheelClass::Van})
        } else {
            random::kind(&mut draw)?
        };
        let road = own_edges[p.edge].raw();
        if p.only
            && road.oneway
            && !input.rails.is_empty()
            && pavement::alongside_tram(&input.rails, super::offers::line_at(&road.pts, p.station))
        {
            // As for other blocked offers, consume the constructor draws so
            // unrelated parked cars retain their seeded models and colours.
            construct(slot, Some(kind), &mut draw)?;
            continue;
        }
        let index = cars.values.len();
        if place(slot, Some(kind), &mut cars, &mut geometry, &mut draw)? {
            cars.values[index].pavement = Some((own_edges[p.edge].clone(), p.station));
        }
    }
    shuffle(&mut drives, &mut draw)?;
    for i in drives {
        let d = &input.drives.as_ref().unwrap()[i];
        let point = [d.x, d.y];
        if !geometry.env.inside(point)
            || sample(&mut draw)?
                > (if night { 0.55 } else { 0.3 })
                    * if d.g.is_some_and(|g| g != 0.) {
                        0.5
                    } else {
                        1.
                    }
        {
            continue;
        }
        place(
            Slot {
                point,
                heading: d.h,
                lot: false,
                bay: true,
                angled: false,
                with_traffic: false,
                perpendicular: true,
                forward: false,
            },
            None,
            &mut cars,
            &mut geometry,
            &mut draw,
        )?;
    }
    ensure!(geometry.env.current(), "parking actual environment changed");
    let output = Prepared {
        cars: cars.values,
        wanted,
        zoned: order.len(),
        draws: random.draws(),
    };
    ensure!(
        output.retained_bytes() <= available,
        "parking actual retained constructor invoice"
    );
    Ok(output)
}

// The logical picture uses the SAME canonical four-height/YZX extractor once.
// This private, non-escaping ground exposes only genuinely sampled points; it
// is not playable support and is never passed to Scene/Walker/body admission.
fn accepted_pose(car:&Car,middle:f64,env:&mut impl Environment)->Result<sop_core::presentation::Transform>{
    let d=car.dimensions();let(fx,fy)=(car.h.cos(),car.h.sin());let l=d.length/2.;let w=d.width/2.;
    let points=[[car.x,car.y],[car.x+fx*l,car.y+fy*l],[car.x-fx*l,car.y-fy*l],[car.x-fy*w,car.y+fx*w],[car.x+fy*w,car.y-fx*w]];
    let values=[middle,env.height(points[1])?,env.height(points[2])?,env.height(points[3])?,env.height(points[4])?];
    ensure!(values.into_iter().all(f64::is_finite),"parking accepted picture terrain");
    struct Samples{points:[[f64;2];5],values:[f64;5]}
    impl sop_core::play::Ground for Samples{
        fn ready(&self,x:f64,y:f64)->bool{self.points.contains(&[x,y])}
        fn height(&self,x:f64,y:f64)->f64{self.points.iter().position(|p|*p==[x,y]).map_or(f64::NAN,|i|self.values[i])}
        fn solid(&self,_:f64,_:f64)->bool{false}
    }
    let mut support=sop_core::support::Support::default();support.level=Some(0);support.height=Some(middle);
    sop_core::presentation::car_transform(car,&support,&Samples{points,values}).map_err(|e|anyhow::anyhow!("parking canonical accepted picture: {e:?}"))
}
