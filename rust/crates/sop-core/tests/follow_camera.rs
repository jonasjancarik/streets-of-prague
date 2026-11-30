use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    boarding::Play,
    driving::Car,
    follow_camera::{
        host::{self, Eyes, Floor, LookInput, Recentring},
        *,
    },
    physical::Physics,
    play::Ground,
    player::Walker,
    support::Support,
    vehicle::{self, FourWheelClass},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::VecDeque,
    io::Read,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static ALLOCS:Cell<usize>=const{Cell::new(0)};static MAX_ERROR:Cell<f64>=const{Cell::new(0.)};}
struct Allocator;
fn count() {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Golden {
    traces: Vec<Trace>,
    host_traces: Vec<HostTrace>,
    helper_cars: Vec<HelperCar>,
    helper_feet: Vec<HelperFoot>,
}
#[derive(Deserialize)]
struct Trace {
    name: String,
    frames: Vec<Frame>,
}
#[derive(Deserialize)]
struct Frame {
    input: Input,
    incoming: Option<Incoming>,
    queries: Vec<(f64, f64, bool)>,
    output: Option<Value>,
    state: Value,
    wide_zero: bool,
}
#[derive(Deserialize)]
struct Input {
    kind: String,
    #[serde(default)]
    dt: f64,
    #[serde(default)]
    scene: String,
    #[serde(default)]
    actor: Value,
    #[serde(default)]
    options: Value,
}
#[derive(Deserialize)]
struct HostTrace {
    frames: Vec<HostFrame>,
}
#[derive(Deserialize)]
struct HostFrame {
    input: HostInput,
    before: Eyes,
    eyes: Eyes,
    anchor: Value,
    moved: bool,
    state: Value,
}
#[derive(Deserialize)]
struct HostInput {
    dt: f64,
    carried: Option<Followed>,
    vehicle: bool,
    headset: bool,
    set: Option<Eyes>,
}
#[derive(Deserialize)]
struct HelperCar {
    kind: FourWheelClass,
    physical: bool,
    overboard: bool,
    floor: Floor,
    covered: bool,
    yaw: f64,
    pitch: f64,
    expected: Value,
}
#[derive(Deserialize)]
struct HelperFoot {
    walker: Value,
    play: Option<Play>,
    floor: Floor,
    yaw: f64,
    pitch: f64,
    expected: Value,
}
fn close(a: f64, b: f64) {
    MAX_ERROR.with(|m| m.set(m.get().max((a - b).abs())));
    assert!((a - b).abs() < 1e-7, "{a}!={b}");
}
fn same(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                same(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{a:?}/{b:?}");
            for (k, a) in a {
                same(a, &b[k]);
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn data() -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut b = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/follow-camera.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut b)
    .unwrap();
    assert!(b.len() <= CAP);
    serde_json::from_slice(&b).unwrap()
}
struct Field<'a> {
    scene: &'a str,
    frame: usize,
    expected: VecDeque<(f64, f64, bool)>,
    bounds: Option<Bounds>,
}
impl Blocked for Field<'_> {
    fn prepare(&mut self, b: Bounds) -> Result<(), Error> {
        self.bounds = Some(b);
        Ok(())
    }
    fn at(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        let (ex, ey, ev) = self
            .expected
            .pop_front()
            .expect("no additional source query");
        close(x, ex);
        close(y, ey);
        let b = self.bounds.unwrap();
        assert!(
            x >= b.centre[0] - b.radius
                && x <= b.centre[0] + b.radius
                && y >= b.centre[1] - b.radius
                && y <= b.centre[1] + b.radius
        );
        let v = match self.scene {
            "clear" => false,
            "side" => y < -0.15,
            "wall" => x < -1.4,
            "corner" => x < -1.1 || y < -0.18,
            "moving" => (35..85).contains(&self.frame) && x < 0.1,
            _ => panic!("bad fixture field"),
        };
        assert_eq!(v, ev);
        Ok(v)
    }
}
#[test]
fn actual_source_complete_follow_camera_springs_queries_modes_identity_and_blend() {
    let g = data();
    assert_eq!(g.traces.len(), 80);
    let (mut frames, mut queries) = (0, 0);
    for trace in g.traces {
        let mut camera = FollowCamera::default();
        for (i, f) in trace.frames.into_iter().enumerate() {
            frames += 1;
            queries += f.queries.len();
            let mut field = Field {
                scene: &f.input.scene,
                frame: i,
                expected: f.queries.into(),
                bounds: None,
            };
            let collision = if f.input.scene == "absent" {
                Collision::Absent
            } else {
                Collision::Prepared(&mut field)
            };
            let actual = match f.input.kind.as_str() {
                "rest" => {
                    camera.rest();
                    None
                }
                "foot" => Some(
                    camera
                        .foot(
                            f.input.dt,
                            serde_json::from_value(f.input.actor).unwrap(),
                            serde_json::from_value(f.input.options).unwrap(),
                            f.incoming,
                            collision,
                            128,
                        )
                        .unwrap(),
                ),
                "chase" => Some(
                    camera
                        .chase(
                            f.input.dt,
                            serde_json::from_value(f.input.actor).unwrap(),
                            serde_json::from_value(f.input.options).unwrap(),
                            f.incoming,
                            collision,
                            128,
                        )
                        .unwrap(),
                ),
                _ => panic!("bad fixture operation"),
            };
            assert!(field.expected.is_empty(), "{} frame{i}", trace.name);
            if let (Some(c), Some(expected)) = (actual, f.output) {
                same(
                    &json!({"eye":c.eye,"target":c.target,"up":c.up,"fov":c.fov}),
                    &expected,
                );
            }
            same(&serde_json::to_value(camera.snapshot()).unwrap(), &f.state);
            assert_eq!(
                camera.snapshot().wide.x == 0. && camera.snapshot().wide.v == 0.,
                f.wide_zero
            );
        }
    }
    assert_eq!((frames, queries), (16986, 201617));
    MAX_ERROR.with(|m| {
        eprintln!(
            "Source FollowCamera: {frames} frames/{queries} queries, maximum numeric error {:e}",
            m.get()
        )
    });
}
#[test]
fn unchanged_main_caller_recentres_only_after_source_anchor_and_uses_real_pose_fields() {
    let g = data();
    assert_eq!(g.host_traces.len(), 16);
    let mut frames = 0;
    for trace in g.host_traces {
        let mut camera = FollowCamera::default();
        let mut memory = Recentring::default();
        let mut eyes = trace.frames[0].before;
        for f in trace.frames {
            frames += 1;
            if let Some(set) = f.input.set {
                eyes = set;
            }
            same(
                &serde_json::to_value(eyes).unwrap(),
                &serde_json::to_value(f.before).unwrap(),
            );
            let moved = memory
                .update(
                    &mut camera,
                    &mut eyes,
                    LookInput {
                        dt: f.input.dt,
                        carried: f.input.carried,
                        vehicle: f.input.vehicle,
                        headset: f.input.headset,
                    },
                )
                .unwrap();
            assert_eq!(moved, f.moved);
            same(
                &serde_json::to_value(eyes).unwrap(),
                &serde_json::to_value(f.eyes).unwrap(),
            );
            same(&serde_json::to_value(memory.anchor()).unwrap(), &f.anchor);
            same(&serde_json::to_value(camera.snapshot()).unwrap(), &f.state);
        }
    }
    assert_eq!(frames, 2880);
    assert_eq!(g.helper_cars.len(), 234);
    assert_eq!(g.helper_feet.len(), 108);
    for (i, h) in g.helper_cars.into_iter().enumerate() {
        let mut car =
            Car::from_profile(vehicle::profile(h.kind, None).unwrap(), 2., 3., 0.3).unwrap();
        car.vx = 4.;
        car.vy = 1.;
        if h.overboard {
            let mut value = serde_json::to_value(&car).unwrap();
            value["bridge"] = json!({"overboard":{"level":2,"z":8.}});
            car = serde_json::from_value(value).unwrap();
        }
        if h.physical {
            car.physical = Some(Box::new(Physics::new(&mut car, &Height(2.)).unwrap()));
        }
        let key = FollowKey::new(1, i as u64 + 1).unwrap();
        let actual = host::car(&car, key, h.floor, h.covered, h.yaw, h.pitch).unwrap();
        let mut expected = h.expected;
        expected["actor"]["key"] = serde_json::to_value(key).unwrap();
        same(&serde_json::to_value(actual).unwrap(), &expected);
    }
    for h in g.helper_feet {
        let w = &h.walker;
        let walker = Walker {
            x: w["x"].as_f64().unwrap(),
            y: w["y"].as_f64().unwrap(),
            h: w["h"].as_f64().unwrap(),
            z: w["z"].as_f64().unwrap(),
            perch: w["perch"].as_f64().unwrap(),
            flight: serde_json::from_value(w["flight"].clone()).unwrap(),
            ..Default::default()
        };
        let mut support = Support::default();
        support.level = Some(w["level"].as_i64().unwrap() as i32);
        let actual = host::foot(&walker, &support, h.play, h.floor, h.yaw, h.pitch).unwrap();
        same(&serde_json::to_value(actual).unwrap(), &h.expected);
    }
}
struct Height(f64);
impl Ground for Height {
    fn height(&self, _: f64, _: f64) -> f64 {
        self.0
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Fault {
    prepare: Option<Error>,
    at: Option<(usize, Error)>,
    calls: usize,
    prepares: usize,
}
impl Blocked for Fault {
    fn prepare(&mut self, _: Bounds) -> Result<(), Error> {
        self.prepares += 1;
        self.prepare.map_or(Ok(()), Err)
    }
    fn at(&mut self, _: f64, _: f64) -> Result<bool, Error> {
        self.calls += 1;
        if let Some((n, e)) = self.at
            && self.calls == n
        {
            Err(e)
        } else {
            Ok(false)
        }
    }
}
fn foot() -> Foot {
    Foot {
        x: 0.,
        y: 0.,
        h: 0.,
    }
}
fn foot_options() -> FootOptions {
    FootOptions {
        base: 1.75,
        yaw: 0.,
        pitch: 0.,
    }
}
fn car() -> Followed {
    Followed {
        key: FollowKey::new(1, 1).unwrap(),
        x: 0.,
        y: 0.,
        h: 0.,
        vx: 0.,
        vy: 0.,
    }
}
fn chase_options() -> ChaseOptions {
    ChaseOptions {
        ground: 0.,
        len: 3.9,
        tall: 1.45,
        car: true,
        tram: false,
        forward_speed: 0.,
        slide: true,
        yaw: 0.,
        pitch: 0.,
    }
}
#[test]
fn incomplete_world_or_required_rendered_pose_never_mutates_camera_and_absence_is_explicit() {
    let mut camera = FollowCamera::default();
    let before = serde_json::to_value(camera.snapshot()).unwrap();
    let mut p = Fault {
        prepare: None,
        at: None,
        calls: 0,
        prepares: 0,
    };
    assert!(matches!(
        camera.foot(
            1. / 60.,
            foot(),
            foot_options(),
            None,
            Collision::Prepared(&mut p),
            0
        ),
        Err(Error::Limit)
    ));
    assert_eq!((p.prepares, p.calls), (0, 0));
    assert_eq!(serde_json::to_value(camera.snapshot()).unwrap(), before);
    for error in [Error::Unready, Error::Invalid, Error::Limit] {
        let mut p = Fault {
            prepare: None,
            at: Some((3, error)),
            calls: 0,
            prepares: 0,
        };
        assert!(
            matches!(camera.foot(1./60.,foot(),foot_options(),None,Collision::Prepared(&mut p),128),Err(e)if e==error)
        );
        assert_eq!(p.calls, 3);
        assert_eq!(serde_json::to_value(camera.snapshot()).unwrap(), before);
    }
    let mut p = Fault {
        prepare: Some(Error::Unready),
        at: None,
        calls: 0,
        prepares: 0,
    };
    assert!(matches!(
        camera.chase(
            1. / 60.,
            car(),
            chase_options(),
            None,
            Collision::Prepared(&mut p),
            128
        ),
        Err(Error::Unready)
    ));
    assert_eq!(p.calls, 0);
    assert_eq!(serde_json::to_value(camera.snapshot()).unwrap(), before);
    camera
        .foot(0., foot(), foot_options(), None, Collision::Absent, 0)
        .unwrap();
    let before = serde_json::to_value(camera.snapshot()).unwrap();
    assert!(matches!(
        camera.chase(1. / 60., car(), chase_options(), None, Collision::Absent, 0),
        Err(Error::Unready)
    ));
    assert_eq!(serde_json::to_value(camera.snapshot()).unwrap(), before);
    camera.rest();
    camera
        .chase(0., car(), chase_options(), None, Collision::Absent, 0)
        .unwrap();
    let before = serde_json::to_value(camera.snapshot()).unwrap();
    assert!(matches!(
        camera.chase(f64::NAN, car(), chase_options(), None, Collision::Absent, 0),
        Err(Error::Invalid)
    ));
    assert_eq!(serde_json::to_value(camera.snapshot()).unwrap(), before);
    let c = Car::new(0., 0., 0.);
    assert!(matches!(
        host::car(
            &c,
            FollowKey::new(1, 1).unwrap(),
            Floor::Ground(None),
            false,
            0.,
            0.
        ),
        Err(Error::Unready)
    ));
    assert!(FollowKey::new(0, 1).is_none());
    assert!(FollowKey::new(1, 0).is_none());
}
struct Count {
    prepares: usize,
    queries: usize,
}
impl Blocked for Count {
    fn prepare(&mut self, _: Bounds) -> Result<(), Error> {
        self.prepares += 1;
        Ok(())
    }
    fn at(&mut self, _: f64, _: f64) -> Result<bool, Error> {
        self.queries += 1;
        Ok(false)
    }
}
#[test]
fn prepared_follow_and_main_composition_allocate_nothing_per_frame() {
    let mut foot_camera = FollowCamera::default();
    let mut chase_camera = FollowCamera::default();
    let mut memory = Recentring::default();
    let mut eyes = Eyes {
        yaw: 60.,
        pitch: 20.,
        still: Some(1.),
    };
    let mut blocker = Count {
        prepares: 0,
        queries: 0,
    };
    let mut car = Car::new(0., 0., 0.);
    let walker = Walker::default();
    let support = Support::default();
    let key = FollowKey::new(1, 1).unwrap();
    foot_camera
        .foot(
            1. / 60.,
            foot(),
            foot_options(),
            None,
            Collision::Prepared(&mut blocker),
            128,
        )
        .unwrap();
    chase_camera
        .chase(
            1. / 60.,
            self::car(),
            chase_options(),
            None,
            Collision::Prepared(&mut blocker),
            128,
        )
        .unwrap();
    blocker.prepares = 0;
    blocker.queries = 0;
    ALLOCS.with(|n| n.set(0));
    TRACK.with(|t| t.set(true));
    for i in 0..1000 {
        car.x = i as f64 * 0.01;
        let chase = host::car(&car, key, Floor::Ground(Some(0.)), false, 0., 0.).unwrap();
        memory
            .update(
                &mut chase_camera,
                &mut eyes,
                LookInput {
                    dt: 1. / 60.,
                    carried: Some(chase.actor),
                    vehicle: true,
                    headset: false,
                },
            )
            .unwrap();
        let foot = host::foot(&walker, &support, None, Floor::Ground(Some(0.)), 0., 0.).unwrap();
        std::hint::black_box(
            foot_camera
                .foot(
                    1. / 60.,
                    foot.actor,
                    foot.options,
                    None,
                    Collision::Prepared(&mut blocker),
                    128,
                )
                .unwrap(),
        );
        std::hint::black_box(
            chase_camera
                .chase(
                    1. / 60.,
                    chase.actor,
                    chase.options,
                    None,
                    Collision::Prepared(&mut blocker),
                    128,
                )
                .unwrap(),
        );
    }
    TRACK.with(|t| t.set(false));
    let allocations = ALLOCS.with(Cell::get);
    assert_eq!(allocations, 0);
    assert_eq!(blocker.prepares, 2000);
    assert_eq!(blocker.queries, 45000);
}
