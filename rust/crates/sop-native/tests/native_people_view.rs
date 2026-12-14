#[allow(dead_code)]
#[path = "../src/native_people_view.rs"]
mod native_people_view;
use native_people_view::{Assets, Input, MAX_PEOPLE, PeopleView, PersonPose};
use sop_core::{
    city_identity::CityIds,
    crowd::{Appearance, Look},
    network::{GraphBudget, GraphLimits},
    player::{AnimationState, Clip},
    presentation::Transform,
};
use sop_world::models::{ActionSample, Model, avatar::AvatarLook};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::{Arc, OnceLock},
};

thread_local! {static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)};}
struct Alloc;
fn allocated() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocated();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocated();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
struct Source {
    model: Model,
    parts: Arc<Assets>,
    raw: Vec<u8>,
}
fn source() -> &'static Source {
    static SOURCE: OnceLock<Source> = OnceLock::new();
    SOURCE.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let raw = std::fs::read(root.join("figures.glb")).unwrap();
        let mut model = Model::decode(&raw, true).unwrap();
        model.prepare_actions().unwrap();
        let parts = Assets::prepare(&model, &raw).unwrap();
        Source { model, parts, raw }
    })
}
fn pose(id: sop_core::city_identity::CityActorId, person: usize) -> PersonPose {
    let mut animation = AnimationState::default();
    animation.play(Clip::Fall, true, 0.);
    animation.step(0.35, 1.);
    PersonPose {
        id,
                revision:Default::default(),
        appearance: Appearance {
            group: 1,
            person,
            choice: person % 14,
            look: Look {
                hex: [0xd9612c, 0x2f3a4f, 0xe3b99a, 0x3a2618],
                sleeves: person % 2 == 1,
            },
        },
        rider_seed: None,
        animation,
        transform: Transform {
            origin: [person as f64 + 2., -4., 7.5],
            axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        },
        held: true,
    }
}
#[derive(Debug, PartialEq)]
struct Snapshot {
    id: u64,
    frame: [[f32; 4]; 4],
    rows: [u32; 4],
    mix: [f32; 4],
    colors: [f32; 12],
    sleeves: bool,
    size: f32,
}
fn packed(v: &PeopleView) -> Vec<Snapshot> {
    v.instances()
        .iter()
        .map(|p| Snapshot {
            id: p.id.encoded(),
            frame: p.frame,
            rows: p.sample.rows,
            mix: p.sample.mix,
            colors: p.look.colors,
            sleeves: p.look.sleeves,
            size: p.figure_size,
        })
        .collect()
}
#[test]
fn exit_uses_actual_getin_vat_and_never_moves_the_overhead_actor() {
    let source = source();
    let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
    let owner = ids.allocate().unwrap();
    let p = pose(owner.id(), 3);
    let look = native_people_view::source_look(&mut None, p.appearance.look).unwrap();
    let exit = sop_world::models::avatar::AvatarSeat {
        seat: glam::DMat4::from_scale_rotation_translation(glam::DVec3::splat(0.7),
            glam::DQuat::IDENTITY, glam::dvec3(3.,1.,-2.)),
        door: [3.8,2.], elapsed:0., duration:0.48,
    };
    let show = |size| native_people_view::source_person_at_door(&source.model,p,look,size,Some(exit)).unwrap();
    let street = show(1.);
    assert_eq!(street.frame[3], [3.042,0.678,-2.,1.]);
    assert!((street.figure_size-0.945).abs()<1e-6);
    let getin = source.model.action_sample(ActionSample {
        clip:"getin",time:Clip::Getin.duration(),from:None,from_time:0.,weight:0.,
    }).unwrap();
    assert_eq!(street.sample.rows,getin.rows);
    let overhead = show(1.35);
    let normal = native_people_view::source_person(&source.model,p,look,1.35).unwrap();
    assert_eq!(overhead.frame,normal.frame);
    assert_eq!(overhead.sample.rows,normal.sample.rows);
    assert_eq!(overhead.sample.mix,normal.sample.mix);
}
#[test]
fn actual_source_look_action_and_held_roots_need_no_cycle_banks_or_clock() {
    let s = source();
    let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
    let leases: Vec<_> = (0..8).map(|_| ids.allocate().unwrap()).collect();
    let poses: Vec<_> = leases
        .iter()
        .enumerate()
        .map(|(i, l)| pose(l.id(), i))
        .collect();
    let mut view = PeopleView::new(s.parts.clone(), &s.model).unwrap();
    let status = view
        .update(
            &s.model,
            poses.iter().copied(),
            Input { street: true },
            true,
        )
        .unwrap();
    assert_eq!(
        (status.people, status.visible, status.capacity),
        (7, 7, MAX_PEOPLE)
    );
    for (instance, p) in view.instances().iter().zip(&poses[1..]) {
        assert_eq!(instance.id, p.id);
        assert_eq!(instance.frame, p.transform.render_matrix());
        assert_eq!(instance.figure_size, 1.);
        let look = AvatarLook::from_hex(p.appearance.look.hex, p.appearance.look.sleeves).unwrap();
        assert_eq!(instance.look.colors, look.colors);
        assert_eq!(instance.look.sleeves, look.sleeves);
        let a = p.animation;
        let sample = s
            .model
            .action_sample(ActionSample {
                clip: a.name.as_str(),
                time: a.t,
                from: a.from.map(|c| c.as_str()),
                from_time: a.ft,
                weight: a.w,
            })
            .unwrap();
        assert_eq!(instance.sample.rows, sample.rows);
        assert_eq!(instance.sample.mix, sample.mix);
    }
    view.update(
        &s.model,
        poses.iter().copied(),
        Input { street: false },
        true,
    )
    .unwrap();
    assert!(view.instances().iter().all(|p| p.figure_size == 1.35));
    view.update_with_life_size(
        &s.model,
        poses.iter().copied(),
        Input { street: true },
        true,
        false,
    )
    .unwrap();
    assert!(view.status().street);
    assert!(
        view.instances().iter().all(|p| p.figure_size == 1.35),
        "Photo detail must not shrink Source figures"
    );
    let not_ready = view
        .update(
            &s.model,
            poses.iter().copied(),
            Input { street: true },
            false,
        )
        .unwrap();
    assert_eq!(
        (not_ready.people, not_ready.visible, not_ready.ready),
        (7, 0, false)
    );
    view.update(
        &s.model,
        poses.iter().copied(),
        Input { street: true },
        true,
    )
    .unwrap();
    assert_eq!(view.instances().len(), 7);
    view.reset();
    assert!(view.instances().is_empty());
    assert_eq!(view.status().people, 0);
}
#[test]
fn malformed_overcapacity_and_foreign_owner_preserve_published_people() {
    let s = source();
    let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_PEOPLE+1).unwrap();
    let leases: Vec<_> = (0..MAX_PEOPLE+1).map(|_| ids.allocate().unwrap()).collect();
    let p = pose(leases[0].id(), 1);
    let mut view = PeopleView::new(s.parts.clone(), &s.model).unwrap();
    view.update(&s.model, [p], Input { street: true }, true)
        .unwrap();
    let before = packed(&view);
    let mut bad = p;
    bad.appearance.look.hex[0] = 0x1000000;
    assert!(
        view.update(&s.model, [bad], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    bad = p;
    bad.animation.t = f64::NAN;
    assert!(
        view.update(&s.model, [bad], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    bad = p;
    bad.transform.origin[0] = f64::MAX;
    assert!(
        view.update(&s.model, [bad], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    bad = p;
    bad.transform.axes[0][0] = 2.;
    assert!(
        view.update(&s.model, [bad], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    assert!(
        view.update(&s.model, [p, p], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    assert!(
        view.update(
            &s.model,
            leases.iter().enumerate().map(|(i, l)| pose(l.id(), i + 1)),
            Input { street: true },
            true
        )
        .is_err()
    );
    assert_eq!(packed(&view), before);
    let ambient = PersonPose {
        appearance: Appearance {
            person: 0,
            ..p.appearance
        },
        ..p
    };
    assert!(
        view.update(&s.model, [ambient, p], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    assert!(
        view.update(&s.model, [p, ambient], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
    let foreign = Model::decode(&s.raw, true).unwrap();
    assert!(!s.parts.supports(&foreign, p.appearance.look));
    assert!(PeopleView::new(s.parts.clone(), &foreign).is_err());
    assert!(
        view.update(&foreign, [p], Input { street: true }, true)
            .is_err()
    );
    assert_eq!(packed(&view), before);
}
#[test]
fn first_reordered_and_replaced_actual_lease_updates_have_zero_allocations() {
    let s = source();
    let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 8).unwrap();
    let leases: Vec<_> = (0..8).map(|_| ids.allocate().unwrap()).collect();
    let mut poses: [PersonPose; 7] = std::array::from_fn(|i| pose(leases[i].id(), i + 1));
    let mut view = PeopleView::new(s.parts.clone(), &s.model).unwrap();
    let bytes = view.retained_bytes();
    ALLOCS.set(Some(0));
    assert!(s.parts.supports(&s.model, poses[0].appearance.look));
    let bad_look = Look {
        hex: [0x1000000, 0, 0, 0],
        sleeves: false,
    };
    assert!(!s.parts.supports(&s.model, bad_look));
    view.update(&s.model, poses, Input { street: true }, true)
        .unwrap();
    for i in 0..32 {
        poses.rotate_left(1);
        view.update(&s.model, poses, Input { street: i % 2 == 0 }, true)
            .unwrap();
    }
    poses[0] = pose(leases[7].id(), 8);
    poses[0].appearance.look.hex[0] = 0xffc071;
    view.update(&s.model, poses, Input { street: true }, true)
        .unwrap();
    let allocations = ALLOCS.replace(None).unwrap();
    assert_eq!(allocations, 0);
    assert_eq!(view.retained_bytes(), bytes);
    assert_eq!(view.instances()[0].id, leases[7].id());
    assert!(
        view.instances()
            .iter()
            .zip(poses)
            .all(|(a, b)| a.id == b.id)
    );
}
