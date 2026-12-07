//! Pure Source standAtStart recipe shared by actual Native and browser hosts.
//! No issuer, person/car owner, RNG, movement, clock or residency is created.
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveEdge, DriveGraph},
    play::{Ground, native_car},
};
use std::sync::Arc;
pub const MAX_EDGES: usize = 65_536;
const MAX_SAMPLES: usize = 1_000_000;
pub struct Selection {
    pub edge: Arc<DriveEdge>,
    pub revision: u64,
    pub station: f64,
    pub score: f64,
    pub pose: [f64; 3],
    pub foot_target: [f64; 2],
    pub samples: usize,
}
#[derive(Default)]
pub struct Placement {
    pub ready: bool,
    pub foot: Option<[f64; 2]>,
    pub bike: Option<[f64; 3]>,
    pub bike_omitted: Option<&'static str>,
    pub needed: Option<[f64; 2]>,
    pub foot_queries: usize,
    pub hold: Option<&'static str>,
    pub omitted: Option<&'static str>,
}
/// Caller supplies the real accepted cohort, sorted once/edge in graph order,
/// and prepays that borrowed list before allocation. No alternative graph.
pub fn select(
    graph: &DriveGraph,
    edges: &[&Arc<DriveEdge>],
    revision: u64,
    target: [f64; 2],
) -> Result<Selection> {
    ensure!(
        !edges.is_empty() && edges.len() <= MAX_EDGES && target.into_iter().all(f64::is_finite),
        "Source startup edge/target bounds"
    );
    ensure!(
        edges.iter().all(|e| graph.owns_edge(e) && e.refs() > 0),
        "Source startup actual graph cohort"
    );
    let mut best: Option<Selection> = None;
    let mut samples = 0;
    for edge in edges {
        let mut d = 0.;
        while d <= edge.path().length() {
            samples += 1;
            ensure!(samples <= MAX_SAMPLES, "startup street sample bound");
            let q = edge.path().at(d);
            let raw = edge.raw();
            let score = (q.x - target[0]).hypot(q.y - target[1])
                + if raw.name.as_ref().is_some_and(|s| !s.is_empty()) {
                    0.
                } else {
                    60.
                };
            ensure!(score.is_finite(), "invalid startup street score");
            if best.as_ref().is_none_or(|b| score < b.score) {
                let side = raw.kerb.and_then(|k| k[0]).unwrap_or(raw.width / 2.) + 1.2;
                let pose = [
                    q.x + q.ang.sin() * (side - 2.3),
                    q.y - q.ang.cos() * (side - 2.3),
                    q.ang,
                ];
                ensure!(
                    pose.into_iter().all(f64::is_finite),
                    "invalid startup stock pose"
                );
                best = Some(Selection {
                    edge: Arc::clone(edge),
                    revision,
                    station: d,
                    score,
                    pose,
                    foot_target: [q.x + q.ang.sin() * side, q.y - q.ang.cos() * side],
                    samples: 0,
                });
            }
            d += 3.;
        }
    }
    let mut best = best.context("startup has no genuine street")?;
    best.samples = samples;

    Ok(best)
}
/// A missing query retains this SAME selection. All Ground reads and the
/// Source five-metre owned cleanup precede any constructor/RNG publication.
pub fn resolve(
    s: &Selection,
    world: &impl Ground,
    owned_at: Option<[f64; 2]>,
) -> Result<Placement> {
    ensure!(
        owned_at.into_iter().flatten().all(f64::is_finite),
        "Source startup owned target"
    );
    let mut out = Placement::default();
    let car = Car::new(s.pose[0], s.pose[1], s.pose[2]);
    if !stock_ready(&car, world, &mut out.needed)? {
        out.hold = Some("support");
        return Ok(out);
    }
    let blocked = car
        .world_samples()
        .any(|p| sop_core::support::untracked_cell(world,p[0],p[1]).expect("preflighted Source stock cells") != 0);
    out.omitted = if blocked {
        Some("source_world_samples_blocked")
    } else if owned_at.is_some_and(|target| (car.x - target[0]).hypot(car.y - target[1]) < 5.) {
        Some("source_owned_overlap")
    } else {
        None
    };
    let mut queries = 0usize;
    let mut needed = None;
    let foot = sop_world::placement::nearest_walkable(
        |x, y| {
            queries += 1;
            ensure!(queries <= 60_000, "startup foot query bound");
            if !world.ready(x, y) {
                needed = Some([x, y]);
                anyhow::bail!("startup foot support unavailable");
            }
            let Some(cell)=sop_core::support::untracked_cell(world,x,y)else{
                needed=Some([x,y]);anyhow::bail!("startup foot support unavailable");
            };
            if cell == 0 {
                ensure!(
                    world.height(x, y).is_finite(),
                    "invalid startup foot height"
                );
            }
            Ok(cell)
        },
        s.foot_target[0],
        s.foot_target[1],
        60.,
    );
    out.foot_queries = queries;
    let foot = match foot {
        Ok(p) => p,
        Err(_) if needed.is_some() => {
            out.needed = needed;
            out.hold = Some("foot_support");
            return Ok(out);
        }
        Err(e) => return Err(e),
    };
    ensure!(
        sop_core::support::untracked_cell(world,foot[0],foot[1]) == Some(0),
        "Source startup foot search returned blocked fallback"
    );
    out.foot = Some(foot);
    let pose = [
        foot[0] + s.pose[2].cos() * 3.,
        foot[1] + s.pose[2].sin() * 3.,
        s.pose[2],
    ];
    let bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, pose[0], pose[1], pose[2])
        .context("invalid startup Bike pose")?;
    if !stock_ready(&bike, world, &mut out.needed)? {
        out.hold = Some("bike_support");
        return Ok(out);
    }
    let blocked = bike
        .world_samples()
        .any(|p| sop_core::support::untracked_cell(world,p[0],p[1]).expect("preflighted Source starter cells") != 0);
    out.bike = Some(pose);
    out.bike_omitted = if blocked {
        Some("source_world_samples_blocked")
    } else if owned_at.is_some_and(|target| (pose[0] - target[0]).hypot(pose[1] - target[1]) < 5.) {
        Some("source_owned_overlap")
    } else {
        None
    };
    out.hold = None;
    out.ready = true;
    Ok(out)
}
fn stock_ready(car: &Car, world: &impl Ground, needed: &mut Option<[f64; 2]>) -> Result<bool> {
    match native_car::readiness(car, world, 0.) {
        Err(native_car::Error::Unready) => {
            let d = car.dimensions();
            let r = (d.length / 2. + d.width / 2. + 2.5).max(8.);
            *needed = [-r, 0., r]
                .into_iter()
                .flat_map(|dx| {
                    [-r, 0., r]
                        .into_iter()
                        .map(move |dy| [car.x + dx, car.y + dy])
                })
                .find(|p| !world.ready(p[0], p[1]));
            return Ok(false);
        }
        Err(e) => anyhow::bail!("startup stock support: {e:?}"),
        Ok(()) => {}
    }
    for p in car.world_samples() {
        if sop_core::support::untracked_cell(world,p[0],p[1]).is_none() {
            *needed = Some(p);
            return Ok(false);
        }
        ensure!(
            world.height(p[0], p[1]).is_finite(),
            "invalid startup stock height"
        );
    }
    Ok(true)
}
#[cfg(test)]
#[path="startup_tests.rs"]
mod tests;
