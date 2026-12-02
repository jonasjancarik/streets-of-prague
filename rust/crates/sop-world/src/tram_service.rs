//! Cold, complete real line15 descriptor. No actors or timetable RNG are drawn.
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
    pub source_sha256: [u8; 32],
    pub source_bytes: usize,
    _map: GraphMemory,
}
impl PreparedService {
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(size_of::<Self>()
            + self.index.retained_bytes()?
            + self.line.retained_bytes()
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
        ensure!(!cancel(), "tram service cancelled");
        ensure!(
            bytes.len() <= 16 * 1024 * 1024,
            "tram service source read budget"
        );
        let l = document
            .lines()
            .get(LINE_INDEX)
            .context("real line15 absent")?;
        ensure!(
            l["ref"] == REFERENCE,
            "this NativeKnown profile requires actual Praha line14/ref15"
        );
        let map = budget
            .reserve_memory(index.retained_bytes()? + size_of::<Self>() + 2 * size_of::<usize>())?;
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
            document.timetable(LINE_INDEX)?,
        )?);
        ensure!(!cancel(), "tram service cancelled");
        Ok(Arc::new(Self {
            index,
            line,
            source_sha256: sha256(bytes),
            source_bytes: bytes.len(),
            _map: map,
        }))
    }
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
        drop(service);
        drop(ready);
        assert_eq!(
            budget.usage().bytes,
            0,
            "line/map/actors retain their actual graph charges only while owned"
        );
    }
}
