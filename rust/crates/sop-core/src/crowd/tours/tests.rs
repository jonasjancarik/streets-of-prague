use super::*;

#[test]
fn scene_rebind_cancellation_keeps_committed_release_prefix_and_current_remaining_group() {
    let (graph, _batch, mut crowd, ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    let guide = tours.groups[0].guide;
    let first = tours.groups[0].members[0].actor;
    tours.groups[0].until = 0.;
    tours.groups[0].left = 0;
    let generation = crowd.hold_generation;
    let available = ids.available();
    let mut support = 0;
    let mut draws = 0;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(2),
                &mut || {
                    draws += 1;
                    0.4
                },
                &mut |_, _| true,
                &mut |p| {
                    support += 1;
                    Ok(if support == 1 {
                        Some(p.person().support.clone())
                    } else {
                        None
                    })
                }
            )
            .unwrap(),
        Progress::Support
    );
    assert_eq!(first.person(&crowd).unwrap().state, State::Walk);
    assert!(first.person(&crowd).unwrap().hold.is_none());
    assert_eq!(tours.groups[0].members.len(), 7);
    assert_eq!(tours.pending_share(), Some(1.));
    let clock = tours.clock;
    let foreign = Crowd::new(
        &graph,
        Limits {
            people: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(matches!(
        tours.cancel_pending(&foreign),
        Err(Error::Invalid(_))
    ));
    assert!(tours.pending());
    tours.cancel_pending(&crowd).unwrap();
    assert!(!tours.pending());
    assert!(tours.pending.is_none());
    assert_eq!(tours.groups[0].members.len(), 6);
    assert!(tours.groups[0].members.iter().all(|m| m.actor != first));
    assert!(guide.person(&crowd).unwrap().kept);
    assert_eq!(crowd.hold_generation, generation);
    assert_eq!(ids.available(), available);
    assert_eq!(tours.clock, clock);
    // The next Source frame finishes only the remaining legitimate holds.
    tours.spawn_at = f64::INFINITY;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(3),
            &mut || {
                draws += 1;
                0.4
            },
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert!(tours.groups.is_empty());
    assert_eq!(tours.ended[EndReason::Done.index()], 1);
    assert!(!guide.person(&crowd).unwrap().kept);
    assert_eq!(crowd.people.len(), 17);
    assert_eq!(ids.available(), available);
    let _ = draws;
}
struct Clear;
impl Environment for Clear {
    fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
        Ok(0)
    }
    fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
        Ok(false)
    }
    fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
        Ok(Some(false))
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
fn setup() -> (
    WalkGraph,
    crate::network::WalkBatch,
    Crowd,
    CityIds,
    Box<Tours>,
) {
    setup_with_people(17)
}
fn setup_with_people(
    count: usize,
) -> (
    WalkGraph,
    crate::network::WalkBatch,
    Crowd,
    CityIds,
    Box<Tours>,
) {
    let mut graph = WalkGraph::default();
    let batch=graph.add_batch(serde_json::from_value(serde_json::json!([
        {"id":"a","u":"0","v":"1","pts":[[0,0],[20,0],[40,0],[60,0],[80,0],[100,0],[120,0],[140,0],[160,0],[180,0],[200,0]],"hw":"footway","width":4},
        {"id":"b","u":"1","v":"2","pts":[[200,0],[220,0],[240,0],[260,0],[280,0],[300,0]],"hw":"footway","width":4},
        {"id":"c","u":"1","v":"3","pts":[[200,0],[200,20]],"hw":"footway","width":4}
    ])).unwrap()).unwrap();
    let mut crowd = Crowd::new(
        &graph,
        Limits {
            people: count,
            ..Default::default()
        },
    )
    .unwrap();
    let ids = CityIds::new(graph.budget(), count).unwrap();
    for k in 0..count {
        crowd
            .prepare_at(
                &graph,
                &Clear,
                Spot {
                    edge: batch.edges()[0].clone(),
                    station: 5. + k as f64,
                },
                Wardrobe::default(),
                &mut || 0.4,
            )
            .unwrap();
        crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
    }
    let sights = std::array::from_fn(|i| Sight {
        name: source::STOPS[i].0,
        point: if i == 0 {
            [40., 0.]
        } else if i == 1 {
            [180., 0.]
        } else {
            [10_000. + i as f64 * 1000., 0.]
        },
    });
    let tours = Tours::new(&crowd, &graph, sights, source::bright_umbrella).unwrap();
    (graph, batch, crowd, ids, tours)
}
fn input(step: u64) -> Input {
    Input {
        stamp: (1, step),
        geometry: 1,
        dt: 0.05,
        at: [40., 0.],
        share: 1.,
        far: 330.,
    }
}
fn start_rng(draw: &mut usize) -> f64 {
    let i = *draw;
    *draw += 1;
    match i {
        0..=2 => 0.,
        3..=10 => (i as f64 - 3. + 0.1) / 17.,
        _ => 0.4,
    }
}
fn start(graph: &WalkGraph, crowd: &mut Crowd, tours: &mut Tours) {
    tours.spawn_at = -1.;
    let mut draws = 0;
    assert_eq!(
        tours
            .update(
                crowd,
                graph,
                &Clear,
                input(1),
                &mut || start_rng(&mut draws),
                &mut |_, _| true,
                &mut |p| Ok(Some(p.person().support.clone()))
            )
            .unwrap(),
        Progress::Ready
    );
    assert_eq!(draws, 49);
    assert_eq!(tours.groups.len(), 1);
}

#[test]
fn actual_source_family_holds_rng_clock_and_actors_until_all_real_floors_then_walks_loses_and_releases()
 {
    let (graph, _batch, mut crowd, ids, mut tours) = setup();
    let before = graph.budget().usage().bytes;
    let census: Vec<_> = crowd
        .people
        .iter()
        .map(|p| (p.id(), p.data.serial, p.data.x, p.data.y, p.revision))
        .collect();
    let available = ids.available();
    tours.spawn_at = -1.;
    let mut draws = 0;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(1),
                &mut || start_rng(&mut draws),
                &mut |_, _| true,
                &mut |_| Ok(None)
            )
            .unwrap(),
        Progress::Support
    );
    assert_eq!(draws, 49);
    assert_eq!(tours.clock, 0.05);
    assert!(tours.groups.is_empty());
    assert_eq!(
        crowd
            .people
            .iter()
            .map(|p| (p.id(), p.data.serial, p.data.x, p.data.y, p.revision))
            .collect::<Vec<_>>(),
        census
    );
    for _ in 0..3 {
        assert_eq!(
            tours
                .update(
                    &mut crowd,
                    &graph,
                    &Clear,
                    input(1),
                    &mut || panic!("held Source draw repeated"),
                    &mut |_, _| true,
                    &mut |_| Ok(None)
                )
                .unwrap(),
            Progress::Support
        );
        assert_eq!(tours.clock, 0.05);
    }
    assert!(matches!(
        tours.update(
            &mut crowd,
            &graph,
            &Clear,
            input(2),
            &mut || panic!(),
            &mut |_, _| true,
            &mut |_| Ok(None)
        ),
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(1),
                &mut || panic!("held operation rerolled"),
                &mut |_, _| true,
                &mut |p| Ok(Some(p.person().support.clone()))
            )
            .unwrap(),
        Progress::Ready
    );
    assert_eq!(tours.started, 1);
    assert_eq!(ids.available(), available);
    assert_eq!(crowd.people.len(), 17);
    let guide = tours.groups[0].guide;
    let gi = guide.index(&crowd).unwrap();
    assert!(crowd.people[gi].data.kept);
    assert_eq!(crowd.people[gi].data.speed, 0.9);
    assert_eq!(tours.groups[0].members.len(), 7);
    let keys: std::collections::BTreeSet<_> = tours.groups[0]
        .members
        .iter()
        .map(|m| serde_json::to_string(&m.hold.key).unwrap())
        .collect();
    assert_eq!(keys.len(), 7);
    assert!(
        tours.retained_bytes() <= graph.budget().usage().bytes - before + tours._memory.bytes()
    );
    tours.groups[0].until = 0.;
    let original = [crowd.people[gi].data.x, crowd.people[gi].data.y];
    for step in 2..202 {
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(step),
                &mut || 0.4,
                &mut |_, _| false,
                &mut |p| Ok(Some(p.person().support.clone())),
            )
            .unwrap();
        crowd
            .update_with_tours(
                &graph,
                None,
                &Clear,
                0.05,
                &[],
                None,
                1.,
                &mut || 0.4,
                &mut |_| true,
                &mut |_, _| true,
                Some(&mut tours),
            )
            .unwrap();
    }
    assert_eq!(tours.groups[0].phase, Phase::Walk);
    assert!(
        distance(
            crowd.people[gi].data.x - original[0],
            crowd.people[gi].data.y - original[1]
        ) > 1.
    );
    assert!(tours.groups[0].members.iter().all(|m| {
        m.actor
            .person(&crowd)
            .is_some_and(|p| p.state == State::Hold)
    }));
    crowd.people[gi].data.state = State::Flee;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(202),
            &mut || 0.4,
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert_eq!(tours.groups[0].phase, Phase::Lost);
    crowd.people[gi].data.state = State::Walk;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(203),
            &mut || 0.4,
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert_eq!(tours.groups[0].phase, Phase::Walk);
    // A real owner retirement, not a foreign pose, ends and releases this family.
    assert!(crowd.retire(guide.id));
    tours.spawn_at = f64::INFINITY;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(204),
            &mut || panic!("visible release has no draw"),
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert!(tours.groups.is_empty());
    assert_eq!(tours.ended[EndReason::GuideGone.index()], 1);
    assert_eq!(crowd.people.len(), 16);
    assert!(
        crowd
            .people
            .iter()
            .all(|p| p.data.hold.is_none() && !p.data.kept)
    );
}

#[test]
fn typed_hold_keys_reject_foreign_owner_ordinary_release_aba_and_survive_coordinator_reset() {
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    let m = tours.groups[0].members[0];
    assert!(
        !crowd
            .release_hold(
                &graph,
                &Clear,
                m.actor.id,
                m.hold.serial,
                false,
                &mut || panic!()
            )
            .unwrap()
    );
    let mut other = Crowd::new(
        &graph,
        Limits {
            people: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let foreign = other.next_hold_key().unwrap();
    assert!(matches!(
        crowd.move_hold(
            m.actor.id,
            Hold {
                key: foreign,
                ..m.hold
            }
        ),
        Err(Error::Invalid(_))
    ));
    let next = crowd.next_hold_key().unwrap();
    assert_ne!(next, m.hold.key);
    let mi = m.actor.index(&crowd).unwrap();
    crowd.people[mi].data.hold = Some(Hold {
        key: next,
        ..m.hold
    });
    assert!(!crowd.move_hold(m.actor.id, m.hold).unwrap());
    assert!(
        !crowd
            .release_hold_key(
                &graph,
                &Clear,
                m.actor.id,
                m.hold.key,
                m.hold.serial,
                false,
                &mut || panic!()
            )
            .unwrap()
    );
    let generation = crowd.hold_generation;
    tours.cancel_pending(&crowd).unwrap();
    drop(tours);
    let sights = std::array::from_fn(|i| Sight {
        name: source::STOPS[i].0,
        point: [i as f64, 0.],
    });
    let reset = Tours::new(&crowd, &graph, sights, source::bright_umbrella).unwrap();
    assert_eq!(crowd.hold_generation, generation);
    drop(reset);
    assert_ne!(crowd.next_hold_key().unwrap(), next);
    crowd.hold_generation = u64::MAX;
    assert!(matches!(crowd.next_hold_key(), Err(Error::Limit(_))));
    assert_eq!(crowd.hold_generation, u64::MAX);
}

#[test]
fn source_corner_preflight_holds_before_crowd_and_matches_exact_revision_and_point() {
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    tours.groups[0].until = 0.;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(2),
            &mut || 0.4,
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    let actor = tours.groups[0].guide;
    let gi = actor.index(&crowd).unwrap();
    crowd.people[gi].data.stuck = 1.6;
    let before = crowd.people[gi].data.clone();
    let revision = crowd.people[gi].revision;
    let clock = crowd.clock;
    let tick = crowd.tick;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(3),
                &mut || panic!("corner readiness must not draw"),
                &mut |_, _| false,
                &mut |_| Ok(None)
            )
            .unwrap(),
        Progress::Support
    );
    assert_eq!(crowd.clock, clock);
    assert_eq!(crowd.tick, tick);
    assert_eq!(
        [crowd.people[gi].data.x, crowd.people[gi].data.y],
        [before.x, before.y]
    );
    let tour_clock = tours.clock;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(3),
                &mut || panic!("held corner draw"),
                &mut |_, _| false,
                &mut |p| Ok(Some(p.person().support.clone()))
            )
            .unwrap(),
        Progress::Ready
    );
    assert_eq!(tours.clock, tour_clock);
    let q = Queries::new(&Clear, 100_000);
    let mut p = before.clone();
    crowd.past_corner(&q, &mut p, &mut || panic!("clear first corner draws none"));
    assert!(tours.corner_floor(actor.id, revision, &p).is_some());
    assert!(
        tours
            .corner_floor(actor.id, PoseRevision(revision.0 + 1), &p)
            .is_none()
    );
    p.x += 0.0001;
    assert!(tours.corner_floor(actor.id, revision, &p).is_none());
}

#[test]
fn exact_source_stops_share_routes_funding_and_current_layout() {
    assert_eq!(source::STOPS.len(), 23);
    assert_eq!(source::STOPS[0], ("Orloj", 14.42070, 50.08686));
    assert_eq!(source::share(12. * 3600., 0., 1.).unwrap(), 1.);
    assert_eq!(source::share(12. * 3600., 0.6, 1.).unwrap(), 0.4);
    assert_eq!(source::share(7. * 3600., 0., 1.).unwrap(), 0.);
    let (graph, batch, mut crowd, _ids, tours) = setup();
    let mut work = 0;
    let from = Spot {
        edge: batch.edges()[0].clone(),
        station: 10.,
    };
    let to = Spot {
        edge: batch.edges()[1].clone(),
        station: 50.,
    };
    let baseline = graph.budget().usage().bytes;
    let route = route::find(&mut crowd, &graph, &Clear, &from, &to, &mut work, 100_000)
        .unwrap()
        .unwrap();
    assert!(route.forward);
    assert_eq!(route.legs.len(), 1);
    assert!(Arc::ptr_eq(&route.legs[0].edge, &to.edge));
    assert!(route.legs[0].forward);
    assert!(work > 0);
    drop(route);
    assert_eq!(graph.budget().usage().bytes, baseline);
    let remaining = graph.budget().limits().bytes - graph.budget().usage().bytes;
    let blocker = graph.budget().reserve_memory(remaining - 1).unwrap();
    assert!(matches!(
        Tours::new(&crowd, &graph, tours.sights, source::bright_umbrella),
        Err(Error::Limit(_))
    ));
    drop(blocker);
    eprintln!(
        "actual bytes Hold={} OptionHold={} Person={} Civilian={} Crowd={} Tours={} Group={} Member={} Placement={} Corner={} Status={} GroupStatus={} roster17={} actualTourRetained={}",
        std::mem::size_of::<Hold>(),
        std::mem::size_of::<Option<Hold>>(),
        std::mem::size_of::<Person>(),
        std::mem::size_of::<Civilian>(),
        std::mem::size_of::<Crowd>(),
        std::mem::size_of::<Tours>(),
        std::mem::size_of::<Group>(),
        std::mem::size_of::<Member>(),
        std::mem::size_of::<Placement>(),
        std::mem::size_of::<corners::Corner>(),
        std::mem::size_of::<Status>(),
        std::mem::size_of::<GroupStatus>(),
        Crowd::roster_bytes(Limits {
            people: 17,
            ..Default::default()
        }),
        tours.retained_bytes()
    );
}

#[test]
fn skip_unavailable_start_finishes_the_same_tick_without_new_draws_or_actors() {
    let (graph, _batch, mut crowd, ids, mut tours) = setup();
    let before = graph.budget().usage().bytes;
    let available = ids.available();
    tours.spawn_at = -1.;
    let mut draws = 0;
    let progress = tours.update(&mut crowd, &graph, &Clear, input(1),
        &mut || start_rng(&mut draws), &mut |_, _| true, &mut |_| Ok(None)).unwrap();
    assert_eq!(progress, Progress::Support);
    let time = tours.clock;
    assert!(tours.skip_unavailable_start());
    assert!(!tours.skip_unavailable_start());
    assert_eq!(tours.update(&mut crowd, &graph, &Clear, input(1),
        &mut || panic!("duplicate spawn"), &mut |_, _| true, &mut |_| Ok(None)).unwrap(), Progress::Ready);
    assert_eq!(tours.clock, time);
    assert_eq!(tours.started, 0);
    assert_eq!(ids.available(), available);
    assert_eq!(graph.budget().usage().bytes, before);
}

#[test]
fn selected_start_cancellation_releases_all_staging_without_actors_or_reused_keys() {
    let (graph, _batch, mut crowd, ids, mut tours) = setup();
    let before = graph.budget().usage().bytes;
    let available = ids.available();
    let people: Vec<_> = crowd
        .people
        .iter()
        .map(|a| (a.id(), a.revision, a.data.serial, a.data.x, a.data.y))
        .collect();
    tours.spawn_at = -1.;
    let mut draws = 0;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(1),
                &mut || start_rng(&mut draws),
                &mut |_, _| true,
                &mut |_| Ok(None)
            )
            .unwrap(),
        Progress::Support
    );
    let generation = crowd.hold_generation;
    assert_eq!(generation, 8);
    assert!(graph.budget().usage().bytes > before);
    tours.cancel_pending(&crowd).unwrap();
    assert_eq!(graph.budget().usage().bytes, before);
    assert_eq!(ids.available(), available);
    assert_eq!(
        crowd
            .people
            .iter()
            .map(|a| (a.id(), a.revision, a.data.serial, a.data.x, a.data.y))
            .collect::<Vec<_>>(),
        people
    );
    assert!(
        crowd
            .people
            .iter()
            .all(|a| !a.data.kept && a.data.hold.is_none())
    );
    assert_eq!(crowd.hold_generation, generation);
    let next = crowd.next_hold_key().unwrap();
    assert_ne!(next, HoldKey::ORDINARY);
}

#[test]
fn a_trail_without_a_road_mask_keeps_its_line_until_the_pavement_returns() {
    struct Missing;
    impl Environment for Missing {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> { Ok(0) }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> { Ok(false) }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> { Ok(None) }
        fn obstacles(&self, _: f64, _: f64, _: f64, _: &mut dyn FnMut(Obstruction)) -> Result<(), Error> {
            Ok(())
        }
    }

    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    tours.groups[0].until = 0.;
    let members = &mut tours.groups[0].members;
    members[1].back = members[0].back;
    members[0].side = -0.75;
    members[1].side = 0.75;
    let mut advance = |step, env: &dyn Environment| {
        let result = tours.update(
            &mut crowd, &graph, env, input(step),
            &mut || 0.4, &mut |_, _| false, &mut |p| Ok(Some(p.person().support.clone())),
        ).unwrap();
        assert_eq!(result, Progress::Ready);
        let group = &tours.groups[0];
        assert_eq!(group.phase, Phase::Walk);
        let a = group.members[0].hold;
        let b = group.members[1].hold;
        distance(a.x - b.x, a.y - b.y)
    };
    assert!((advance(2, &Clear) - 1.5).abs() < 1e-8);
    assert_eq!(advance(3, &Missing), 0.);
    assert!((advance(4, &Clear) - 1.5).abs() < 1e-8);
}

#[test]
fn source_guide_actually_walks_to_sight_and_group_gathers_for_authored_dwell() {
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    tours.groups[0].until = 0.;
    let guide = tours.groups[0].guide;
    let revision = crowd.people[guide.index(&crowd).unwrap()].revision;
    let mut arrived = false;
    for step in 2..6002 {
        tours
            .update(
                &mut crowd,
                &graph,
                &Clear,
                input(step),
                &mut || 0.4,
                &mut |_, _| false,
                &mut |p| Ok(Some(p.person().support.clone())),
            )
            .unwrap();
        if tours.groups[0].visited[1] {
            arrived = true;
            break;
        }
        crowd
            .update_with_tours(
                &graph,
                None,
                &Clear,
                0.05,
                &[],
                None,
                1.,
                &mut || 0.4,
                &mut |_| true,
                &mut |_, _| true,
                Some(&mut tours),
            )
            .unwrap();
    }
    assert!(arrived, "real Source Crowd mover did not arrive");
    let g = &tours.groups[0];
    assert_eq!(g.phase, Phase::Talk);
    assert_eq!(g.at, 1);
    assert_eq!(g.left, 2);
    assert!((g.until - tours.clock - 68.).abs() < 1e-10);
    assert!(g.route.is_none());
    assert_eq!(guide.person(&crowd).unwrap().state, State::Hold);
    assert_eq!(
        crowd.people[guide.index(&crowd).unwrap()].revision,
        revision,
        "normal follow/turn must not churn ownership"
    );
    assert!(g.members.iter().all(|m| {
        m.actor
            .person(&crowd)
            .unwrap()
            .hold
            .is_some_and(|h| h.key == m.hold.key)
    }));
}

#[test]
fn custom_share_can_start_four_source_groups_inside_paid_23_sight_bound() {
    let (graph, _batch, mut crowd, ids, mut tours) = setup_with_people(68);
    tours.sights = std::array::from_fn(|i| Sight {
        name: source::STOPS[i].0,
        point: if i < 4 {
            [20. + 80. * i as f64, 0.]
        } else {
            [10_000. + i as f64 * 1000., 0.]
        },
    });
    let available = ids.available();
    for group in 0..4 {
        tours.spawn_at = -1.;
        let mut draws = 0;
        let mut frame = input(group + 1);
        frame.at = [140., 0.];
        frame.share = 2.;
        assert_eq!(
            tours
                .update(
                    &mut crowd,
                    &graph,
                    &Clear,
                    frame,
                    &mut || {
                        let i = draws;
                        draws += 1;
                        match i {
                            0..=2 => 0.,
                            3..=10 => ((group * 8 + i - 3) as f64 + 0.1) / 68.,
                            _ => 0.4,
                        }
                    },
                    &mut |_, _| true,
                    &mut |p| Ok(Some(p.person().support.clone()))
                )
                .unwrap(),
            Progress::Ready
        );
    }
    assert_eq!(tours.groups.len(), 4);
    assert_eq!(tours.groups.capacity(), 23);
    assert_eq!(tours.corners.len(), 92);
    assert_eq!(ids.available(), available);
    assert_eq!(crowd.people.len(), 68);
    assert_eq!(crowd.people.iter().filter(|a| a.data.kept).count(), 4);
}

#[test]
fn corner_tokens_cover_exhausted_missing_stale_and_fresh_source_side_cache_without_publishing_it() {
    struct Narrow;
    impl Environment for Narrow {
        fn cell(&self, _: f64, y: f64) -> Result<u8, Error> {
            Ok(u8::from(y.abs() > 0.25))
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(false)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(Some(false))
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
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    tours.groups[0].until = 0.;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(2),
            &mut || 0.4,
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    let key = tours.groups[0].guide;
    let i = key.index(&crowd).unwrap();
    crowd.people[i].data.stuck = 1.6;
    let original = crowd.people[i].data.clone();
    let revision = crowd.people[i].revision;
    let serial = original.edge.serial().0;
    crowd.sides.clear();
    crowd.cache_bytes = 0;
    crowd.budget = 0;
    let room_before = (
        crowd.room.lo,
        crowd.room.hi,
        crowd.room.sign,
        crowd.room.pave,
    );
    tours
        .update(
            &mut crowd,
            &graph,
            &Narrow,
            input(3),
            &mut || panic!("query preflight RNG"),
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert!(crowd.sides.is_empty());
    assert_eq!(crowd.budget, 0);
    assert_eq!(
        (
            crowd.room.lo,
            crowd.room.hi,
            crowd.room.sign,
            crowd.room.pave
        ),
        room_before
    );
    assert_eq!(tours.corners.iter().flatten().count(), 4);
    let q = Queries::new(&Narrow, 100_000);
    let mut old = original.clone();
    crowd.past_corner(&q, &mut old, &mut || panic!());
    assert!(tours.corner_floor(key.id, revision, &old).is_some());
    assert!(crowd.sides.is_empty());
    crowd.budget = 6;
    let mut fresh = original.clone();
    crowd.past_corner(&q, &mut fresh, &mut || panic!());
    assert!(tours.corner_floor(key.id, revision, &fresh).is_some());
    assert_ne!([old.x, old.y], [fresh.x, fresh.y]);
    assert_eq!(crowd.budget, 5);
    crowd.sides.get_mut(&serial).unwrap().at = -60.;
    let walls = crowd.sides[&serial].wall.clone();
    crowd.budget = 0;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(4),
            &mut || panic!(),
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert_eq!(crowd.sides[&serial].at, -60.);
    assert_eq!(crowd.sides[&serial].wall, walls);
    assert_eq!(crowd.budget, 0);
    let q = Queries::new(&Clear, 100_000);
    let mut old = original.clone();
    crowd.past_corner(&q, &mut old, &mut || panic!());
    assert!(tours.corner_floor(key.id, revision, &old).is_some());
    crowd.budget = 6;
    let mut fresh = original.clone();
    crowd.past_corner(&q, &mut fresh, &mut || panic!());
    assert!(tours.corner_floor(key.id, revision, &fresh).is_some());
    assert_ne!([old.x, old.y], [fresh.x, fresh.y]);
    let budget = crowd.budget;
    let at = crowd.sides[&serial].at;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(5),
            &mut || panic!(),
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert_eq!(tours.corners.iter().flatten().count(), 2);
    assert_eq!(crowd.budget, budget);
    assert_eq!(crowd.sides[&serial].at, at);
}

#[test]
fn retired_tour_guide_role_does_not_restore_over_a_new_hold_with_the_same_person_serial() {
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    let guide = tours.groups[0].guide;
    let i = guide.index(&crowd).unwrap();
    let ordinary = Hold::ordinary(1, 70., 0., 1.);
    crowd.people[i].data.kept = false;
    crowd.people[i].data.hold = Some(ordinary);
    crowd.people[i].data.speed = 2.;
    tours.spawn_at = f64::INFINITY;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(2),
            &mut || panic!(),
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    assert!(tours.groups.is_empty());
    let p = guide.person(&crowd).unwrap();
    assert_eq!(p.hold, Some(ordinary));
    assert_eq!(p.speed, 2.);
    assert!(!p.kept);
}

#[test]
fn unchanged_corner_support_polls_never_repeat_source_geometry_work_and_changed_key_discards_old_floors()
 {
    struct Counted {
        queries: Cell<usize>,
    }
    impl Environment for Counted {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            self.queries.set(self.queries.get() + 1);
            Ok(0)
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            self.queries.set(self.queries.get() + 1);
            Ok(false)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            self.queries.set(self.queries.get() + 1);
            Ok(Some(false))
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            panic!("Tours queries no moving-body registry")
        }
    }
    let (graph, _batch, mut crowd, _ids, mut tours) = setup();
    start(&graph, &mut crowd, &mut tours);
    tours.groups[0].until = 0.;
    tours
        .update(
            &mut crowd,
            &graph,
            &Clear,
            input(2),
            &mut || 0.4,
            &mut |_, _| false,
            &mut |p| Ok(Some(p.person().support.clone())),
        )
        .unwrap();
    let key = tours.groups[0].guide;
    let i = key.index(&crowd).unwrap();
    crowd.people[i].data.stuck = 1.6;
    let env = Counted {
        queries: Cell::new(0),
    };
    let mut polls = 0;
    let mut support = |p: &Placement| {
        polls += 1;
        Ok(if polls == 1 {
            Some(p.person().support.clone())
        } else {
            None
        })
    };
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &env,
                input(3),
                &mut || panic!(),
                &mut |_, _| false,
                &mut support
            )
            .unwrap(),
        Progress::Support
    );
    assert_eq!(tours.corner_cursor, 1);
    let queries = env.queries.get();
    let work = tours.frame.unwrap().work;
    let clock = tours.clock;
    let retained = graph.budget().usage().bytes;
    for _ in 0..100_001 {
        assert_eq!(
            tours
                .update(
                    &mut crowd,
                    &graph,
                    &env,
                    input(3),
                    &mut || panic!("held RNG"),
                    &mut |_, _| false,
                    &mut |_| Ok(None)
                )
                .unwrap(),
            Progress::Support
        );
    }
    assert_eq!(env.queries.get(), queries);
    assert_eq!(tours.frame.unwrap().work, work);
    assert_eq!(tours.clock, clock);
    assert_eq!(graph.budget().usage().bytes, retained);
    let mut changed = input(3);
    changed.geometry = 2;
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &env,
                changed,
                &mut || panic!(),
                &mut |_, _| false,
                &mut |_| Ok(None)
            )
            .unwrap(),
        Progress::Support
    );
    assert!(env.queries.get() > queries);
    assert!(tours.frame.unwrap().work > work);
    assert_eq!(tours.corner_cursor, 0);
    assert!(tours.corners.iter().flatten().all(|c| c.floor.is_none()));
    assert_eq!(tours.clock, clock);
    assert_eq!(
        tours
            .update(
                &mut crowd,
                &graph,
                &env,
                changed,
                &mut || panic!(),
                &mut |_, _| false,
                &mut |p| Ok(Some(p.person().support.clone()))
            )
            .unwrap(),
        Progress::Ready
    );
    assert_eq!(tours.clock, clock);
}
