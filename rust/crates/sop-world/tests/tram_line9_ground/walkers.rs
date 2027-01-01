//! The footway ends inside the clearance band at both ends of the
//! crossing by Učňovská. The adjoining service street runs along it.
use super::{AssetSource, Files, MapIndex, TileBytes, TileId, ready};
use sop_core::{
    city_identity::CityIds,
    crowd::{Crowd, Environment, Error, Limits, Obstruction, Spot},
    network::{RawStreetEdge, WalkBatch, WalkGraph},
    play::{Ground, TramTrack},
};
use std::sync::Arc;

struct WalkStrip {
    tiles: Vec<Arc<sop_world::bounded::World>>,
    signals: sop_world::signals::Source,
    time: f64,
}
impl WalkStrip {
    fn new(xs: impl IntoIterator<Item = i32>) -> (Self, WalkGraph, WalkBatch) {
        Self::from_row(xs, 66)
    }

    fn from_row(xs: impl IntoIterator<Item = i32>, y: i32) -> (Self, WalkGraph, WalkBatch) {
        let files = Files(std::env::var_os("SOP_PRAGUE_DATA").unwrap().into());
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let mut graph = WalkGraph::default();
        let mut edges = Vec::new();
        let mut tiles = Vec::new();
        for x in xs {
            let id = TileId(x, y);
            let raw: serde_json::Value =
                serde_json::from_slice(&ready(files.read(&format!("tiles/{x}_{y}.json"))).unwrap())
                    .unwrap();
            edges
                .extend(serde_json::from_value::<Vec<RawStreetEdge>>(raw["walk"].clone()).unwrap());
            let tile = ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_source_ground()
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .build_r1(index.clone(), Some(context.clone()), None, || false)
                .unwrap();
            tiles.push(tile.world.clone());
        }
        let batch = graph.add_batch(edges).unwrap();
        let signals = sop_world::signals::Source::decode(
            index,
            &ready(files.read("signals.json")).unwrap(),
            graph.budget(),
        )
        .unwrap();
        (
            Self {
                tiles,
                signals,
                time: 288300.,
            },
            graph,
            batch,
        )
    }
    fn at(&self, x: f64, y: f64) -> Option<&sop_world::bounded::World> {
        self.tiles
            .iter()
            .find(|t| {
                let [a, b, c, d] = t.bounds;
                x >= a && x < c && y >= b && y < d
            })
            .map(|t| t.as_ref())
    }
    fn track(&self, x: f64, y: f64) -> bool {
        self.at(x, y).is_some_and(|t| {
            t.crossing_rail(x, y, 0, [1., 0.]) || t.crossing_rail(x, y, 0, [0., 1.])
        })
    }
}
impl Environment for WalkStrip {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<TramTrack> {
        sop_world::bounded::World::walking_track(x, y, level, |u, v| self.at(u, v))
    }
    fn signals(&self) -> Option<(&sop_core::signals::Catalogue, f64)> {
        Some((self.signals.catalogue(), self.time))
    }
    fn cell(&self, x: f64, y: f64) -> Result<u8, Error> {
        Ok(self.at(x, y).map_or(255, |w| w.grid_at(x, y)))
    }
    fn fence(&self, x: f64, y: f64, r: f64, up: f64) -> Result<bool, Error> {
        self.at(x, y)
            .map_or(Ok(true), |w| w.crowd_fence(x, y, r, up, &|_, _| true))
    }
    fn road(&self, x: f64, y: f64) -> Result<Option<bool>, Error> {
        Ok(self.at(x, y).and_then(|w| w.road_at(x, y)))
    }
    fn obstacles(
        &self,
        _: f64,
        _: f64,
        _: f64,
        _: &mut dyn FnMut(Obstruction),
    ) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn ohrada_track_continues_across_the_tile_edge() {
    let (env, _, _) = WalkStrip::from_row([70], 65);
    // A walker on Hartigova was on the south side of the tile edge
    // while the centre of the adjacent track continued just north.
    for [x, y] in [[241.259517, 3429.138896], [243.159889, 3429.850917]] {
        let t = env.tram_track(x, y, 0).expect("rail across the seam");
        assert!((1.45..1.65).contains(&t.side), "{t:?}");
        assert!(t.along[0] > 0.94 && t.along[1] > 0.25);
        assert!(env.track(x, y));
        assert!(env.tram_track(x, y, 1).is_none());
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn biskupcova_walkway_stays_clear_of_the_smoothed_route() {
    let (env, _, _) = WalkStrip::from_row([70], 65);
    // Both samples were just outside the mapped 1.65 m road envelope
    // but inside it when measured against the actual line 9 centreline.
    for [x, y] in [[210.430971, 3290.392509], [209.748055, 3292.468315]] {
        assert!(!env.track(x, y));
        let rail = env.tram_track(x, y, 0).expect("walking clearance");
        assert!((1.65..1.66).contains(&rail.side.abs()), "{rail:?}");
        assert!(env.tram_track(x, y, 1).is_none());
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn spojovaci_walk_on_the_pavement_and_cross_both_tracks() {
    let (mut env, graph, _batch) = WalkStrip::new(77..=78);
    let mut spots = Vec::new();
    for edge in graph.edges() {
        let n = (edge.path().length() / 6.).ceil() as usize;
        for i in 0..n {
            let station = (i as f64 + 0.5) * edge.path().length() / n as f64;
            let p = edge.path().at(station);
            if (2300. ..=2370.).contains(&p.x) && (3562. ..=3595.).contains(&p.y) {
                spots.push(Spot {
                    edge: edge.clone(),
                    station,
                });
            }
        }
    }
    let ids = CityIds::new(graph.budget(), spots.len()).unwrap();
    let dt = 1. / 30.;
    for direction in [0.25, 0.75] {
        let mut crowd = Crowd::new(&graph, Limits::streamed(&graph, spots.len())).unwrap();
        let mut last = Vec::new();
        for (i, start) in spots.iter().enumerate() {
            let mut first = [direction, if i % 2 == 0 { 0.95 } else { 0.05 }].into_iter();
            let p = crowd
                .prepare_at(&graph, &env, start.clone(), Default::default(), &mut || {
                    first.next().unwrap_or(0.5)
                })
                .unwrap();
            assert!(
                !env.track(p.x, p.y),
                "spawn on {} at {} {}",
                p.edge.raw().id,
                p.x,
                p.y
            );
            last.push(([p.x, p.y], None, 0.));
            crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
        }
        let mut crossed = 0;
        for step in 0..900 {
            env.time = 288300. + step as f64 * dt;
            crowd
                .update(
                    &graph,
                    &env,
                    dt,
                    &[],
                    None,
                    1.,
                    &mut || 0.5,
                    &mut |_| true,
                    &mut |_, _| true,
                )
                .unwrap();
            for ((prev, start, along), a) in last.iter_mut().zip(crowd.people()) {
                let p = a.person();
                let (dx, dy) = (p.x - prev[0], p.y - prev[1]);
                if env.track(p.x, p.y) {
                    start.get_or_insert(prev[1]);
                    let rail = env.tram_track(p.x, p.y, 0).unwrap();
                    assert!(env.tram_track(p.x, p.y, 1).is_none());
                    let [x, y] = rail.along;
                    if (dx * x + dy * y).abs() > (dy * x - dx * y).abs() {
                        *along += dx.hypot(dy);
                        assert!(*along < 0.5, "walking along track on {}", p.edge.raw().id);
                    } else {
                        *along = 0.;
                    }
                } else {
                    if start.take().is_some_and(|y| (p.y - y).abs() > 5.) {
                        crossed += 1;
                    }
                    *along = 0.;
                }
                *prev = [p.x, p.y];
            }
        }
        assert!(crossed > 0, "walkers never crossed both tracks");
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn paths_beside_tracks_in_neighbouring_tiles_leave_room_for_walkers() {
    // At Kolbenova and Černokostelecká the measured kerb ends just
    // over a tile edge. The third spot is the corner of a bridge tile.
    for (i, j, x, y, level) in [
        (81, 75, 2939.606, 5680.688, 0),
        (87, 60, 4437.090, 1931.473, 0),
        (50, 41, -4813.836, -2570.485, 1),
    ] {
        let (mut env, _, _) = WalkStrip::from_row([i], j);
        assert!(env.tram_track(x, y, level).is_none());
        let [a, b, _, _] = env.at(x, y).unwrap().bounds;
        let xs = if x - a < 2. { i - 1..=i } else { i..=i };
        let row = if y - b < 2. { j - 1 } else { j + 1 };
        let (next, _, _) = WalkStrip::from_row(xs, row);
        env.tiles.extend(next.tiles);
        assert!(env.tram_track(x, y, level).is_some(), "{i}_{j}");
        assert!(env.tram_track(x, y, 1 - level).is_none(), "{i}_{j}");
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn walkers_observe_the_rails_on_their_own_deck() {
    // Two passages along the westbound track, including the seam of
    // the two underpass tiles. The surface road above must stay open.
    let (env, _, _) = WalkStrip::from_row([60, 61], 63);
    for (x, y) in [
        (-2080.164930, 2895.807543),
        (-2082.359168, 2895.872088),
        (-2064.645509, 2897.177456),
        (-2062.411645, 2897.639375),
    ] {
        let city = env.at(x, y).unwrap();
        assert_eq!(city.tram_level(x, y), Some(-1));
        let axis = city.tram_track(x, y, -1).expect("rail in the underpass");
        assert!(axis.along[0].abs() > 0.9);
        assert!(axis.side.abs() <= 1.65);
        assert!(city.crossing_rail(x, y, -1, [0., 1.]));
        assert!(city.tram_track(x, y, 0).is_none());
        assert!(!city.crossing_rail(x, y, 0, [0., 1.]));
    }
    // The converse on most Legií. Both source lines describe this
    // elevated track, neither of them may close the ground below.
    let (env, _, _) = WalkStrip::from_row([53], 61);
    let (x, y) = (-3938.85, 2411.65);
    let city = env.at(x, y).unwrap();
    assert_eq!(city.tram_level(x, y), Some(1));
    assert!(city.tram_track(x, y, 1).is_some());
    assert!(city.tram_track(x, y, 0).is_none());
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn andel_scatter_starts_off_the_track_even_when_the_entire_link_is_on_it() {
    use sop_core::crowd::SpawnProgress;

    let (env, graph, _batch) = WalkStrip::from_row([51], 57);
    // Each busway is split into tiny links at the crossing. Even
    // trying the other end and the other side can leave a walker
    // inside the tracks. Exercise direct and streamed population.
    for id in [
        "4599699671>4599701612>0",
        "4599701586>4718293058>0",
        "4599701612>6371476020>0",
    ] {
        let edge = graph.edges().iter().find(|e| e.raw().id == id).unwrap();
        for fraction in [0.25, 0.75] {
            let spot = Spot {
                edge: edge.clone(),
                station: edge.path().length() * fraction,
            };
            let at = edge.path().at(spot.station);
            for variant in 0..12 {
                let draws = [
                    if variant % 2 == 0 { 0.25 } else { 0.75 },
                    if variant % 4 < 2 { 0.05 } else { 0.95 },
                    [0.01, 0.5, 0.99][variant / 4],
                ];
                let make = || Crowd::new(&graph, Limits::streamed(&graph, 1)).unwrap();
                let mut direct = make();
                let mut first = draws.into_iter();
                let p = direct
                    .prepare_at(&graph, &env, spot.clone(), Default::default(), &mut || {
                        first.next().unwrap_or(0.5)
                    })
                    .unwrap();
                assert!(
                    env.tram_track(p.x, p.y, 0).is_none(),
                    "{id} {fraction} {variant}"
                );
                assert!((p.x - at.x).hypot(p.y - at.y) < 17.);
                let mut streamed = make();
                let mut c = streamed.begin_population_add(&graph, spot.clone()).unwrap();
                let mut first = draws.into_iter();
                let progress = streamed
                    .advance_spawn_at_cursor(
                        &mut c,
                        &env,
                        Default::default(),
                        &mut || first.next().unwrap_or(0.5),
                        &mut |_| true,
                    )
                    .unwrap();
                assert_eq!(progress, SpawnProgress::Ready);
                let q = streamed.pending().unwrap();
                assert_eq!(
                    (p.x, p.y, p.station, p.edge.serial()),
                    (q.x, q.y, q.station, q.edge.serial())
                );
            }
        }
    }
}

#[test]
#[ignore = "uses the installed native Praha bank"]
fn chmelnice_crossing_and_ohrada_fork_have_safe_spawn_positions() {
    let (env, graph, _batch) = WalkStrip::new([70, 71, 72, 74, 75]);
    let ids = CityIds::new(graph.budget(), 1).unwrap();
    // At Chmelnice only one approach has pavement in reach. At the
    // fork the measured kerb on one side lands on the double track.
    for (id, station) in [
        ("13971219074>13971219077>0", 1.6),
        ("13971219074>13971219077>0", 4.7),
        ("21673418>371093070>0", 2.5),
        ("21673418>371093070>0", 7.5),
        ("21673418>371093070>0", 12.6),
        ("21673416>1490033896>0", 2.3),
    ] {
        let edge = graph.edges().iter().find(|e| e.raw().id == id).unwrap();
        for direction in [0.25, 0.75] {
            for side in [0.05, 0.95] {
                for lane in [0.1, 0.5, 0.8] {
                    let mut group = Crowd::new(&graph, Limits::streamed(&graph, 1)).unwrap();
                    let spot = Spot {
                        edge: edge.clone(),
                        station,
                    };
                    let mut first = [direction, side, lane].into_iter();
                    group
                        .prepare_at(&graph, &env, spot, Default::default(), &mut || {
                            first.next().unwrap_or(0.5)
                        })
                        .unwrap();
                    group.admit(&ids, &mut |_| true).unwrap().unwrap();
                    let p = group.people()[0].person();
                    assert!(
                        !env.track(p.x, p.y),
                        "{id} {station} {direction} {side} {lane}"
                    );
                }
            }
        }
    }
}
