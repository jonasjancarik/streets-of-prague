//! Cold Source route descriptors. No actors or timetable RNG are drawn.
use crate::{MapIndex, asset_hash::sha256, timetables::TramDocument};
use anyhow::{Context, Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    trams::Line,
};
use std::{mem::size_of, sync::Arc};
pub const LINE_INDEX: usize = 14;
pub const REFERENCE: &str = "15";
pub struct PreparedService {
    pub index: Arc<MapIndex>,
    pub line: Arc<Line>,
    pub lines: Vec<Arc<Line>>,
    pub population_capacity: usize,
    pub source_sha256: [u8; 32],
    pub source_bytes: usize,
    _map: GraphMemory,
}
impl PreparedService {
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(size_of::<Self>()
            + self.index.retained_bytes()?
            + self
                .lines
                .iter()
                .map(|l| l.retained_bytes() + 2 * size_of::<usize>())
                .sum::<usize>()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + 4 * size_of::<usize>())
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        Arc::ptr_eq(&self.index, index)
    }
    /// Caller reserves bounded IO/DOM staging before decoding the document and
    /// retains actual input/map pins through worker completion/cancellation.
    pub fn prepare(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        ensure!(
            document
                .lines()
                .get(LINE_INDEX)
                .is_some_and(|l| l["ref"] == REFERENCE),
            "real line15 absent"
        );
        Self::selected(index, document, bytes, budget, cancel, &[LINE_INDEX])
    }
    pub fn prepare_all(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        let count = document.lines().len();
        ensure!(count > 0 && count <= 64, "complete tram route count");
        let order = std::array::from_fn::<_, 64, _>(|i| i);
        Self::selected(index, document, bytes, budget, cancel, &order[..count])
    }
    fn selected(
        index: Arc<MapIndex>,
        document: &TramDocument,
        bytes: &[u8],
        budget: &GraphBudget,
        cancel: &impl Fn() -> bool,
        order: &[usize],
    ) -> Result<Arc<Self>> {
        ensure!(!cancel(), "tram service cancelled");
        ensure!(bytes.len() <= 1024 * 1024, "tram actual source byte bound");
        let map = budget.reserve_memory(
            index.retained_bytes()?
                + size_of::<Self>()
                + order.len() * (size_of::<Arc<Line>>() + 2 * size_of::<usize>())
                + 2 * size_of::<usize>(),
        )?;
        let mut lines = Vec::with_capacity(order.len());
        let mut capacity = 0usize;
        for &route in order {
            ensure!(!cancel(), "tram service cancelled");
            let line = prepare_route(document, route, budget)?;
            capacity = capacity
                .checked_add(line.maximum_population()?)
                .context("tram population overflow")?;
            ensure!(
                capacity <= sop_core::trams::MAX_TRAMS,
                "complete tram population bound"
            );
            lines.push(line);
        }
        ensure!(!cancel(), "tram service cancelled");
        let line = lines[0].clone();
        Ok(Arc::new(Self {
            index,
            line,
            lines,
            population_capacity: capacity,
            source_sha256: sha256(bytes),
            source_bytes: bytes.len(),
            _map: map,
        }))
    }
}

fn prepare_route(document: &TramDocument, route: usize, budget: &GraphBudget) -> Result<Arc<Line>> {
    let l = document
        .lines()
        .get(route)
        .context("actual tram route absent")?;
    let text = |v: &serde_json::Value| -> Result<String> {
        let s = v.as_str().context("tram source text")?;
        ensure!(s.len() <= 4096, "tram source text limit");
        Ok(s.into())
    };
    let number = |v: &serde_json::Value| -> Result<f64> {
        v.as_f64()
            .filter(|v| v.is_finite())
            .context("tram source finite number")
    };
    let pts = l["pts"].as_array().context("tram actual path")?;
    ensure!(pts.len() <= 16384, "tram actual path budget");
    let points = pts
        .iter()
        .map(|p| Ok([number(&p[0])?, number(&p[1])?]))
        .collect::<Result<Vec<_>>>()?;
    let stops = l["stops"].as_array().context("tram actual stops")?;
    ensure!(stops.len() <= 2048, "tram actual stop budget");
    let stops = stops
        .iter()
        .map(|h| {
            Ok((
                number(&h[0])?,
                text(&h[1])?,
                h.get(2).filter(|p| !p.is_null()).map(&text).transpose()?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let turns = l["turns"].as_array().context("tram actual turns")?;
    ensure!(turns.len() <= 2048, "tram turn budget");
    let turns = turns
        .iter()
        .map(|t| Ok((number(&t["at"])?, number(&t["to"])?, text(&t["where"])?)))
        .collect::<Result<Vec<_>>>()?;
    let speeds = l["speed"].as_array().context("tram actual speed limits")?;
    ensure!(speeds.len() <= 16384, "tram speed budget");
    let limits = speeds
        .iter()
        .map(|p| Ok((number(&p[0])?, number(&p[1])?)))
        .collect::<Result<Vec<_>>>()?;
    let line = Arc::new(Line::prepare(
        budget,
        text(&l["ref"])?,
        l.get("colour")
            .filter(|p| !p.is_null())
            .map(&text)
            .transpose()?,
        text(&l["from"])?,
        text(&l["to"])?,
        points,
        stops,
        turns,
        limits,
        [number(&l["ends"][0])?, number(&l["ends"][1])?],
        document.timetable(route)?,
    )?);
    Ok(line)
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        clock::Clock,
        money::{PidRide, Wallet},
        network::NetworkError,
        traffic::{CarKey, Obstacle},
        trams::{Ride, Scene, Service, WorldSteps},
    };
    struct Empty;
    impl Scene for Empty {
        fn seen(&self, _: [f64; 2]) -> bool {
            false
        }
        fn near(
            &self,
            _: [f64; 2],
            _: f64,
            _: &mut dyn FnMut(Obstacle) -> Result<(), NetworkError>,
        ) -> Result<(), NetworkError> {
            Ok(())
        }
        fn car(&self, _: CarKey) -> Result<sop_core::trams::CarInfo, NetworkError> {
            Err(NetworkError::Invalid("no actual car in CPU source case"))
        }
    }
    #[test]
    fn actual_line15_source_population_far_steps_and_rider_readiness_are_preserved() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let bytes = std::fs::read(root.join("lines.json")).unwrap();
        let doc = crate::timetables::parse_trams(&bytes, Default::default()).unwrap();
        let budget = GraphBudget::new(Default::default());
        let ready =
            PreparedService::prepare(index.clone(), &doc, &bytes, &budget, &|| false).unwrap();
        assert!(ready.owns_map(&index));
        assert_eq!(ready.line.reference, "15");
        assert_eq!(ready.line.halts.len(), 56);
        let mut clock = Clock {
            t: 43200.,
            linked_time: false,
        };
        let mut draws = 0;
        let mut random = || {
            draws += 1;
            0.5
        };
        let mut service = Service::new(ready.line.clone(), &budget, &clock, &mut random).unwrap();
        assert_eq!(service.actors().len(), 9);
        for _ in 0..600 {
            clock.advance(1. / 60.);
            service
                .update(
                    &clock,
                    1. / 60.,
                    [-4191.7086831193865, 2248.0276864637276],
                    650.,
                    &Empty,
                    false,
                    &mut random,
                )
                .unwrap();
        }
        assert_eq!(draws, 19);
        // One actual Source Trams execution, same selected line and 600 ordinary
        // steps. No browser oracle corpus or native placement is constructed.
        for (i, speed, station, halt) in [
            (0, 11.137499999999994, 1763.607902899872, 4),
            (2, 8.333333333333334, 8582.612097832658, 17),
            (8, 1.3017780082850654, 29033.791046642684, 52),
        ] {
            let v = &service.actors()[i];
            assert!((v.speed - speed).abs() < 1e-7);
            assert!((v.station - station).abs() < 1e-7);
            assert_eq!(v.halt, halt);
            assert_eq!(v.kind.name(), "T3");
            assert!(!v.rider);
        }
        let p = service.actors()[0].parts[1];
        assert_eq!(
            Ride::boardable(&service, [p.x, p.y]),
            None,
            "no actual published model may be replaced by a readiness bool"
        );
        assert!(
            Ride::default()
                .board(&mut service, sop_core::trams::TramId(0))
                .is_err()
        );
        let used = budget.usage().bytes;
        let mut board = sop_core::trams::board::Board::new(ready.line.clone(), &budget).unwrap();
        let halt = ready
            .line
            .halts
            .iter()
            .find(|h| h.name == "Újezd" && h.platform.as_deref() == Some("B"))
            .unwrap();
        let at = ready.line.at(halt.station);
        board.update(&service, 0.25, [at.x, at.y], true).unwrap();
        assert_eq!(board.selected().unwrap().1.name, "Újezd");
        assert!(board.rows().len() <= 12);
        assert!(board.rows().windows(2).all(|p| p[0].eta <= p[1].eta));
        board.update(&service, 0.25, [at.x, at.y], false).unwrap();
        assert!(board.selected().is_none());
        drop(board);
        assert_eq!(
            budget.usage().bytes,
            used,
            "real stop board releases its exact graph-owned capacity"
        );
        let steps = WorldSteps::new(1. / 60., 6., false).unwrap();
        assert_eq!(steps.count, 6);
        assert!(steps.dt <= 1. / 60.);
        assert_eq!(steps.real_dt, 1. / 60.);
        let mut wallet = Wallet::default();
        let mut pid = PidRide::default();
        pid.board(&mut wallet, clock.t);
        pid.update(steps.real_dt);
        assert!((pid.left - (10. - 1. / 60.)).abs() < 1e-12);
        assert_eq!(WorldSteps::new(1. / 60., 12., true).unwrap().count, 0);
        // Same actual document, one global Source owner: raw route order is not
        // public-ref deduplication (3 and22 each have two genuine route variants).
        let before_all = budget.usage().bytes;
        let all =
            PreparedService::prepare_all(index.clone(), &doc, &bytes, &budget, &|| false).unwrap();
        assert_eq!(all.lines.len(), 37);
        assert_eq!(all.population_capacity, 442);
        assert_eq!(all.lines.iter().filter(|l| l.reference == "3").count(), 2);
        assert_eq!(all.lines.iter().map(|l| l.halts.len()).sum::<usize>(), 2552);
        let mut count = 0;
        let fleet = Service::new_all(all.lines.clone(), &budget, &clock, &mut || {
            count += 1;
            0.5
        })
        .unwrap();
        assert_eq!(fleet.actors().len(), 271);
        assert_eq!(count, 579);
        // Same cold transaction used by native startup/load: a discarded
        // candidate never adopts its constructor stream into the live session.
        let live = sop_core::random::SessionRandom::default();
        let mut candidate = live;
        let candidate_fleet =
            Service::new_all(all.lines.clone(), &budget, &clock, &mut || candidate.draw()).unwrap();
        assert_eq!(candidate.draws(), 579);
        assert_eq!(live.draws(), 0);
        drop(candidate_fleet);
        let mut refused = live;
        let tiny = GraphBudget::new(sop_core::network::GraphLimits {
            bytes: 1,
            ..Default::default()
        });
        assert!(
            Service::new_all(all.lines.clone(), &tiny, &clock, &mut || refused.draw()).is_err()
        );
        assert_eq!(
            refused.draws(),
            0,
            "resource refusal precedes Source constructor draws"
        );
        let mut expected = live;
        for _ in 0..579 {
            expected.draw();
        }
        assert_eq!(
            candidate.draw(),
            expected.draw(),
            "next startup constructor receives the actual continued stream"
        );
        let mut platforms =
            sop_core::trams::board::Board::new_all(all.lines.clone(), &budget).unwrap();
        let halt = all.lines[14]
            .halts
            .iter()
            .find(|h| h.name == "Újezd" && h.platform.as_deref() == Some("B"))
            .unwrap();
        let at = all.lines[14].at(halt.station);
        platforms.update(&fleet, 0.25, [at.x, at.y], true).unwrap();
        assert_eq!(platforms.selected().unwrap().1.name, "Újezd");
        assert!(platforms.rows().iter().all(|r| r.route < 37));
        assert!(
            platforms.rows().iter().any(|r| r.route != 14),
            "the real platform board must include other genuine services"
        );
        drop(platforms);
        assert!(
            fleet
                .actors()
                .windows(2)
                .all(|a| a[0].line <= a[1].line && a[0].id.0 + 1 == a[1].id.0)
        );
        assert!(
            fleet.retained_bytes() < 2 * 1024 * 1024,
            "spatial pool must scale with real cells, not buckets squared"
        );
        drop(fleet);
        drop(all);
        assert_eq!(budget.usage().bytes, before_all);
        let cancel_calls = std::cell::Cell::new(0);
        assert!(
            PreparedService::prepare_all(index.clone(), &doc, &bytes, &budget, &|| {
                let n = cancel_calls.get();
                cancel_calls.set(n + 1);
                n > 1
            })
            .is_err()
        );
        assert_eq!(
            budget.usage().bytes,
            before_all,
            "canceled partial route preparation must retire its actual charges"
        );
        drop(service);
        drop(ready);
        assert_eq!(
            budget.usage().bytes,
            0,
            "line/map/actors retain their actual graph charges only while owned"
        );
    }
}
