use super::*;
use sop_core::{city_identity::CityIds, clock::Clock, network::DriveGraph, random::SessionRandom};
use sop_world::{MapIndex, models::tram_service::PreparedTrams, tram_service::PreparedService};
use std::{path::PathBuf, sync::Arc};

#[test]
fn metadata_credit_refusal_precedes_source_constructor_and_returns_on_error() {
    let budget = GraphBudget::new(sop_core::network::GraphLimits {
        bytes: Candidate::metadata_bytes() - 1,
        ..Default::default()
    });
    assert!(Candidate::new(None, &budget, || panic!("unfunded Source constructor")).is_err());
    assert_eq!(budget.usage().bytes, 0);
    let budget = GraphBudget::new(Default::default());
    assert!(
        Candidate::new(None, &budget, || {
            assert_eq!(budget.usage().bytes, Candidate::metadata_bytes());
            anyhow::bail!("genuine constructor refusal")
        })
        .is_err()
    );
    assert_eq!(budget.usage().bytes, 0);
}

#[test]
#[ignore = "actual timetable/model bank; requires explicit SOP_NATIVE_PUBLIC and SOP_NATIVE_TRAM_BANK"]
fn actual_source_candidate_snapshot_retries_and_live_publication() {
    std::thread::Builder::new()
        .name("actual-cold-tram-1MiB".into())
        .stack_size(1024 * 1024)
        .spawn(actual_source)
        .unwrap()
        .join()
        .unwrap();
}

fn actual_source() {
    let public = PathBuf::from(std::env::var_os("SOP_NATIVE_PUBLIC").expect("actual public root"));
    let bank = std::env::var_os("SOP_NATIVE_TRAM_BANK").expect("actual complete tram bank");
    let data = public.join("data/praha_now");
    let budget = GraphBudget::new(Default::default());
    let index =
        Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
    let bytes = std::fs::read(data.join("lines.json")).unwrap();
    let document = sop_world::timetables::parse_trams(&bytes, Default::default()).unwrap();
    let prepared =
        PreparedService::prepare_all(index, &document, &bytes, &budget, &|| false).unwrap();
    let models = Arc::new(
        PreparedTrams::decode(
            &std::fs::read(bank).unwrap(),
            &std::fs::read(public.join("trams.glb")).unwrap(),
            &std::fs::read(public.join("car-drivers.glb")).unwrap(),
        )
        .unwrap(),
    );
    let clock = Clock {
        t: 127303.80063653598,
        linked_time: false,
    };
    let graph = DriveGraph::with_budget(budget.clone());
    let ids = CityIds::new(&budget, 1024).unwrap();
    let mut traffic = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
    let baseline = budget.usage().bytes;
    let mut draws = 0;
    let mut random = SessionRandom::default();
    let mut candidate = Candidate::new(None, &budget, || {
        native_tram_service::State::new(
            7,
            7,
            prepared.clone(),
            models.clone(),
            &budget,
            &clock,
            &mut || {
                draws += 1;
                random.draw()
            },
        )
    })
    .unwrap();
    assert_eq!(candidate._memory.bytes(), Candidate::metadata_bytes());
    assert!(
        candidate.owner.retained_bytes() + Candidate::metadata_bytes()
            <= native_tram_service::RUNTIME_STAGING_BYTES
    );
    let source = serde_json::to_value(candidate.owner.service.actors()).unwrap();
    let draw_count = draws;
    let stop = [-4364.306406795208, 2322.3117727721074];
    let actor = candidate
        .owner
        .service
        .actors()
        .iter()
        .min_by(|a, b| {
            let distance =
                |v: &sop_core::trams::Actor| (v.parts[1].x - stop[0]).hypot(v.parts[1].y - stop[1]);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap();
    let at = [actor.parts[1].x, actor.parts[1].y];
    let actor_id = actor.id;
    candidate
        .initial_traffic(&mut traffic, &budget, at)
        .unwrap();
    let body_count = candidate.owner.contact_frame().bodies().len();
    assert!(body_count > 0);
    assert_eq!(candidate.owner.obstacles().len(), body_count * 21);
    let bodies = body_words(&candidate.owner);
    let obstacles = obstacle_words(candidate.owner.obstacles());
    let expected: Vec<_> = candidate
        .owner
        .contact_frame()
        .bodies()
        .iter()
        .flat_map(|b| {
            b.circles.map(|p| {
                [
                    p[0].to_bits(),
                    p[1].to_bits(),
                    1.25_f64.to_bits(),
                    b.velocity[0].to_bits(),
                    b.velocity[1].to_bits(),
                ]
            })
        })
        .collect();
    assert_eq!(
        obstacles, expected,
        "all 21 real circles retain body order and old velocity"
    );
    let held = candidate.owner.key(actor_id).unwrap();
    let funded = budget.usage().bytes;
    // Stand in only for the surrounding graph/support wait result: invoke the
    // real Candidate/Traffic path on every retry, clearing the destination to
    // prove the complete copy has not been memoized along with the provider.
    for _ in 0..64 {
        traffic.set_trams(&[], &Default::default()).unwrap();
        assert_eq!(traffic.status()["tram_circles"], 0);
        candidate
            .initial_traffic(&mut traffic, &budget, at)
            .unwrap();
        assert_eq!(traffic.status()["tram_circles"], body_count * 21);
        assert_eq!(candidate.owner.status()["body_sequence"], 1);
        assert_eq!(body_words(&candidate.owner), bodies);
        assert_eq!(obstacle_words(candidate.owner.obstacles()), obstacles);
        assert_eq!(budget.usage().bytes, funded);
    }
    // A cached provider still pays a newly supplied Traffic's own storage.
    let ids = CityIds::new(&budget, 1024).unwrap();
    let mut other = NativeTraffic::new(&graph, ids, Default::default()).unwrap();
    let denied = GraphBudget::new(sop_core::network::GraphLimits {
        bytes: 0,
        ..Default::default()
    });
    assert!(candidate.initial_traffic(&mut other, &denied, at).is_err());
    assert_eq!(candidate.owner.status()["body_sequence"], 1);
    candidate.initial_traffic(&mut other, &budget, at).unwrap();
    assert_eq!(other.status()["tram_circles"], body_count * 21);
    assert_eq!(candidate.owner.status()["body_sequence"], 1);
    drop(other);

    // Exact point changes refreeze, including a one-bit finite change even when
    // the selected actor set and all resulting obstacle words stay identical.
    let changed = [f64::from_bits(at[0].to_bits() + 1), at[1]];
    candidate
        .initial_traffic(&mut traffic, &budget, changed)
        .unwrap();
    assert_eq!(candidate.owner.status()["body_sequence"], 2);
    assert_eq!(candidate.frozen_at, Some(changed.map(f64::to_bits)));
    assert_eq!(body_words(&candidate.owner), bodies);
    for invalid in [[f64::NAN, at[1]], [at[0], f64::INFINITY]] {
        let before = traffic.status();
        assert!(
            candidate
                .initial_traffic(&mut traffic, &budget, invalid)
                .is_err()
        );
        assert_eq!(
            candidate.frozen_at, None,
            "no successful key survives a failed refreeze"
        );
        assert_eq!(
            traffic.status(),
            before,
            "failed provider cannot replace Traffic circles"
        );
        candidate
            .initial_traffic(&mut traffic, &budget, changed)
            .unwrap();
    }
    assert_eq!(candidate.owner.status()["body_sequence"], 4);
    assert_eq!(
        serde_json::to_value(candidate.owner.service.actors()).unwrap(),
        source
    );
    assert_eq!(draws, draw_count);
    assert_eq!(candidate.owner.status()["world_steps"], 0);
    assert_eq!(candidate.owner.status()["real_frames"], 0);
    assert_eq!(candidate.owner.status()["pictures"]["published"], 0);

    let mut replacement_random = SessionRandom::default();
    let staging_cache = sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget {
        cpu_bytes: native_tram_service::RUNTIME_STAGING_BYTES,
        ..Default::default()
    })
    .unwrap();
    let staging = staging_cache
        .reserve_temporary_cpu(native_tram_service::RUNTIME_STAGING_BYTES)
        .unwrap();
    let mut replacement = Candidate::new(Some(staging), &budget, || {
        native_tram_service::State::new(
            8,
            8,
            prepared.clone(),
            models.clone(),
            &budget,
            &clock,
            &mut || replacement_random.draw(),
        )
    })
    .unwrap();
    assert_eq!(replacement.frozen_at, None);
    assert!(
        !replacement.owner.owns(&held),
        "a replacement cannot inherit the prior scope/epoch"
    );
    replacement
        .initial_traffic(&mut traffic, &budget, changed)
        .unwrap();
    assert_eq!(replacement.owner.status()["body_sequence"], 1);
    let (replacement_owner, staging) = replacement.into_parts();
    assert!(staging_cache.owns_temporary_cpu(staging.as_ref().unwrap()));
    assert!(
        staging_cache.reserve_temporary_cpu(1).is_none(),
        "extraction retains staging credit"
    );
    drop(replacement_owner);
    assert!(
        staging_cache.reserve_temporary_cpu(1).is_none(),
        "caller retains credit through owner retirement"
    );
    drop(staging);
    assert!(
        staging_cache
            .reserve_temporary_cpu(native_tram_service::RUNTIME_STAGING_BYTES)
            .is_some()
    );

    let before_publication = budget.usage().bytes;
    let (mut owner, staging) = candidate.into_parts();
    assert!(staging.is_none());
    assert_eq!(
        budget.usage().bytes,
        before_publication - Candidate::metadata_bytes()
    );
    assert!(owner.owns(&held));
    assert_eq!(owner.contact_frame().bodies()[0].key.epoch(), 7);
    assert_eq!(body_words(&owner), bodies);
    assert_eq!(obstacle_words(owner.obstacles()), obstacles);
    assert_eq!(
        owner.freeze_bodies(changed, 430.).unwrap(),
        5,
        "the first live Source freeze must execute normally, even at the same point"
    );
    assert_eq!(body_words(&owner), bodies);
    assert_eq!(owner.obstacles().len(), body_count * 21);
    let wrapper_bytes = Candidate::metadata_bytes();
    let runtime_bytes = owner.retained_bytes();
    let traffic_bytes = traffic.status()["tram_cpu_bytes"].as_u64().unwrap() as usize;
    drop(held);
    drop(owner);
    assert_eq!(
        budget.usage().bytes,
        baseline + traffic_bytes,
        "complete Source leases return; only Traffic's prepaid circles remain"
    );
    eprintln!(
        "actual private candidate: {body_count} bodies/{} circles, 64 repeated copies, one initial token; exact refreeze/failure/replacement/live paths; wrapper {wrapper_bytes}B, runtime {runtime_bytes}B, constructor draws {draw_count}",
        body_count * 21
    );
}

fn obstacle_words(values: &[sop_core::traffic::Obstacle]) -> Vec<[u64; 5]> {
    values
        .iter()
        .map(|v| {
            assert_eq!(v.kind, sop_core::traffic::ObstacleKind::Tram);
            assert!(v.z.is_none() && v.car_key.is_none() && v.piece_key.is_none());
            [
                v.x.to_bits(),
                v.y.to_bits(),
                v.r.to_bits(),
                v.vx.to_bits(),
                v.vy.to_bits(),
            ]
        })
        .collect()
}

fn body_words(owner: &native_tram_service::State) -> Vec<(u32, u64, Vec<u64>)> {
    owner
        .contact_frame()
        .bodies()
        .iter()
        .map(|b| {
            assert!(owner.owns(&b.key));
            assert!(b.height.is_none() && b.heights.iter().all(Option::is_none));
            assert_eq!(b.shove_count, 0);
            assert!(b.shove.iter().all(Option::is_none));
            let words = b
                .point
                .into_iter()
                .chain(b.velocity)
                .chain(b.circles.into_iter().flatten())
                .chain(b.parts.into_iter().flat_map(|p| [p.x, p.y, p.angle]))
                .map(f64::to_bits)
                .collect();
            (b.key.epoch(), b.key.id().0, words)
        })
        .collect()
}
