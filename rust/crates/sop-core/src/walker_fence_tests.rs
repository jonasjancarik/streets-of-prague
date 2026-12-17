use super::*;
use crate::network::NetworkError;

#[derive(Default)]
struct Street {
    hedge: bool,
    wall: bool,
    missing: bool,
}
impl Ground for Street {
    fn solid(&self, x: f64, _: f64) -> bool {
        (x - 1.).abs() < 0.25
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn walker_cell_at(&self, x: f64, _: f64, _: i32, _: f64) -> u8 {
        if self.wall && x > 0.95 { 255 } else { 0 }
    }
    fn crowd_fence(
        &self,
        x: f64,
        _: f64,
        r: f64,
        up: f64,
        _: &dyn Fn(i32, i32) -> bool,
    ) -> Result<bool, NetworkError> {
        if self.missing {
            return Err(NetworkError::Invalid("pending fence"));
        }
        Ok(if self.hedge {
            (1. - x).abs() < r + 0.4
        } else {
            up + 0.6 < 1. && (1. - x).abs() < r
        })
    }
}
fn step(w: &mut Walker, s: &mut Support, world: &Street, jump: bool) -> Result<(), Waiting> {
    let collision = s.clone();
    let g = collision.view(world);
    w.try_update_swept(
        1. / 60.,
        Controls {
            throttle: 1.,
            jump,
            ..Default::default()
        },
        s,
        world,
        |x, y| g.walker_stencil(x, y),
        MotionOptions {
            figure_size: 1.,
            allow_deploy: false,
        },
    )?;
    Ok(())
}
#[test]
fn normal_ticks_stop_jump_escape_and_keep_overlapping_wall() {
    let walk = |world: Street, jump: bool, start: f64| {
        let mut s = Support::default();
        let mut w = Walker {
            x: start,
            ..Default::default()
        };
        s.track(&world, w.x, w.y);
        for i in 0..60 {
            step(&mut w, &mut s, &world, jump && i == 7).unwrap();
        }
        w.x
    };
    let stopped = walk(Street::default(), false, 0.);
    assert!((0.79..=0.85).contains(&stopped), "{stopped}");
    assert!(walk(Street::default(), true, 0.) > 2.);
    assert!(
        walk(
            Street {
                hedge: true,
                ..Default::default()
            },
            true,
            0.
        ) <= 0.45
    );
    assert!(
        walk(
            Street {
                wall: true,
                ..Default::default()
            },
            true,
            0.
        ) <= 0.65
    );
    assert!(walk(Street::default(), false, 1.) > 2.);
}
#[test]
fn missing_section_rolls_back_motion_and_support() {
    let world = Street {
        missing: true,
        ..Default::default()
    };
    let mut w = Walker::default();
    let mut s = Support::default();
    let prior = (w.x, w.speed, w.animation.t, s.level, s.height);
    assert!(step(&mut w, &mut s, &world, true).is_err());
    assert_eq!((w.x, w.speed, w.animation.t, s.level, s.height), prior);
}
#[test]
fn exact_perch_roof_and_jump_clearance() {
    let mut w = Walker::default();
    let street = Street::default();
    assert!(w.fence_blocked(&street, false, 1., 0.).unwrap());
    assert!(!w.fence_blocked(&street, true, 1., 0.).unwrap());
    w.perch = 0.3;
    assert!(!w.fence_blocked(&street, false, 1., 0.).unwrap());
    w.perch = 0.299;
    w.z = 0.4;
    assert!(!w.fence_blocked(&street, false, 1., 0.).unwrap());
    assert!(
        w.fence_blocked(
            &Street {
                hedge: true,
                ..Default::default()
            },
            false,
            1.,
            0.
        )
        .unwrap()
    );
}

#[test]
fn streamed_step_only_allows_a_clear_forward_exit() {
    struct Steps { wall:bool, next:bool }
    impl Ground for Steps {
        fn solid(&self,x:f64,_:f64)->bool{self.wall && x>=0.39}
        fn height(&self,_:f64,_:f64)->f64{0.}
        fn doorstep_at(&self,x:f64,_:f64)->bool{x<0.15 || (self.next && (0.25..0.35).contains(&x))}
    }
    let walker=Walker{vx:1.,..Default::default()};
    let exit=|wall,next|walker.leave_step_overlap(&Steps{wall,next},&|x,_|x<0.45).unwrap();
    assert_eq!(exit(false,false),Some([0.45,0.]));
    assert_eq!(exit(true,false),None);
    assert_eq!(exit(false,true),None);
}
