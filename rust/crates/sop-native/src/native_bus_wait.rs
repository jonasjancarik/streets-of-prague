//! BusStops.due -> main.ts send -> Traffic.sendBus. Each draw chooses its
//! own road query. A delayed tile resumes the same pair of draws.
use super::*;

#[derive(Clone, Copy)]
struct Draw {
    choice: usize,
    back: f64,
}

pub(crate) struct Search {
    player: [f64; 2],
    camera: [f64; 2],
    radius: f64,
    attempts: u8,
    draw: Option<Draw>,
}

impl Search {
    pub(crate) fn new(player: [f64; 2], camera: [f64; 2], radius: f64) -> Self {
        Self {
            player,
            camera,
            radius,
            attempts: 0,
            draw: None,
        }
    }

    fn next(&mut self, count: usize, random: &mut dyn FnMut() -> f64) -> Option<Draw> {
        if self.attempts >= 4 || count == 0 {
            return None;
        }
        Some(*self.draw.get_or_insert_with(|| Draw {
            choice: (random() * count as f64).floor() as usize,
            back: 220. + random() * 180.,
        }))
    }

    fn reject(&mut self) {
        self.draw = None;
        self.attempts += 1;
    }

    fn clear(&self, world: &impl Ground, x: f64, y: f64) -> bool {
        (x - self.camera[0]).hypot(y - self.camera[1]) > self.radius
            && sop_core::buses::life_spot(world, self.player, [x, y], 25.)
    }
}

impl State {
    pub(crate) fn poll_waiting(
        &mut self,
        search: &mut Search,
        traffic: &NativeTraffic,
        nav: &Navigation,
        coverage: &Coverage,
        world: &impl Ground,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool> {
        while let Some(draw) = search.next(self.board.ways.len(), random) {
            let call = self.board.ways[draw.choice];
            let line = &self.assets.service.lines[call.line];
            if self.assets.service.routes.pilot.is_some() && line.reference == "227" {
                search.reject();
                continue;
            }
            let (along, centre, radius) =
                crate::native_bus_board::waiting_roads(line, call.halt, draw.back);
            coverage.around(centre, radius, &mut self.nearby)?;
            if nav.near(&self.nearby).is_err() {
                for &(_, tile) in self.nearby.entries() {
                    if !self.metadata_tiles.contains(&tile) {
                        ensure!(self.metadata_tiles.len() < 128, "waiting bus road interest");
                        self.metadata_tiles.push(tile);
                    }
                }
                self.hold = Some("waiting_road_metadata");
                return Ok(false);
            }
            if self.hold == Some("waiting_road_metadata") {
                self.hold = None;
            }
            let edges = nav.traffic_edges_within(coverage, centre, radius, &mut self.nearby)?;
            if self.select_at(
                traffic.core_traffic(),
                &nav.drive,
                call.line,
                along,
                &edges,
                world,
                &mut |x, y| search.clear(world, x, y),
            )? {
                break;
            }
            search.reject();
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::random::SessionRandom;

    #[test]
    fn metadata_holds_never_redraw_or_spend_an_attempt() {
        let mut rng = SessionRandom::default();
        let mut expected = rng;
        let mut search = Search::new([0.; 2], [0.; 2], 80.);
        assert!(search.next(0, &mut || rng.draw()).is_none());
        for attempt in 1..=4 {
            let choice = (expected.draw() * 9.).floor() as usize;
            let back = 220. + expected.draw() * 180.;
            for _ in 0..5 {
                let d = search.next(9, &mut || rng.draw()).unwrap();
                assert_eq!((d.choice, d.back), (choice, back));
                assert_eq!(rng.draws(), attempt * 2);
            }
            search.reject();
        }
        assert!(search.next(9, &mut || panic!()).is_none());
        assert_eq!(rng.draw(), expected.draw());
    }

    #[test]
    fn waiting_distance_and_visibility_use_distinct_origins() {
        struct Road;
        impl Ground for Road {
            fn ready(&self, _: f64, _: f64) -> bool {
                true
            }
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let search = Search::new([100., 0.], [0., 0.], 60.);
        for x in [60., 75., 125., 430.] {
            assert!(!search.clear(&Road, x, 0.));
        }
        for x in [61., 126., 429.] {
            assert!(search.clear(&Road, x, 0.));
        }
    }
}
