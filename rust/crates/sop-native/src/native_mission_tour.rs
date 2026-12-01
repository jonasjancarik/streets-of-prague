//! Source JOBS.tour shared meeting closure +Taxi.meetingPoint. No actor, body,
//! route, clock or RNG owner. Only genuine current navigation/support are read.
use crate::navigation::Navigation;
use sop_core::{
    interaction::distance,
    network::{GraphMemory, NetworkError, project},
    play::Ground,
    taxi_mission::{Error, Place, Plan},
};
use sop_world::streaming::{Coverage, NearbyTiles};
const MAX_WORK: usize = 100_000;
struct Query {
    nearby: NearbyTiles,
    _memory: GraphMemory,
}
#[derive(Default)]
pub struct NativeMissionTour {
    run: Option<u64>,
    origin: Option<[f64; 2]>,
    meeting: Option<[f64; 2]>,
    needed: Option<[f64; 2]>,
    query: Option<Query>,
    work: usize,
}
fn net(e: NetworkError) -> Error {
    match e {
        NetworkError::Invalid(s) => Error::Invalid(s),
        NetworkError::Limit(s) => Error::Limit(s),
    }
}
impl NativeMissionTour {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn at(&self, origin: &Place) -> [f64; 2] {
        self.meeting.unwrap_or([origin.x, origin.y])
    }
    pub fn demand(&self) -> Option<[f64; 2]> {
        self.needed
    }
    pub fn meeting(
        &mut self,
        run: u64,
        plan: &Plan,
        me: [f64; 2],
        nav: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
    ) -> Result<[f64; 2], Error> {
        if run == 0 || plan.tour().is_none() || self.run.is_some_and(|r| r != run) {
            return Err(Error::Invalid("foreign Tour meeting run"));
        }
        let origin = [plan.from().x, plan.from().y];
        if !me
            .into_iter()
            .chain(origin)
            .all(|v| v.is_finite() && v.abs() <= 10_000_000.)
        {
            return Err(Error::Invalid("Tour actual meeting coordinates"));
        }
        if self.origin.is_some_and(|at| at != origin) {
            return Err(Error::Invalid("foreign Tour pickup"));
        }
        self.run = Some(run);
        self.origin = Some(origin);
        self.work = 0;
        self.needed = None;
        if let Some(at) = self.meeting {
            return Ok(at);
        }
        if distance(me[0] - origin[0], me[1] - origin[1]) >= 180. {
            return Ok(origin);
        }
        if coverage.at(origin).is_none() {
            return Err(Error::Unready("Tour pickup outside actual map coverage"));
        }
        if self.query.is_none() {
            let memory = nav.drive.budget().reserve_memory(16 * 1024).map_err(net)?;
            self.query = Some(Query {
                nearby: NearbyTiles::new(64)
                    .map_err(|_| Error::Limit("Tour meeting neighbourhood"))?,
                _memory: memory,
            });
        }
        let query = self.query.as_mut().expect("query prepared");
        coverage
            .around(origin, 145., &mut query.nearby)
            .map_err(|_| Error::Limit("Tour meeting coverage"))?;
        let near = nav
            .near(&query.nearby)
            .map_err(|_| Error::Unready("Tour meeting graph receipts"))?;
        let mut best = None;
        let mut best_d = 85.;
        let mut count = 0;
        for edge in near.drive_shared() {
            count += 1;
            self.work += 1 + edge.path().pts().len();
            if count > 16_384 || self.work > MAX_WORK {
                return Err(Error::Limit("Tour meeting candidate work"));
            }
            if edge.path().length() < 10. || edge.raw().tunnel || edge.raw().bridge {
                continue;
            }
            let p = project(edge.path(), origin[0], origin[1], 0., edge.path().length());
            if p.d < best_d {
                best_d = p.d;
                best = Some((edge, (p.s.max(4.)).min(edge.path().length() - 3.)));
            }
        }
        let Some((edge, s)) = best else {
            return Ok(origin);
        };
        let p = edge.path().at(s);
        let at = if distance(p.x - origin[0], p.y - origin[1]) < 7. {
            origin
        } else {
            let nx = -p.ang.sin();
            let ny = p.ang.cos();
            let side = if (origin[0] - p.x) * nx + (origin[1] - p.y) * ny >= 0. {
                1.
            } else {
                -1.
            };
            let offset = side * (edge.raw().width * 0.5 + 0.65).min(4.5);
            let mut unavailable = false;
            let at = sop_world::placement::nearest_walkable(
                |x, y| {
                    self.work += 1;
                    if self.work > MAX_WORK {
                        anyhow::bail!("Tour meeting stand work")
                    }
                    if !ground.ready(x, y) {
                        self.needed = Some([x, y]);
                        unavailable = true;
                        anyhow::bail!("Tour meeting support")
                    }
                    Ok(ground.base_cell(x, y))
                },
                p.x + nx * offset,
                p.y + ny * offset,
                20.,
            );
            if unavailable {
                return Err(Error::Unready("Tour meeting stand support"));
            }
            at.map_err(|_| Error::Limit("Tour meeting stand work"))?
        };
        if !ground.ready(at[0], at[1]) {
            self.needed = Some(at);
            return Err(Error::Unready("Tour meeting point support"));
        }
        self.meeting = Some(at);
        Ok(at)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"run":self.run,"origin":self.origin,"meeting":self.meeting,"needed":self.needed,"work":self.work,
            "query_bytes":self.query.as_ref().map_or(0,|q|q.nearby.retained_bytes()+16*1024)})
    }
}
