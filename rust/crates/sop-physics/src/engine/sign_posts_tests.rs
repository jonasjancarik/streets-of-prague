use super::*;
use sop_world::{
    AssetSource, MapIndex,
    streaming::{Budget, Cache, Demand},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        sop_world::validate_path(p)?;
        let p = self.0.join(p);
        anyhow::ensure!(
            std::fs::metadata(&p)?.len() <= sop_world::MAX_ASSET_BYTES as u64,
            "actual sign source transport"
        );
        Ok(std::fs::read(p)?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate real sign Source fixture"),
    }
}
#[test]
#[ignore = "requires actual Home original Source/IPR; Root runs the focused real Scene filter"]
fn actual_home_sign_same_body_knock_grid_release_and_retirement() {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut cache = Cache::new(Budget {
        cpu_bytes: 768 * 1024 * 1024,
        ..Default::default()
    })
    .unwrap();
    let scope = cache
        .reserve_temporary_cpu(super::super::R2_SHAPE_BYTES + super::super::R2_OWNER_RECORD_BYTES)
        .unwrap();
    let _source = cache
        .reserve_temporary_cpu(index.retained_bytes().unwrap() + context.retained_bytes())
        .unwrap();
    let assets = Arc::new(
        bins::Assets::prepare(Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        ))
        .unwrap(),
    );
    let mut scene = Scene::new(
        1,
        index.clone(),
        assets,
        Limits {
            shape_bytes: super::super::R2_SHAPE_BYTES,
            ..Default::default()
        },
    )
    .unwrap();
    scene.configure_r2_budget().unwrap();
    cache
        .reconcile([Demand { cpu_required: false, gpu_requested: true,
            tile: TileId(2, 1),
            priority: 0,
            required: true,
        }])
        .unwrap();
    let ticket = cache.requests()[0];
    let mut bytes = ready(TileBytes::fetch(&files, &index, ticket.tile)).unwrap();
    ready(bytes.fetch_traffic_signs(&files, &index, &context, Default::default(), &|| false))
        .unwrap();
    let tile = bytes
        .build_r1(index.clone(), Some(context.clone()), None, || false)
        .unwrap();
    let source = tile.physics.as_ref().unwrap().as_ref().unwrap();
    let _conversion = cache
        .reserve_temporary_cpu(Cooked::conversion_bytes(source).unwrap())
        .unwrap();
    let cooked = Cooked::prepare(source, CookLimits::default(), || false).unwrap();
    scene.expect(1, ticket).unwrap();
    scene.prepare_install(1, ticket, cooked).unwrap().publish();
    let bytes = tile.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((tile, bytes))));
    let tile = cache
        .resident(ticket.tile)
        .unwrap()
        .payload
        .as_ref()
        .unwrap();
    assert!(
        tile.world.traffic_signs_error.get().is_none(),
        "{:?}",
        tile.world.traffic_signs_error.get()
    );
    let receipt = tile.world.traffic_signs.get().expect("actual Source signs");
    let (group, _) = receipt
        .worker()
        .groups
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let row = receipt.worker().sign_post_list[g.posts[0] as usize];
            (
                i,
                (f64::from(row[0]) + 2.6).hypot(f64::from(row[1]) + 208.8),
            )
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let part = sop_world::traffic_signs::post::Part::Knock(group as u32);
    let descriptor = cache
        .reserve_temporary_cpu(Lamp::reservation_bytes(receipt, part).unwrap())
        .unwrap();
    let strong = Arc::strong_count(&tile.world);
    let post = Lamp::prepare(
        ticket,
        &tile.world,
        receipt,
        tile.source_digest,
        part,
        descriptor.bytes(),
    )
    .unwrap();
    assert_eq!(strong, Arc::strong_count(&tile.world));
    assert_eq!((post.mass(), post.tough(), post.give()), (25., 3.5, 0.06));
    let scratch = cache
        .reserve_temporary_cpu(Scene::sign_post_construction_bytes())
        .unwrap();
    let wanted = [post.clone()];
    let sources = [LiveSource {
        ticket,
        world: &tile.world,
        descriptor: &post,
    }];
    let before = scene.status().shape_reservation_bytes;
    scene
        .prepare_sign_posts(
            1,
            &sources,
            &wanted,
            None,
            Work::prepare(&cache, &scope, &scratch).unwrap(),
        )
        .unwrap()
        .publish();
    assert_eq!(scene.props.len(), 1);
    assert!(scene.props[0].row.is_none());
    assert_eq!(scene.status().shape_reservation_bytes, before + 2048);
    let body = scene.props[0].body;
    let shape = scene.backend.world.colliders[body.collider]
        .shape()
        .as_compound()
        .expect("same group legs");
    assert_eq!(shape.shapes().len(), post.legs().len());
    assert!(!super::super::raycast_vehicle::support_collider(
        body.collider,
        &scene.backend.world.colliders[body.collider]
    ));
    assert!(!receipt.occupancy.group_down(group));
    let root = post.root();
    let mut car = sop_core::driving::Car::new(root[0] + 3., -root[2], std::f64::consts::PI);
    car.vx = -14.;
    let mut support = sop_core::support::Support::default();
    let inputs = actors::Inputs::default();
    let mut detached = None;
    for _ in 0..90 {
        support.track(&*tile.world, car.x, car.y);
        let m = sop_core::presentation::car_transform(&car, &support, &*tile.world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        scene.prepare_r2(1, &car, m, &inputs).unwrap();
        scene
            .run_r2(
                1,
                &mut car,
                Some(sop_core::driving::Controls {
                    throttle: 1.,
                    ..Default::default()
                }),
                &inputs,
                Default::default(),
            )
            .unwrap();
        let batch = scene.take_sign_post_knocks(1).unwrap();
        for hit in batch.records() {
            if hit.kind == Kind::Detachment {
                assert!(detached.is_none(), "one Source fixing receipt");
                detached = Some((hit.speed, hit.mass));
            }
        }
        scene.take_r2_prop_impacts(1).unwrap();
        scene.acknowledge_r2(1).unwrap();
        if detached.is_some() {
            break;
        }
    }
    let (speed, mass) = detached.expect("actual canonical Hatch must detach actual Source sign");
    assert!(speed > post.tough());
    assert_eq!(
        mass, 30.,
        "Source signFalls crash defaults its explicit30kg mass"
    );
    assert!(car.damage >= post.give() * 2. * 0.85);
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(scene.props[0].detached);
    assert!(receipt.occupancy.group_down(group));
    assert_eq!(
        scene.take_sign_post_knocks(1).unwrap().records().count(),
        0,
        "drained exact once"
    );
    let (c, _) = scene.backend.pose(body);
    assert!(
        !scene
            .can_retire_sign_post(1, &post, Some([c[0], -c[2]]))
            .unwrap()
    );
    assert!(
        matches!(scene.prepare_sign_posts(1,&[],&[],Some([c[0],-c[2]]),Work::prepare(&cache,&scope,&scratch).unwrap()),Err(Error::Pinned(t))if t==ticket.tile)
    );
    assert_eq!(scene.props[0].body.body, body.body);
    assert!(matches!(scene.sign_post_state(2, &post), Err(Error::Epoch)));
    eprintln!(
        "actual Source sign group={group}, parts={}, vertices={}, descriptor={}, records={}, same32/onebody",
        post.legs().len(),
        post.vertices().len(),
        post.retained_bytes(),
        Scene::sign_post_record_capacity_bytes()
    );
}
