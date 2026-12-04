use super::*;
use sop_world::{AssetSource, tile_job::TileBytes};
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
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate real source"),
    }
}
fn source(area: &str, id: TileId) -> (Arc<MapIndex>, sop_world::tile_job::PreparedTile) {
    let files = Files(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data")
            .join(area),
    );
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let context = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let tile = ready(TileBytes::fetch(&files, &index, id))
        .unwrap()
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_r1(index.clone(), Some(context), None, || false)
        .unwrap();
    (index, tile)
}
#[test]
fn actual_source_root_proxy_never_becomes_support_or_a_vertical_cap() {
    use rapier3d_f64::{math::Vector, prelude::*};
    let (_, tile) = source("ujezd_now", TileId(2, 1));
    let standing = tile.world.standing.as_ref().unwrap();
    let ordinal = 96;
    let m = standing.instances.matrices[ordinal];
    let ground = standing.ground(ordinal).unwrap();
    let root = Vector::new(f64::from(m[12]), ground, f64::from(m[14]));
    let mut backend = Backend::new();
    let handle = backend.insert_static(root_proxy::cook(standing, ordinal).unwrap());
    let proxy = &backend.world.colliders[handle];
    assert_eq!(
        proxy.shape().as_cylinder().unwrap().radius,
        standing.breakable(ordinal).unwrap().reach
    );
    assert!(!super::super::raycast_vehicle::support_collider(
        handle, proxy
    ));
    backend.world.detect_collisions(&root_proxy::Hooks, &());
    let ray = Ray::new(root + Vector::Y * 6., Vector::NEG_Y);
    let cast = |filter| {
        backend
            .world
            .broad_phase
            .as_query_pipeline(
                backend.world.narrow_phase.query_dispatcher(),
                &backend.world.bodies,
                &backend.world.colliders,
                filter,
            )
            .cast_ray(&ray, 12., true)
    };
    assert!(
        cast(QueryFilter::default()).is_some(),
        "actual proxy exists"
    );
    assert!(
        cast(QueryFilter::default().predicate(&super::super::raycast_vehicle::support_collider))
            .is_none(),
        "wheel/support filter must ignore actual Source caps"
    );
    // Deliberately offset mass: the grounded policy must read the real model
    // origin and must not accidentally substitute Rapier's centre of mass.
    let (shifted, shifted_collider) = backend.world.insert(
        RigidBodyBuilder::dynamic().translation(root + Vector::Y * 2.4),
        ColliderBuilder::ball(0.1)
            .translation(Vector::Y * 100.)
            .mass(1.),
    );
    let allowed = |backend: &Backend| {
        root_proxy::Hooks
            .filter_contact_pair(&PairFilterContext {
                bodies: &backend.world.bodies,
                colliders: &backend.world.colliders,
                collider1: handle,
                collider2: shifted_collider,
                rigid_body1: None,
                rigid_body2: Some(shifted),
            })
            .is_some()
    };
    assert!(backend.world.bodies[shifted].center_of_mass().y > ground + 100.);
    assert!(allowed(&backend));
    backend.world.bodies[shifted].set_translation(root + Vector::Y * 2.500001, true);
    assert!(!allowed(&backend));
    backend.world.bodies[shifted].set_translation(root - Vector::Y * 2.500001, true);
    assert!(!allowed(&backend));
    backend.world.remove_body(shifted);
    let (body, _) = backend.world.insert(
        RigidBodyBuilder::dynamic().translation(root + Vector::Y * 6.),
        ColliderBuilder::ball(0.15).mass(1.),
    );
    for _ in 0..180 {
        backend.step();
    }
    assert!(
        backend.world.bodies[body].translation().y < ground - 3.,
        "no cap or side-friction floor"
    );
    assert_eq!(std::mem::size_of::<root_proxy::Hooks>(), 0);
    #[allow(dead_code)]
    #[derive(Clone, Copy)]
    struct PreviousTreeKnock {
        epoch: u64,
        ticket: Ticket,
        ordinal: usize,
        digest: [u8; 32],
        sequence: u64,
        speed: f64,
        mass: f64,
        point: [f64; 3],
        give: f64,
        by: Option<sop_core::city_identity::CityActorId>,
    }
    let delta =
        std::mem::size_of::<Option<TreeKnock>>() - std::mem::size_of::<Option<PreviousTreeKnock>>();
    eprintln!(
        "old/new Option<TreeKnock>={}/{}B bankdelta={}B jointdelta={}B",
        std::mem::size_of::<Option<PreviousTreeKnock>>(),
        std::mem::size_of::<Option<TreeKnock>>(),
        (CAPACITY + 1) * delta,
        (3 * CAPACITY + 1) * delta
    );
    eprintln!(
        "Source variants bank={}B receipt={}B primitive={}B max16proxy={}B",
        Trunks::records_bytes(),
        std::mem::size_of::<TreeKnock>(),
        root_proxy::SHAPE_BYTES,
        CAPACITY * root_proxy::SHAPE_BYTES
    );
}
#[test]
fn actual_source_variants_use_one_r2_contact_and_retained_source_fall() {
    for (area, id, ordinal, flat, give) in [
        ("ujezd_now", TileId(2, 1), 96, true, 0.15),
        ("praha_now", TileId(42, 62), 143, false, 0.3),
        ("ujezd_now", TileId(2, 1), 108, false, 0.),
    ] {
        let (index, tile) = source(area, id);
        let standing = tile.world.standing.as_ref().unwrap();
        let m = standing.instances.matrices[ordinal];
        let point = [f64::from(m[12]), -f64::from(m[14])];
        let count = standing.occupancy.contributions(point[0], point[1]);
        let assets = Arc::new(
            bins::Assets::prepare(Arc::new(
                sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
            ))
            .unwrap(),
        );
        let mut scene = Scene::new(
            1,
            index,
            assets,
            Limits {
                shape_bytes: super::super::R2_SHAPE_BYTES,
                ..Default::default()
            },
        )
        .unwrap();
        scene.configure_r2_budget().unwrap();
        let ticket = Ticket {
            tile: id,
            generation: 1,
        };
        scene.expect(1, ticket).unwrap();
        scene
            .install(
                1,
                ticket,
                Cooked::prepare(
                    tile.physics.as_ref().unwrap().as_ref().unwrap(),
                    CookLimits::default(),
                    || false,
                )
                .unwrap(),
            )
            .unwrap();
        let models = Arc::new(PreparedTrees::prepare().unwrap());
        let mut car = sop_core::driving::Car::new(point[0] + 2.7, point[1], std::f64::consts::PI);
        car.vx = -12.;
        let mut support = sop_core::support::Support::default();
        support.track(&*tile.world, car.x, car.y);
        let mut matrix = sop_core::presentation::car_transform(&car, &support, &*tile.world)
            .unwrap()
            .render_matrix_f64()
            .to_cols_array_2d();
        let input = actors::Inputs::default();
        let mut found = None;
        let mut fixed_wall = false;
        for _ in 0..90 {
            assert_eq!(
                scene
                    .prepare_r2_trunks(1, Some(&models), &car, matrix, &input)
                    .unwrap(),
                None,
                "whole real family admission: {}",
                scene.r2_trunk_status()
            );
            scene.prepare_r2(1, &car, matrix, &input).unwrap();
            let step = scene
                .run_r2(
                    1,
                    &mut car,
                    Some(Default::default()),
                    &input,
                    Default::default(),
                )
                .unwrap();
            let knocks = scene.take_tree_knocks(1).unwrap();
            scene.take_r2_prop_impacts(1).unwrap();
            scene.acknowledge_r2(1).unwrap();
            if give == 0. && let Some(contact)=scene.trunks.as_ref().and_then(|b|b.contacts.iter().flatten().find(|c|c.ordinal==ordinal)) {
                assert!(step.collisions>0&&contact.closing_speed>1.2);assert_eq!(contact.normal[1],0.);fixed_wall=true;
            }
            matrix = sop_core::presentation::Transform {
                origin: car.origin,
                axes: car.axes,
            }
            .render_matrix_f64()
            .to_cols_array_2d();
            if fixed_wall {
                assert!(knocks.iter().all(Option::is_none));
                break;
            }
            if let Some(hit) = knocks.into_iter().flatten().find(|k| k.ordinal == ordinal) {
                found = Some(hit);
                break;
            }
        }
        if give == 0. {
            assert!(fixed_wall && car.damage > 0.);
            assert!(!standing.down(ordinal));
            assert_eq!(standing.matrix(ordinal), Some(m));
            assert_eq!(standing.occupancy.contributions(point[0], point[1]), count);
            continue;
        }
        let hit = found.unwrap_or_else(|| {
            panic!(
                "real Source contact absent {area} {ordinal}: {} car{:?}",
                scene.r2_trunk_status(),
                [car.x, car.y, car.damage]
            )
        });
        assert_eq!(
            (hit.flat, hit.give, hit.mass),
            (flat, give, if flat { 60. } else { 300. })
        );
        assert!(car.damage >= give * 2. * 0.85);
        assert!(standing.down(ordinal));
        assert_eq!(
            standing.occupancy.contributions(point[0], point[1]),
            count - 1
        );
        assert_eq!(standing.instances.matrices[ordinal], m);
        assert_ne!(standing.matrix(ordinal).unwrap(), m);
        assert!(
            scene
                .trunks
                .as_ref()
                .unwrap()
                .slots
                .iter()
                .flatten()
                .find(|s| s.ordinal == ordinal)
                .unwrap()
                .collider
                .is_none()
        );
        assert!(
            scene
                .take_tree_knocks(1)
                .unwrap()
                .iter()
                .all(Option::is_none)
        );
    }
}
