use super::super::{Limits, Ticket, bins, cook::CookLimits};
use super::*;
use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder};
use sop_world::{AssetSource, MapIndex, tile_job::TileBytes, tile_sources::TileSources};
use std::sync::Arc;
use std::{
    future::Future,
    path::PathBuf,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<T>(f: impl Future<Output = T>) -> T {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("actual local Source file"),
    }
}

#[test]
fn material_thresholds_and_rail_slide_use_normal_velocity() {
    for (kind, threshold, give) in [
        (Kind::Fence, 1.5, 0.04),
        (Kind::Railing, 1.5, 0.04),
        (Kind::Chain, 1.5, 0.04),
        (Kind::GuardRail, 14., 0.5),
        (Kind::Hedge, 5., 0.2),
    ] {
        let s = Section {
            endpoints: [-1., 0., 1., 0.],
            kind: kind as u32,
            ground: 0.,
            height: 1.,
            first: 0,
        };
        let probe = |speed| {
            Touch::new(
                &s,
                Vector::ZERO,
                if kind == Kind::GuardRail {
                    Vector::X
                } else {
                    Vector::Z
                },
                -Vector::Z,
                Vector::new(33., 0., speed),
            )
            .unwrap()
        };
        let mut through = false;
        assert!(probe(-1.).is_none());
        assert_eq!(probe(threshold).unwrap().give(&mut through), None);
        assert_eq!(
            probe(threshold + 0.001).unwrap().give(&mut through),
            Some(give)
        );
        assert_eq!(through, kind == Kind::GuardRail);
        if through {
            assert_eq!(probe(1.).unwrap().give(&mut through), Some(0.));
        }
    }
}

#[test]
#[ignore = "real Ujezd IR and genuine bin assets"]
fn actual_fence_contact_replaces_only_hit_faces_and_reloads() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let tile = TileId(2, 1);
    let build = || {
        let input = ready(TileBytes::fetch(&files, &index, tile))
            .unwrap()
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
        let prepared = input
            .build_r1(index.clone(), Some(sources.clone()), None, || false)
            .unwrap();
        let cooked = super::super::Cooked::prepare(
            prepared.physics.as_ref().unwrap().as_ref().unwrap(),
            CookLimits::default(),
            || false,
        )
        .unwrap();
        (prepared, cooked)
    };
    let (prepared, cooked) = build();
    let bank = prepared.world.fence_sections.get().unwrap();
    let bins = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(1, index.clone(), bins, Limits::default()).unwrap();
    let ticket = Ticket {
        tile,
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    let faces = |scene: &Scene| {
        let h = scene.chunks[0]
            .colliders
            .iter()
            .find(|h| scene.backend.world.colliders[**h].user_data == TAG)
            .unwrap();
        scene.backend.world.colliders[*h]
            .shape()
            .as_trimesh()
            .unwrap()
            .indices()
            .len()
    };
    let count = faces(&scene);
    assert_eq!(count, bank.sections().len() * 4);
    let (ordinal, s) = bank
        .sections()
        .iter()
        .enumerate()
        .find(|(_, s)| {
            let [a, b, c, d] = s.endpoints;
            (c - a).hypot(d - b) > 2. && s.height > 0.7
        })
        .unwrap();
    let [a, b, c, d] = s.endpoints.map(f64::from);
    let n = Vector::new(d - b, 0., c - a).normalize();
    let centre = Vector::new((a + c) * 0.5, s.ground as f64 + 0.45, -(b + d) * 0.5);
    let origin = centre - n * 0.25;
    // A separate physical probe fixture against real tile geometry. No vehicle
    // transform or contact is injected into the player or production journey.
    let world = &mut scene.backend.world;
    let rb = world.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(origin)
            .linvel(n * 1.49)
            .build(),
    );
    let h = world.insert_collider(ColliderBuilder::ball(0.18).mass(1100.).build(), Some(rb));
    let body = Body {
        body: rb,
        collider: h,
    };
    let mut car = Car::new(origin.x, -origin.z, (-n.z).atan2(n.x));
    assert!(scene.break_fences(&mut car, body).unwrap().hit.is_none());
    assert_eq!(bank.count(), 0);
    scene.backend.world.bodies[rb].apply_impulse(n * (1100. * (9. - 1.49)), true);
    let blow = scene.break_fences(&mut car, body).unwrap();
    let impact = blow.apply(&mut car, None).unwrap();
    assert_eq!(impact.kind, ImpactKind::Fence);
    assert!((impact.speed - 0.36).abs() < 0.001);
    assert!((scene.backend.world.bodies[rb].linvel().dot(n) - 8.64).abs() < 0.001);
    assert_eq!(scene.backend.world.bodies[rb].translation(), origin);
    assert_eq!(bank.count(), 1);
    assert!(bank.fall(ordinal).is_some());
    assert_eq!(faces(&scene), count - 4);
    assert!(scene.break_fences(&mut car, body).unwrap().hit.is_none());
    let (next, cooked) = build();
    let page = next.mapped_fences.as_ref().unwrap().as_ref().unwrap();
    assert!(scene.refresh_fence_page(2, page).is_err());
    scene.refresh_fence_page(1, page).unwrap();
    assert_eq!(page.standing.fall(ordinal), Some(Fall::Positive));
    assert_eq!(page.standing.count(), 1);
    assert_eq!(scene.fallen_sections(), 1);
    let ticket = Ticket {
        tile,
        generation: 2,
    };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    assert_eq!(
        next.world.fence_sections.get().unwrap().fall(ordinal),
        Some(Fall::Positive)
    );
    assert_eq!(faces(&scene), count - 4);
}
#[test]
#[ignore = "real mixed Ujezd hedge and panel bank"]
fn actual_hedges_contact_on_both_sides_and_two_breaks_keep_source_indices() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let tile = TileId(1, 1);
    let build = || {
        let prepared = ready(TileBytes::fetch(&files, &index, tile))
            .unwrap()
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
            .build_r1(index.clone(), Some(sources.clone()), None, || false)
            .unwrap();
        let cooked = super::super::Cooked::prepare(
            prepared.physics.as_ref().unwrap().as_ref().unwrap(),
            CookLimits::default(),
            || false,
        )
        .unwrap();
        (prepared, cooked)
    };
    let (page, cooked) = build();
    let bank = page.world.fence_sections.get().unwrap();
    let bins = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(1, index.clone(), bins, Limits::default()).unwrap();
    let install = |scene: &mut Scene, generation, cooked| {
        let ticket = Ticket { tile, generation };
        scene.expect(1, ticket).unwrap();
        scene.install(1, ticket, cooked).unwrap();
    };
    install(&mut scene, 1, cooked);
    let panel = |scene: &Scene| scene.chunks[0].fence_handle.unwrap();
    let mut expected = bank
        .sections()
        .iter()
        .map(Section::collision_faces)
        .sum::<usize>();
    let faces = |scene: &Scene| {
        scene.backend.world.colliders[panel(scene)]
            .shape()
            .as_trimesh()
            .unwrap()
            .indices()
            .len()
    };
    assert_eq!(faces(&scene), expected);
    let mut removed = Vec::new();
    for (i, s) in bank.sections().iter().enumerate() {
        if s.source_kind().unwrap() != Kind::Hedge {
            continue;
        }
        let [a, b, c, d] = s.endpoints.map(f64::from);
        if (c - a).hypot(d - b) < 1. {
            continue;
        }
        let n = Vector::new(d - b, 0., c - a).normalize();
        let centre = Vector::new(
            (a + c) * 0.5,
            s.ground as f64 + s.height as f64 * 0.5,
            -(b + d) * 0.5,
        );
        let owner = &scene.backend.world.colliders[panel(&scene)];
        let mesh = owner.shape().as_trimesh().unwrap();
        let offset = bank.sections()[..i]
            .iter()
            .enumerate()
            .filter(|(k, _)| bank.fall(*k).is_none())
            .map(|(_, x)| x.collision_faces())
            .sum();
        // The second pass has already lost a full hedge span.
        for face in [offset, offset + s.collision_faces() - 1] {
            assert_eq!(standing_material(bank, face).unwrap(), ImpactKind::Hedge);
        }
        assert!(standing_material(bank, expected).is_err());
        for direction in [n, -n] {
            for (gap, touch) in [(0.01, false), (-0.01, true)] {
                let origin = centre - direction * (0.5 + gap);
                let probe = ColliderBuilder::ball(0.1).translation(origin).build();
                let hit = witness(owner, mesh, offset, s, &probe, origin, direction * 7.).unwrap();
                assert_eq!(hit.is_some(), touch);
                if let Some(t) = hit {
                    assert!((t.speed - 7.).abs() < 1e-5);
                }
            }
        }
        let origin = centre - n * 0.49;
        let world = &mut scene.backend.world;
        let rb = world.bodies.insert(
            RigidBodyBuilder::dynamic()
                .translation(origin)
                .linvel(n * 4.9)
                .build(),
        );
        let h = world.insert_collider(ColliderBuilder::ball(0.1).mass(1100.).build(), Some(rb));
        let body = Body {
            body: rb,
            collider: h,
        };
        let mut car = Car::new(origin.x, -origin.z, (-n.z).atan2(n.x));
        assert!(scene.break_fences(&mut car, body).unwrap().hit.is_none());
        scene.backend.world.bodies[rb].apply_impulse(n * (1100. * 2.1), true);
        let hit = scene.break_fences(&mut car, body).unwrap().hit.unwrap();
        assert_eq!(hit.kind, ImpactKind::Hedge);
        assert!((hit.speed - 1.4).abs() < 0.001);
        assert!(bank.fall(i).is_some());
        removed.push(i);
        expected -= s.collision_faces();
        assert_eq!(bank.count(), removed.len());
        assert_eq!(faces(&scene), expected);
        if removed.len() == 2 {
            break;
        }
    }
    assert_eq!(removed.len(), 2);
    let (next, cooked) = build();
    install(&mut scene, 2, cooked);
    let reloaded = next.world.fence_sections.get().unwrap();
    assert_eq!(faces(&scene), expected);
    for i in 0..reloaded.sections().len() {
        assert_eq!(reloaded.fall(i).is_some(), removed.contains(&i));
    }
}

#[test]
#[ignore = "December 19 Praha with SOP_SURVEY_DATA"]
fn placement_replays_actual_break_across_retirement_and_promotion() -> anyhow::Result<()> {
    let files = Files(PathBuf::from(std::env::var("SOP_SURVEY_DATA")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let tile = TileId(52, 61);
    let input = || -> anyhow::Result<TileBytes> {
        let mut bytes = ready(TileBytes::fetch(&files, &index, tile))?
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_source_ground()
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested);
        ready(bytes.fetch_shell(
            &files,
            &index,
            sop_world::building_shell::Request::Requested,
        ));
        ready(bytes.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false))?;
        Ok(bytes)
    };
    let build = || -> anyhow::Result<_> {
        let p = input()?.build_r1(index.clone(), Some(sources.clone()), None, || false)?;
        let c = Cooked::prepare(
            p.physics.as_ref().unwrap().as_ref().unwrap(),
            CookLimits::default(),
            || false,
        )
        .unwrap();
        Ok((p, c))
    };
    let private = || input()?.build_source_support_world(index.clone(), sources.clone(), || false);
    let (page, cooked) = build()?;
    let bank = page.world.fence_sections.get().unwrap();
    let bins = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(1, index.clone(), bins, Limits::default()).unwrap();
    let ticket = Ticket {
        tile,
        generation: 1,
    };
    scene.expect(1, ticket).unwrap();
    scene.install(1, ticket, cooked).unwrap();
    let faces = |s: &Scene| {
        s.backend.world.colliders[s.chunks[0].fence_handle.unwrap()]
            .shape()
            .as_trimesh()
            .unwrap()
            .indices()
            .len()
    };
    let before = faces(&scene);
    let mut support = private()?;
    scene.refresh_placement_fences(1, tile, &support).unwrap();
    let state = support.world.fence_sections.get().unwrap();
    assert_eq!(state.count(), 0);
    let (i, s) = bank
        .sections()
        .iter()
        .enumerate()
        .find(|(_, s)| {
            let [a, b, c, d] = s.endpoints;
            (c - a).hypot(d - b) > 1.
                && s.height > 0.7
                && matches!(
                    s.source_kind(),
                    Ok(Kind::Fence | Kind::Railing | Kind::Chain)
                )
        })
        .expect("walk-blocking section");
    let [a, b, c, d] = s.endpoints.map(f64::from);
    let (x, y) = ((a + c) * 0.5, (b + d) * 0.5);
    let n = Vector::new(d - b, 0., c - a).normalize();
    let origin = Vector::new(x, s.ground as f64 + 0.45, -y) - n * 0.25;
    assert!(state.blocks(x, y, 0.1, 0.));
    let world = &mut scene.backend.world;
    let rb = world.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(origin)
            .linvel(n * 9.)
            .build(),
    );
    let h = world.insert_collider(ColliderBuilder::ball(0.18).mass(1100.).build(), Some(rb));
    let mut car = Car::new(origin.x, -origin.z, (-n.z).atan2(n.x));
    assert!(
        scene
            .break_fences(
                &mut car,
                Body {
                    body: rb,
                    collider: h
                }
            )
            .unwrap()
            .hit
            .is_some()
    );
    assert!(bank.fall(i).is_some());
    support.source_digest[0] ^= 1;
    assert!(scene.refresh_placement_fences(1, tile, &support).is_err());
    support.source_digest[0] ^= 1;
    let after = faces(&scene);
    assert!(after < before);
    assert!(!bank.blocks(x, y, 0.1, 0.));
    assert!(scene.refresh_placement_fences(2, tile, &support).is_err());
    assert!(
        scene
            .refresh_placement_fences(1, TileId(52, 62), &support)
            .is_err()
    );
    assert_eq!(state.count(), 0);
    scene.refresh_placement_fences(1, tile, &support).unwrap();
    scene.refresh_placement_fences(1, tile, &support).unwrap();
    assert_eq!(state.count(), bank.count());
    assert!(!state.blocks(x, y, 0.1, 0.));
    assert_eq!(faces(&scene), after);
    let stale = private()?;
    let old = stale.world.fence_sections.get().unwrap();
    let other = (0..old.sections().len())
        .find(|&j| bank.fall(j).is_none())
        .unwrap();
    old.publish(other, Fall::Positive)?;
    assert_eq!(old.count(), bank.count());
    assert!(scene.refresh_placement_fences(1, tile, &stale).is_err());
    assert_eq!(old.fall(i), None);
    scene.retire(1, ticket).unwrap();
    let reloaded = private()?;
    scene.refresh_placement_fences(1, tile, &reloaded).unwrap();
    assert!(
        !reloaded
            .world
            .fence_sections
            .get()
            .unwrap()
            .blocks(x, y, 0.1, 0.)
    );
    assert!(scene.chunks.is_empty());
    let (next, cooked) = build()?;
    let t = Ticket {
        tile,
        generation: 2,
    };
    scene.expect(1, t).unwrap();
    scene.install(1, t, cooked).unwrap();
    assert_eq!(faces(&scene), after);
    let new = next.world.fence_sections.get().unwrap();
    assert_eq!(new.fall(i), Some(Fall::Positive));
    assert!(!new.blocks(x, y, 0.1, 0.));
    assert_eq!(new.count(), state.count());
    eprintln!(
        "52_61 section={i} faces={before}->{after} restored={}",
        new.count()
    );
    Ok(())
}
