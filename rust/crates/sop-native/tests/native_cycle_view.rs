mod native_player_vehicle { pub use sop_app::road_player::OriginalRetired; }
#[allow(dead_code)]
#[path="../src/native_avatar_donor_data.rs"]
mod native_avatar_donor_data;
#[allow(dead_code)]
#[path = "../src/native_bag_placement.rs"]
mod native_bag_placement;
#[allow(dead_code)]
#[path = "../src/native_people_view.rs"]
mod native_people_view;
// Compile only the additive child; integration owner wires Main separately.
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
mod native_cycle_view {
    include!("../src/native_cycle_view.rs");
    #[cfg(test)]
    mod tests {
        use super::*;
        use sop_core::{
            city_identity::CityIds,
            driving::CourierColour,
            network::{GraphBudget, GraphLimits},
            presentation::Transform,
        };
        use std::{
            alloc::{GlobalAlloc, Layout, System},
            cell::Cell,
            sync::OnceLock,
        };
        #[test]
        fn source_cycle_lamp_bits_keep_headlights_braking_and_loose_ignition_distinct() {
            for (night, loose, brake, speed, expected) in [
                (true, false, false, 0., 48),
                (true, false, true, 4., 80),
                (false, false, true, 4., 64),
                (true, true, true, 0.499, 0),
                (true, true, true, 0.5, 48),
                (false, true, true, 4., 0),
            ] {
                assert_eq!(lamp_flags(night, loose, brake, speed), expected);
            }
        }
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
        struct Assets {
            model: Model,
            assets: Arc<CycleAssets>,
            detailed: Arc<PreparedAvatar>,
        }
        fn assets() -> &'static Assets {
            static A: OnceLock<Assets> = OnceLock::new();
            A.get_or_init(|| {
                let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
                let figure = std::fs::read(root.join("figures.glb")).unwrap();
                let mut model = Model::decode(&figure, true).unwrap();
                model.prepare_actions().unwrap();
                let assets = CycleAssets::prepare(&model, &figure).unwrap();
                let detailed = Arc::new(
                    PreparedAvatar::prepare(
                        sop_world::models::avatar::AvatarChoice::new(9).unwrap(),
                        &std::fs::read(root.join("rocketbox/male-adult-07.glb")).unwrap(),
                        &std::fs::read(root.join("rocketbox/clips.bin")).unwrap(),
                        &std::fs::read(root.join("rocketbox/actions.bin")).unwrap(),
                        sop_world::models::avatar::AvatarAppearance {
                            look: None,
                            outfit: -1,
                        },
                    )
                    .unwrap(),
                );
                Assets {
                    model,
                    assets,
                    detailed,
                }
            })
        }
        fn view() -> CycleView {
            let a = assets();
            CycleView::new(a.assets.clone(), &a.model, a.detailed.clone(), |_, _| -1).unwrap()
        }
        #[test]
        fn self_slot_aggregates_without_allocating_or_replacing_any_npc_owner() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), MAX_CYCLES).unwrap();
            let leases: Vec<_> = (0..MAX_CYCLES).map(|_| ids.allocate().unwrap()).collect();
            let body = car(Kind::Bike, 3., None);
            let make = |id| CycleInstance {
                registration:123456,
                shared:None,stand:None,
                wheels:None,
                id,
                key: Key {
                    kind: Kind::Bike,
                    courier: None,
                    detail: Detail::Overhead,
                },
                frame: pose(id, &body).transform.render_matrix(),
                paint: [0.2, 0.3, 0.4, 1.],
                lamps: 0,
                figure_size: 1.35,
                cranks: None,
            };
            let look = body.rider.unwrap();
            let look = AvatarLook::from_hex(look.hex, look.sleeves).unwrap();
            let sample = a
                .model
                .action_sample(ActionSample {
                    clip: "bike",
                    time: 0.25,
                    from: None,
                    from_time: 0.,
                    weight: 0.,
                })
                .unwrap();
            let simple = |id| simple_people::Instance {
                id,
                frame: make(id).frame,
                sample,
                look,
                figure_size: 1.35,
            };
            v.frames
                .extend(leases[..MAX_CYCLES - 1].iter().map(|l| make(l.id())));
            v.simple
                .extend(leases[..SIMPLE_RIDERS].iter().map(|l| simple(l.id())));
            let player = make(leases[MAX_CYCLES - 1].id());
            let self_simple = simple(player.id);
            let capacities = (v.frames.capacity(), v.simple.capacity());
            ALLOCS.set(Some(0));
            for _ in 0..32 {
                v.push_player(Some(player), Some(self_simple)).unwrap();
                assert_eq!(v.frames.len(), MAX_CYCLES);
                assert_eq!(v.simple.len(), SIMPLE_RIDERS + 1);
                assert_eq!(v.frames.last().unwrap().id, player.id);
                v.pop_player(true, true);
            }
            assert_eq!(ALLOCS.replace(None), Some(0));
            assert_eq!((v.frames.capacity(), v.simple.capacity()), capacities);
            assert_eq!(v.frames[0].id, leases[0].id());
            assert_eq!(v.frames.len(), MAX_CYCLES - 1);
            assert!(v.push_player(Some(v.frames[0]), None).is_err());
            assert!(v.push_player(None, Some(self_simple)).is_err());
            assert_eq!(v.simple.len(), SIMPLE_RIDERS);
            assert_eq!(v.frames.len(), MAX_CYCLES - 1);
        }
        #[test]
        fn five_real_mounted_and_three_civilian_roles_share_the_source_person_owner(){
            let a=assets();let mut v=view();
            let ids=CityIds::new(&GraphBudget::new(GraphLimits::default()),MAX_COHORT+1).unwrap();
            let leases:Vec<_>=(0..MAX_COHORT+1).map(|_|ids.allocate().unwrap()).collect();
            let mut cars:Vec<_>=(0usize..5).map(|i|car(if i.is_multiple_of(2){Kind::Bike}else{Kind::Moto},3.+i as f64,None)).collect();
            let poses=|cars:&[Car]|cars.iter().enumerate().map(|(i,c)|pose(leases[i].id(),c)).collect::<Vec<_>>();
            v.plan_claims(poses(&cars),input(),ready()).unwrap();
            for(i,c)in cars.iter_mut().enumerate(){v.commit_claim(leases[i].id(),c).unwrap();}
            assert_eq!(v.claims().count(), 5);
            v.finish_claims().unwrap();
            assert!(v.update_global_people(&a.model,None::<[CyclePose;0]>,[],&[],0.,
                &mut|_,_,l| Ok(l), &mut|_| Ok(false), &mut|_,_|Ok(()), &|_|None)
                .unwrap_err().to_string().contains("fresh poses required"));
            // Same shared FigureKit path for an alighter, real ambient refill
            // and F driver. IDs are genuine independent allocator leases.
            let people:Vec<_>=(0..3).map(|i|PersonPose{id:leases[5+i].id(),revision:Default::default(),appearance:sop_core::crowd::Appearance{
                group:1,person:1+i,choice:13,look:cars[i].rider.unwrap()},rider_seed:None,
                animation:sop_core::player::AnimationState::default(),transform:Transform{origin:[5.+i as f64,1.,5.5],axes:[[1.,0.,0.],[0.,1.,0.],[0.,0.,1.]]},held:false}).collect();
            let capacity=v.retained_bytes();let tables=(v.people.capacity(),v.pending.capacity(),v.simple.capacity());
            assert_eq!(tables,(crate::native_people_view::MAX_PEOPLE,MAX_MOUNTED,MAX_COHORT+2));
            assert_eq!(tables.0 + SIMPLE_RIDERS, MAX_COHORT);assert_eq!(v.people_capacity(),MAX_COHORT);
            for street in [true,false]{let mut tier=input();tier.street=street;
                v.plan_claims(poses(&cars),tier,ready()).unwrap();
                assert!(v.claims().next().is_none());
                v.finish_claims().unwrap();
                let mut queried=Vec::new();
                let expected:Vec<_>=v.group_order[..v.group_count].iter().flat_map(|key|
                    v.selected.iter().enumerate().filter_map(move |(i,s)|(key_slot(s.key)==*key).then_some(i))).collect();
                assert_eq!(grouped(&v.selected,&v.group_heads,&v.group_order[..v.group_count]).collect::<Vec<_>>(),expected);
                v.update_global_people(&a.model,None::<[CyclePose;0]>,people.iter().copied(),&[],1./60.,&mut |id,at,lamps|{
                    queried.push((id,at,lamps));
                    sop_render::car_environment::frame::pack_area(lamps,6)
                },&mut|_|Ok(false),&mut|_,_|Ok(()),&|_|None).unwrap();
                assert_eq!(queried.len(),cars.len());
                for(id,at,lamps)in queried{
                    let n=leases.iter().position(|l|l.id()==id).unwrap();
                    assert_eq!(at,[cars[n].x,cars[n].y]);
                    let packet=v.frames.iter().find(|p|p.id==id).unwrap();
                    assert_eq!(sop_render::car_environment::frame::unpack_area(packet.lamps),(lamps,6));
                }
                assert_eq!(v.status().extra_people,3);assert_eq!(v.simple.len()+v.instances().count(),8);
                assert_eq!(v.retained_bytes(),capacity);assert_eq!((v.people.capacity(),v.pending.capacity(),v.simple.capacity()),tables);
                let expected:std::collections::BTreeSet<_>=leases[..8].iter().map(|l|l.id().encoded()).collect();
                let actual:std::collections::BTreeSet<_>=v.simple.iter().map(|p|p.id.encoded()).chain(v.instances().map(|p|p.id.encoded())).collect();assert_eq!(actual,expected);
            }
            let bad=[people[0],people[1],people[0]];
            assert!(v.update_with_people(&a.model,poses(&cars),bad,&[],0.).unwrap_err().to_string().contains("duplicate native extra Crowd ID"));
            // Redraw with a valid frame immediately, without poisoning the next plan.
            v.plan_claims(poses(&cars),input(),ready()).unwrap();
            v.finish_claims().unwrap();
            v.update_with_people(&a.model,poses(&cars),people.iter().copied(),&[],0.).unwrap();
            let mut invalid=poses(&cars);
            invalid[2]=invalid[0];
            assert!(v.plan_claims(invalid,input(),ready()).is_err());
            v.plan_claims(poses(&cars),input(),ready()).unwrap();
            v.finish_claims().unwrap();
            let duplicate=PersonPose{id:leases[0].id(),..people[0]};
            assert!(v.update_with_people(&a.model,poses(&cars),[duplicate],&[],0.).is_err());
            let ninth=PersonPose{id:leases[8].id(),..people[0]};
            v.update_with_people(&a.model,poses(&cars),people.iter().copied().chain([ninth]),&[],0.).unwrap();
            assert_eq!(v.status().extra_people,4);
            assert_eq!(v.simple.len()+v.instances().count(),9);
            assert_eq!(v.retained_bytes(),capacity);
            let overflow=leases[5..].iter().map(|l|PersonPose{id:l.id(),..people[0]});
            assert!(v.update_with_people(&a.model,poses(&cars),overflow,&[],0.).is_err());
        }
        #[test]
        fn held_roster_reclassifies_for_shadow_capture_and_camera_turn_without_allocating() {
            use simple_people::Coverage::*;
            let a = assets();
            let graph = GraphBudget::new(GraphLimits::default());
            let mut view = CycleView::new_population(
                a.assets.clone(), &a.model, a.detailed.clone(), |_, _| -1, 4, &graph,
            ).unwrap();
            let ids = CityIds::new(&graph, 4).unwrap();
            let leases: [_; 4] = std::array::from_fn(|_| ids.allocate().unwrap());
            let look = car(Kind::Bike, 3., None).rider.unwrap();
            let people: [_; 4] = std::array::from_fn(|i| PersonPose {
                id: leases[i].id(),
                revision: Default::default(),
                appearance: sop_core::crowd::Appearance {
                    group: 1, person: i, choice: 13, look,
                },
                rider_seed: None,
                animation: Default::default(),
                transform: Transform {
                    origin: [i as f64, 3., 0.],
                    axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                },
                held: i == 2,
            });
            let mut camera = input();
            camera.street = false;
            view.plan_claims([], camera, ready()).unwrap();
            view.finish_claims().unwrap();
            view.update_with_people(&a.model, [], people, &[], 0.).unwrap();
            assert!(view.simple.is_empty());
            assert_eq!(view.status().simple_riders, 4);
            let bytes = view.retained_bytes();
            ALLOCS.set(Some(0));
            for _ in 0..2 {
                view.prepare_civilians_by(&a.model, |[x, _, _]| match x as usize {
                    0 => ShadowOnly, 2 => Hidden, _ => Visible,
                }).unwrap();
                assert_eq!((view.simple.len(), view.shadow_only), (3, 1));
                for (row, index) in view.simple.iter().zip([1, 3, 0]) {
                    assert_eq!(row.id, leases[index].id());
                }
                assert!(view.people_slots[2].as_ref().unwrap().look.is_none());
            }
            // Same accepted simulation, a different camera. Previously hidden
            // actors must appear even if their own animation is held.
            view.prepare_civilians_by(&a.model, |[x, _, _]| {
                if x == 2. { Visible } else { Hidden }
            }).unwrap();
            assert_eq!((view.simple.len(), view.shadow_only), (1, 0));
            assert_eq!(view.simple[0].id, leases[2].id());
            view.prepare_civilians(&a.model, None).unwrap();
            assert_eq!(view.simple.len(), 4);
            for (row, lease) in view.simple.iter().zip(&leases) {
                assert_eq!(row.id, lease.id());
            }
            assert_eq!(ALLOCS.replace(None), Some(0));
            assert_eq!(view.retained_bytes(), bytes);
        }
        fn input() -> Input {
            Input {
                camera: Camera {
                    eye: [0., 2.1, 0.],
                    target: [10., 1., 0.],
                    up: [0., 1., 0.],
                    fov: 60.,
                    near: 0.1,
                },
                street: true,
                bag_life_size: false,
                car_reach: 30.,
                avatar_reach: 36., avatar_budget:24,
                night: false,
            }
        }
        fn ready() -> Ready {
            Ready {
                frames: true,
                simple: true,
                bags: true,
                detailed: true,
            }
        }
        fn car(kind: Kind, x: f64, courier: Option<CourierColour>) -> Car {
            let mut c = Car::from_two_wheel(kind, x, 0., 0.31).unwrap();
            c.rider = Some(SourceLook {
                hex: [0x3b4a63, 0x23272e, 0xe3b99a, 0x2a1d15],
                sleeves: true,
            });
            c.courier = courier.map(Into::into);
            c.advance_cycle_rider(1. / 60., false).unwrap();
            c
        }
        fn pose(id: CityActorId, c: &Car) -> CyclePose {
            let sop_core::driving::VehicleKind::TwoWheel(kind) = c.kind() else {
                panic!("cycle")
            };
            let (co, si) = (c.h.cos(), c.h.sin());
            CyclePose {
                share_system:None,stand:c.parked_stand(),
                wheels:c.external_cycle_wheels(),
                id,
                kind,
                courier: c.courier,
                paint: [0.2, 0.3, 0.4, 1.],
                x: c.x,
                y: c.y,
                h: c.h,
                height: 5.5,
                level: None,
                vx: c.vx,
                vy: c.vy,
                angular_velocity: c.w,
                loose: false,
                braking: c.braking,
                transform: Transform {
                    origin: [c.x, c.y, 5.5],
                    axes: [[co, si, 0.], [-si, co, 0.], [0., 0., 1.]],
                },
                ride: c.cycle_animation(),
                rider: c.cycle_rider(),
            }
        }
        #[test]
        fn photo_fitted_cycle_and_actual_m013_picture_keep_source_readability_size() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
            let lease = ids.allocate().unwrap();
            let mut c = car(Kind::Bike, 3., None);
            v.plan_claims_with_life_size([pose(lease.id(), &c)], input(), ready(), false)
                .unwrap();
            v.commit_claim(lease.id(), &mut c).unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [pose(lease.id(), &c)], &[], 0.).unwrap();
            assert_eq!(v.frames[0].key.detail, Detail::Fitted);
            assert_eq!(v.frames[0].figure_size, 1.35);
            assert!(v.frames[0].cranks.is_some());
            assert_eq!(v.status().detailed_riders, 1);
            let picture = glam::Mat4::from_cols_array_2d(&v.instance().unwrap().packet.uniform().body.model);
            for i in 0..3 {
                assert!((picture.col(i).truncate().length() - 1.35).abs() < 1e-5);
            }
            assert!(
                (v.detailed
                    .controller
                    .state()
                    .root
                    .x_axis
                    .truncate()
                    .length()
                    - 1.)
                    .abs()
                    < 1e-9,
                "actual controller/body root must remain rigid"
            );
        }
        #[test]
        fn real_group_order_claims_then_shared_m013_and_simple_riders_survive_view_changes() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 3).unwrap();
            let leases: Vec<_> = (0..3).map(|_| ids.allocate().unwrap()).collect();
            let mut cars = [
                car(Kind::Bike, 3., Some(CourierColour::Pink)),
                car(Kind::Moto, 4., None),
                car(Kind::Bike, 5., Some(CourierColour::Pink)),
            ];
            v.plan_claims(
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                input(),
                Ready {
                    detailed: false,
                    ..ready()
                },
            )
            .unwrap();
            assert_eq!(v.claims().count(), 0);
            v.finish_claims().unwrap();
            v.update(
                &a.model,
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                &[],
                1. / 60.,
            )
            .unwrap();
            assert_eq!(
                (v.status().simple_riders, v.status().detailed_riders),
                (3, 0)
            );
            v.plan_claims_with_life_size(
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                input(),
                Ready {
                    detailed: false,
                    ..ready()
                },
                false,
            )
            .unwrap();
            v.finish_claims().unwrap();
            v.update(
                &a.model,
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                &[],
                0.,
            )
            .unwrap();
            assert!(
                v.frames
                    .iter()
                    .all(|f| f.key.detail == Detail::Fitted && f.figure_size == 1.35)
            );
            assert!(
                v.frames
                    .iter()
                    .filter(|f| f.key.kind == Kind::Bike)
                    .all(|f| f.cranks.is_some())
            );
            v.plan_claims(
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                input(),
                ready(),
            )
            .unwrap();
            let claims: Vec<_> = v.claims().collect();
            assert_eq!(
                claims.iter().map(|c| c.id).collect::<Vec<_>>(),
                [leases[0].id(), leases[2].id(), leases[1].id()]
            );
            assert_eq!(
                claims.iter().map(|c| c.seed).collect::<Vec<_>>(),
                [104729, 209458, 314187]
            );
            for (i, c) in cars.iter_mut().enumerate() {
                v.commit_claim(leases[i].id(), c).unwrap();
            }
            v.finish_claims().unwrap();
            v.update(
                &a.model,
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                &[],
                1. / 60.,
            )
            .unwrap();
            assert_eq!(
                (
                    v.status().frames,
                    v.status().fitted,
                    v.status().simple_riders,
                    v.status().detailed_riders
                ),
                (3, 3, 2, 1)
            );
            let detailed = v.instance().unwrap();
            assert_eq!(detailed.id, leases[0].id());
            assert!(detailed.packet.owns(&a.detailed.source));
            assert_eq!(
                v.frames[0].cranks.unwrap(),
                cycle::pedal_matrices(
                    pose(leases[0].id(), &cars[0]).transform.render_matrix_f64(),
                    cars[0].cycle_crank_phase(),
                    1.,cars[0].cycle_animation().unwrap().foot_down
                )
                .unwrap()
            );
            let overhead = Input {
                street: false,
                ..input()
            };
            v.plan_claims(
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                overhead,
                ready(),
            )
            .unwrap();
            assert_eq!(v.claims().count(), 0);
            v.finish_claims().unwrap();
            v.update(
                &a.model,
                cars.iter()
                    .enumerate()
                    .map(|(i, c)| pose(leases[i].id(), c)),
                &[],
                0.,
            )
            .unwrap();
            assert_eq!(
                (
                    v.status().fitted,
                    v.status().simple_riders,
                    v.status().detailed_riders
                ),
                (0, 3, 0)
            );
            assert!(v.instance().is_none());
            assert!(
                v.frames
                    .iter()
                    .all(|f| f.figure_size == 1.35 && f.cranks.is_none())
            );
            assert_eq!(v.status().source_claims, 3);
        }
        #[test]
        fn strict_source_body_reach_hysteresis_and_core_bag_sink_are_visible_packets() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
            let lease = ids.allocate().unwrap();
            let mut c = car(Kind::Bike, 30., None);
            c.rider = None;
            for (x, want) in [
                (30., false),
                (29., true),
                (33., true),
                (34.5, false),
                (33., false),
            ] {
                c.x = x;
                v.plan_claims([pose(lease.id(), &c)], input(), ready())
                    .unwrap();
                v.finish_claims().unwrap();
                v.update(&a.model, [pose(lease.id(), &c)], &[], 0.).unwrap();
                assert_eq!(v.frames[0].key.detail == Detail::Fitted, want);
            }
            let mut bags =
                cycle::bags::Bags::new(&GraphBudget::new(GraphLimits::default()), 128).unwrap();
            bags.drop_at([3., -4.], CourierColour::Blue, 0.7, &mut |_, _| Ok(5.5))
                .unwrap();
            bags.update(181.5, [0., 0.], &mut |_, _| Ok(5.5)).unwrap();
            v.plan_claims([], input(), ready()).unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [], bags.list(), 0.).unwrap();
            assert_eq!(v.bags[0].model[3], [3., 5.25, 4., 1.]);
            assert_eq!(v.bags[0].colour, CourierColour::Blue.into());
            v.plan_claims(
                [],
                Input {
                    bag_life_size: true,
                    ..input()
                },
                ready(),
            )
            .unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [], bags.list(), 0.).unwrap();
            let picture = glam::Mat4::from_cols_array_2d(&v.bags[0].model);
            assert!(
                (picture.x_axis.length() - crate::native_bag_placement::BAG_SCALE as f32).abs()
                    < 0.00001
            );
            assert_eq!(v.bags[0].model[3], [3., 5.25, 4., 1.]);
            let unready = Ready {
                bags: false,
                ..ready()
            };
            v.plan_claims([pose(lease.id(), &c)], input(), unready)
                .unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [pose(lease.id(), &c)], bags.list(), 0.)
                .unwrap();
            assert!(v.frames.is_empty() && v.simple.is_empty() && v.bags.is_empty());
        }
        #[test]
        fn steady_real_mounted_packet_updates_allocate_nothing_and_missing_claim_owner_fails() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
            let lease = ids.allocate().unwrap();
            let mut c = car(Kind::Bike, 3., None);
            v.plan_claims([pose(lease.id(), &c)], input(), ready())
                .unwrap();
            assert!(v.finish_claims().is_err());
            v.commit_claim(lease.id(), &mut c).unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [pose(lease.id(), &c)], &[], 1. / 60.)
                .unwrap();
            let cap = v.retained_bytes();
            let clock = c.cycle_animation();
            ALLOCS.set(Some(0));
            for _ in 0..32 {
                v.plan_claims([pose(lease.id(), &c)], input(), ready())
                    .unwrap();
                v.finish_claims().unwrap();
                v.update(&a.model, [pose(lease.id(), &c)], &[], 1. / 60.)
                    .unwrap();
            }
            let n = ALLOCS.replace(None).unwrap();
            assert_eq!(n, 0);
            assert_eq!(v.retained_bytes(), cap);
            assert_eq!(c.cycle_animation(), clock);
            assert_eq!(v.random.draws(), 0);
        }
        #[test]
        fn actual_event_rebinds_new_person_identity_and_action_with_no_extra_controller_or_heap() {
            let a = assets();
            let mut v = view();
            let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 3).unwrap();
            let car_id = ids.allocate().unwrap();
            let person_id = ids.allocate().unwrap();
            let other_id = ids.allocate().unwrap();
            let mut c = car(Kind::Bike, 3., None);
            v.plan_claims([pose(car_id.id(), &c)], input(), ready())
                .unwrap();
            v.commit_claim(car_id.id(), &mut c).unwrap();
            v.finish_claims().unwrap();
            v.update(&a.model, [pose(car_id.id(), &c)], &[], 1. / 60.)
                .unwrap();
            let source_look = c.rider.unwrap();
            let mut animation = sop_core::player::AnimationState::default();
            animation.play(sop_core::player::Clip::Fall, true, 0.);
            animation.step(0.2, 1.);
            let p = PersonPose {
                id: person_id.id(),
                revision:Default::default(),
                appearance: sop_core::crowd::Appearance {
                    group: 1,
                    person: 1,
                    choice: 9,
                    look: source_look,
                },
                rider_seed: Some(FIRST_SEED),
                animation,
                transform: Transform {
                    origin: [3., 1., 5.5],
                    axes: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
                },
                held: false,
            };
            let other = PersonPose {
                id: other_id.id(),
                revision:Default::default(),
                appearance: sop_core::crowd::Appearance {
                    person: 2,
                    choice: 2,
                    ..p.appearance
                },
                rider_seed: Some(209458),
                ..p
            };
            c.rider = None;
            c.rider_seed = None;
            let cap = v.retained_bytes();
            ALLOCS.set(Some(0));
            v.transfer_ejected(car_id.id(), person_id.id()).unwrap();
            v.plan_claims([pose(car_id.id(), &c)], input(), ready())
                .unwrap();
            v.finish_claims().unwrap();
            v.update_with_people(&a.model, [pose(car_id.id(), &c)], [p, other], &[], 1. / 60.)
                .unwrap();
            let allocs = ALLOCS.replace(None).unwrap();
            assert_eq!(allocs, 0);
            assert_eq!(v.retained_bytes(), cap);
            assert_eq!(v.instance().unwrap().id, person_id.id());
            assert_eq!(v.detailed.rebound, Some((person_id.id(), 1, 1)));
            assert_eq!(
                (
                    v.status().extra_people,
                    v.status().simple_riders,
                    v.status().detailed_riders
                ),
                (2, 1, 1)
            );
            assert_eq!(v.simple[0].id, other_id.id());
            let prepared = &a.detailed;
            let mut fresh = prepared.civilian_controller(1, 1).unwrap();
            let forward = (glam::DVec3::from_array(input().camera.target)
                - glam::DVec3::from_array(input().camera.eye))
            .normalize();
            fresh
                .update(
                    &prepared.source,
                    &prepared.clips,
                    AvatarVisualInput {
                        target: p.transform.render_matrix_f64(),
                        action: AvatarAction {
                            name: "fall",
                            time: animation.t,
                            from: animation.from.map(|c| c.as_str()),
                            from_time: animation.ft,
                            from_weight: animation.w,
                            looped: false,
                            from_looped: true,
                            blend: false,
                            gait: animation.gait,
                            phase: animation.phase,
                            foot_down: 0.,
                        },
                        seat: None,
                        dt: 1. / 60.,
                        camera_forward: forward.to_array(),
                        idle_choice: 0.,
                    },
                    None,
                )
                .unwrap();
            let expected = prepared.pose(&fresh).unwrap();
            let actual = v.instance().unwrap().packet;
            assert_eq!(actual.uniform().body.bones, expected.uniform().body.bones);
            assert_eq!(actual.uniform().body.model, expected.uniform().body.model);
            // The same extra person is visible before a typed transfer, and while
            // detailed GPU readiness is absent; the source simple action remains.
            let no_detail = Ready {
                detailed: false,
                ..ready()
            };
            v.plan_claims([pose(car_id.id(), &c)], input(), no_detail)
                .unwrap();
            v.finish_claims().unwrap();
            v.update_with_people(&a.model, [pose(car_id.id(), &c)], [p, other], &[], 0.)
                .unwrap();
            assert_eq!(v.status().simple_riders, 2);
            assert!(v.instance().is_none());
            let mut self_actor = prepared.controller(0, 0).unwrap();
            assert!(
                self_actor
                    .reclaim_civilian(&prepared.source, &prepared.clips, 1, 1)
                    .is_err()
            );
            let fresh_source = sop_world::models::avatar::AvatarSource::decode(
                sop_world::models::avatar::AvatarChoice::new(9).unwrap(),
                &std::fs::read(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../../public/rocketbox/male-adult-07.glb"),
                )
                .unwrap(),
            )
            .unwrap();
            assert!(
                v.detailed
                    .controller
                    .reclaim_civilian(&fresh_source, &prepared.clips, 1, 1)
                    .is_err()
            );
        }
        #[test]
        fn eighth_logical_rider_and_source_tier_fallback_keep_all_body_ids_without_frame_allocation(){
            let a=assets();let mut v=view();let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,80).unwrap();
            let leases:Vec<_>=(0..80).map(|_|ids.allocate().unwrap()).collect();
            let mut cars:Vec<_>=leases.iter().enumerate().map(|(i,l)|(l.id(),car(Kind::Bike,3.+i as f64*0.01,None))).collect();
            let mut inp=input();inp.avatar_budget=2;
            v.plan_claims(cars.iter().map(|(id,c)|pose(*id,c)),inp,ready()).unwrap();
            for (id,c) in &mut cars{v.commit_claim(*id,c).unwrap();}v.finish_claims().unwrap();
            assert_eq!(v.consume_gameplay_elapsed(10.).unwrap(),0.);assert_eq!(v.consume_gameplay_elapsed(10.).unwrap(),0.);
            let bytes=v.retained_bytes();ALLOCS.with(|v|v.set(Some(0)));
            let result=v.update(&a.model,cars.iter().map(|(id,c)|pose(*id,c)),&[],0.);
            let allocations=ALLOCS.with(|v|v.replace(None).unwrap());result.unwrap();
            assert_eq!(allocations,0);assert_eq!(v.frames.len(),80);assert_eq!(v.instances().count(),2);assert_eq!(v.simple.len(),64);
            assert_eq!(v.frames[7].id,leases[7].id());assert_eq!(v.retained_bytes(),bytes);
            assert_eq!(v.consume_gameplay_elapsed(10.25).unwrap(),0.25);assert_eq!(v.consume_gameplay_elapsed(10.25).unwrap(),0.);
        }

    }
}
