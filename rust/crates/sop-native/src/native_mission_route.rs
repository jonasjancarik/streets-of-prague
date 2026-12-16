//! Bounded directions on the actual installed graph. No movement, I/O or RNG.
use crate::navigation::Navigation;
use serde::{
    Serialize, Serializer,
    ser::{SerializeSeq, SerializeStruct},
};
use sop_core::{
    network::{DriveEdge, GraphMemory, NetworkError, Point},
    routing::{DriveWay, Driver, SearchLimits, find_way_actual},
};
use sop_world::streaming::{Coverage, NearbyTiles, TileId};
use std::{io, sync::Arc};

pub const MAX_POINTS: usize = LIMITS.line_points;
pub const MAX_EDGES: usize = LIMITS.route_plan;
pub const MAX_CANDIDATES: usize = 16384;
pub const MAX_TEXT_BYTES: usize = 256 * 1024;
pub const MAX_REPLY_BYTES: usize = 2 * 1024 * 1024;
const LIMITS: SearchLimits = SearchLimits::DIRECTIONS;

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
// DriveWay's Vec/Arc fields are pointer-sized: the variant gap only crosses
// clippy's threshold on 64-bit Native layouts, not on wasm32 (shared via #[path]).
#[cfg_attr(
    target_pointer_width = "64",
    expect(
        clippy::large_enum_variant,
        reason = "one bounded synchronous reply retains DriveWay inline instead of adding a heap allocation"
    )
)]
pub enum Reply {
    Ready {
        revision: u64,
        from: [f64; 3],
        goal: Point,
        #[serde(flatten)]
        way: Way,
    },
    Missing {
        revision: u64,
        point: Point,
        tile: TileId,
    },
    Outside {
        revision: u64,
        point: Point,
    },
    NoRoute {
        revision: u64,
    },
    Error {
        revision: u64,
        kind: &'static str,
        reason: &'static str,
    },
}
/// Keeps the genuine source output and its existing graph-budget reservation
/// until serialization completes. No copied Arc cohort or second route cache.
#[derive(Debug)]
pub struct Way {
    actual: DriveWay,
    gap: f64,
}
impl Way {
    /// Transfers the same checked/budget-owned output to the live Satnav owner.
    /// Diagnostic query itself remains read-only and installs no destination.
    #[allow(dead_code,reason="Consumed by live Satnav; legacy read-only query carriers retain their existing API")]
    pub(crate) fn into_actual(self) -> DriveWay { self.actual }
}
struct Edges<'a>(&'a [Arc<DriveEdge>]);
#[derive(Serialize)]
struct Edge<'a> {
    id: &'a str,
    serial: u64,
    speed: f64,
    bridge: bool,
    tunnel: bool,
    level: Option<i32>,
}
impl Serialize for Edges<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for edge in self.0 {
            let raw = edge.raw();
            seq.serialize_element(&Edge {
                id: &raw.id,
                serial: edge.serial().0,
                speed: edge.speed(),
                bridge: raw.bridge,
                tunnel: raw.tunnel,
                level: raw.level,
            })?;
        }
        seq.end()
    }
}
impl Serialize for Way {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("DriveWay", 8)?;
        out.serialize_field("reached", &self.actual.reached())?;
        out.serialize_field("gap", &self.gap)?;
        out.serialize_field("length", &self.actual.line().length())?;
        out.serialize_field("points", self.actual.line().pts())?;
        out.serialize_field("stations", self.actual.line().cum())?;
        out.serialize_field("levels", self.actual.levels())?;
        out.serialize_field("turns", self.actual.turns())?;
        out.serialize_field("edges", &Edges(self.actual.edges()))?;
        out.end()
    }
}
fn error(revision: u64, e: NetworkError) -> Reply {
    let (kind, reason) = match e {
        NetworkError::Invalid(s) => ("invalid", s),
        NetworkError::Limit(s) => ("limit", s),
    };
    Reply::Error {
        revision,
        kind,
        reason,
    }
}
#[expect(
    clippy::result_large_err,
    reason = "bounded inline command reply, not a per-frame error path"
)]
fn candidates(
    navigation: &Navigation,
    coverage: &Coverage,
    point: Point,
    radius: f64,
    tiles: &mut NearbyTiles,
    revision: u64,
    loan: &mut Option<GraphMemory>,
) -> Result<Vec<Arc<DriveEdge>>, Reply> {
    if radius != 30. && radius != 200. {
        return Err(error(
            revision,
            NetworkError::Invalid("unsupported source directions window"),
        ));
    }
    coverage
        .around(point, radius, tiles)
        .map_err(|_| error(revision, NetworkError::Limit("directions nearby tiles")))?;
    let near = navigation.near(tiles).map_err(|tile| Reply::Missing {
        revision,
        point,
        tile,
    })?;
    let count = near.drive_shared().take(MAX_CANDIDATES + 1).count();
    if count > MAX_CANDIDATES || count > navigation.drive.budget().limits().candidates {
        return Err(error(
            revision,
            NetworkError::Limit("directions candidate references"),
        ));
    }
    let bytes = count.checked_mul(std::mem::size_of::<Arc<DriveEdge>>())
        .and_then(|b|b.checked_add(std::mem::size_of::<Vec<Arc<DriveEdge>>>()))
        .ok_or_else(||error(revision,NetworkError::Limit("directions candidate invoice")))?;
    let allocation = navigation.drive.budget().reserve_memory(bytes).map_err(|e|error(revision,e))?;
    let mut edges = Vec::new();
    edges.try_reserve_exact(count).map_err(|_| {
        error(
            revision,
            NetworkError::Limit("directions candidate allocation"),
        )
    })?;
    if edges.capacity()!=count { return Err(error(revision,NetworkError::Limit("directions candidate capacity"))); }
    edges.extend(near.drive_shared().cloned());
    *loan=Some(allocation);
    Ok(edges)
}
#[expect(
    clippy::result_large_err,
    reason = "bounded inline command reply, not a per-frame error path"
)]
fn checked_way(actual: DriveWay, goal: Point, revision: u64) -> Result<Way, Reply> {
    if actual.line().pts().len() > MAX_POINTS
        || actual.edges().len() > MAX_EDGES
        || actual.line().pts().len() != actual.levels().len()
    {
        return Err(error(
            revision,
            NetworkError::Limit("directions output geometry"),
        ));
    }
    let mut text = 0usize;
    for label in actual
        .edges()
        .iter()
        .map(|e| e.raw().id.as_str())
        .chain(actual.turns().iter().filter_map(|t| t.onto.as_deref()))
    {
        text = text
            .checked_add(label.len())
            .filter(|&n| n <= MAX_TEXT_BYTES)
            .ok_or_else(|| error(revision, NetworkError::Limit("directions output text")))?;
    }
    if actual.line().pts().len() < 2
        || actual.line().pts().iter().flatten().any(|v| !v.is_finite())
        || !actual.line().length().is_finite()
    {
        return Err(error(
            revision,
            NetworkError::Invalid("directions output numbers"),
        ));
    }
    let end = actual.line().pts().last().unwrap();
    let gap = (goal[0] - end[0]).hypot(goal[1] - end[1]);
    if !gap.is_finite() {
        return Err(error(
            revision,
            NetworkError::Invalid("directions goal gap"),
        ));
    }
    Ok(Way { actual, gap })
}
struct Count(usize);
impl io::Write for Count {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(data.len())
            .filter(|&n| n <= MAX_REPLY_BYTES)
            .ok_or_else(|| io::Error::other("directions response cap"))?;
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
#[expect(
    clippy::result_large_err,
    reason = "bounded inline command reply, not a per-frame error path"
)]
fn bounded_reply(reply: &Reply, revision: u64) -> Result<(), Reply> {
    serde_json::to_writer(Count(0), reply)
        .map_err(|_| error(revision, NetworkError::Limit("directions response bytes")))
}
/// Main derives Driver from its actual occupied body and adds normal status.
/// This query has no Game, RNG, clock, stream-demand or movement interface.
pub fn query(navigation: &Navigation, coverage: &Coverage, from: Driver, goal: Point) -> Reply {
    let reply = directions(navigation, coverage, from, goal);
    if matches!(reply, Reply::Ready { .. })
        && let Err(error) = bounded_reply(&reply, navigation.revision())
    {
        return error;
    }
    reply
}
/// Gameplay consumes the typed way. Only the diagnostic transport serializes it.
pub(crate) fn directions(navigation: &Navigation, coverage: &Coverage, from: Driver, goal: Point) -> Reply {
    let revision = navigation.revision();
    if [from.x, from.y, from.h, goal[0], goal[1]]
        .into_iter()
        .any(|v| !v.is_finite() || v.abs() > 10_000_000.)
    {
        return error(revision, NetworkError::Invalid("directions input"));
    }
    for point in [[from.x, from.y], goal] {
        if coverage.at(point).is_none() {
            return Reply::Outside { revision, point };
        }
    }
    let workspace = NearbyTiles::retained_bytes_bound(4096).expect("fixed directions tile cap")
        + std::mem::size_of::<[Option<GraphMemory>;2]>();
    let _workspace = match navigation.drive.budget().reserve_memory(workspace) {
        Ok(loan)=>loan,Err(e)=>return error(revision,e),
    };
    let mut loans:[Option<GraphMemory>;2]=[None,None];
    let mut tiles = NearbyTiles::new(4096).expect("fixed directions tile cap");
    let mut call=0;
    let mut provider_error = None;
    let result = find_way_actual(
        &navigation.drive,
        &mut |point, radius| {
            if provider_error.is_some() {
                return Vec::new();
            }
            let Some(loan)=loans.get_mut(call) else {
                provider_error=Some(error(revision,NetworkError::Invalid("directions provider call order")));
                return Vec::new();
            };
            call+=1;
            match candidates(navigation, coverage, point, radius, &mut tiles, revision, loan) {
                Ok(edges) => edges,
                Err(error) => {
                    provider_error = Some(error);
                    Vec::new()
                }
            }
        },
        from,
        goal,
        LIMITS,
    );
    // The source callback cannot return Result. An empty provisional list MUST
    // NOT turn missing receipts into authoritative no-route/partial directions.
    if let Some(error) = provider_error {
        return error;
    }
    if navigation.revision() != revision {
        return Reply::Error {
            revision,
            kind: "stale",
            reason: "navigation changed during directions query",
        };
    }
    let actual = match result {
        Ok(Some(way)) => way,
        Ok(None) => return Reply::NoRoute { revision },
        Err(e) => return error(revision, e),
    };
    let way = match checked_way(actual, goal, revision) {
        Ok(way) => way,
        Err(error) => return error,
    };
    // A real graph edge can extend beyond its source tile/map. Directions must
    // not advertise an authored waypoint outside this native map's coverage.
    for &point in way.actual.line().pts() {
        if coverage.at(point).is_none() {
            return Reply::Outside { revision, point };
        }
    }
    let reply = Reply::Ready {
        revision,
        from: [from.x, from.y, from.h],
        goal,
        way,
    };
    if navigation.revision() != revision {
        return Reply::Error {
            revision,
            kind: "stale",
            reason: "navigation changed during directions publication",
        };
    }
    reply
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::routing::find_way;
    #[test]
    fn actual_police_metadata_worker_leaves_room_for_real_directions_under_same_global_cap() {
        crate::navigation::tests::police_metadata_worker_directions_check(
            |nav,coverage,from,goal|match query(nav,coverage,from,goal) {
                Reply::Ready{..}=>true,
                Reply::Error{kind:"limit",reason:"retained graph budget",..}=>false,
                other=>panic!("unexpected actual directions result: {other:?}"),
            },
        );
    }
    use sop_core::network::{DriveGraph, RawStreetEdge};
    fn same_source(actual: &serde_json::Value, expected: &serde_json::Value) {
        use serde_json::Value;
        match (actual, expected) {
            (Value::Number(a), Value::Number(b)) => {
                assert!((a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8)
            }
            (Value::Array(a), Value::Array(b)) => {
                assert_eq!(a.len(), b.len());
                for (a, b) in a.iter().zip(b) {
                    same_source(a, b)
                }
            }
            (Value::Object(a), Value::Object(b)) => {
                assert_eq!(a.len(), b.len());
                for (k, a) in a {
                    same_source(a, &b[k])
                }
            }
            _ => assert_eq!(actual, expected),
        }
    }
    #[test]
    fn borrowed_serialization_keeps_existing_actual_source_directions() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/routing.json")).unwrap();
        let data = &fixture["datasets"][1];
        let mut graph = DriveGraph::default();
        let _receipts: Vec<_> = data["batches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| {
                graph
                    .add_batch(
                        serde_json::from_value::<Vec<RawStreetEdge>>(b["drive"].clone()).unwrap(),
                    )
                    .unwrap()
            })
            .collect();
        let case = &data["driving"][1];
        let from = Driver {
            x: case["from"]["x"].as_f64().unwrap(),
            y: case["from"]["y"].as_f64().unwrap(),
            h: case["from"]["h"].as_f64().unwrap(),
        };
        let goal = [
            case["goal"]["x"].as_f64().unwrap(),
            case["goal"]["y"].as_f64().unwrap(),
        ];
        let before = graph.budget().usage();
        let mut n = 0;
        let way = find_way(
            &graph,
            &mut |point, radius| {
                let q = &case["near"][n];
                n += 1;
                same_source(&serde_json::to_value(point).unwrap(), &q["point"]);
                assert_eq!(radius, q["radius"].as_f64().unwrap());
                q["edges"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| {
                        graph
                            .edges()
                            .iter()
                            .find(|e| e.serial().0 == id.as_u64().unwrap())
                            .unwrap()
                            .clone()
                    })
                    .collect()
            },
            from,
            goal,
            LIMITS,
        )
        .unwrap()
        .unwrap();
        let way = checked_way(way, goal, 12).unwrap();
        let reply = Reply::Ready {
            revision: 12,
            from: [from.x, from.y, from.h],
            goal,
            way,
        };
        bounded_reply(&reply, 12).unwrap();
        let json = serde_json::to_value(&reply).unwrap();
        let expected = &case["expected"];
        assert_eq!(json["reached"], expected["reached"]);
        assert_eq!(json["levels"], expected["levels"]);
        same_source(&json["turns"], &expected["turns"]);
        assert_eq!(
            json["points"].as_array().unwrap().len(),
            expected["line"]["pts"].as_array().unwrap().len()
        );
        for (actual, expected) in json["points"]
            .as_array()
            .unwrap()
            .iter()
            .zip(expected["line"]["pts"].as_array().unwrap())
        {
            for k in 0..2 {
                assert!((actual[k].as_f64().unwrap() - expected[k].as_f64().unwrap()).abs() < 1e-8);
            }
        }
        let edges: Vec<_> = json["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["serial"].as_u64().unwrap())
            .collect();
        assert_eq!(serde_json::to_value(edges).unwrap(), expected["edges"]);
        drop(reply);
        let after = graph.budget().usage();
        assert_eq!(
            (after.bytes, after.points, after.edges, after.references),
            (before.bytes, before.points, before.edges, before.references)
        );
    }
    #[test]
    fn response_cap_refuses_crossing_boundary_without_an_encoded_allocation() {
        use io::Write;
        let mut count = Count(MAX_REPLY_BYTES - 3);
        assert_eq!(count.write(&[1, 2, 3]).unwrap(), 3);
        assert!(count.write(&[4]).is_err());
    }
}
