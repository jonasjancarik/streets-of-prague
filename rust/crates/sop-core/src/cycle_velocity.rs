//! One source Car.update TwoWheel velocity phase, shared by source movement and
//! the explicitly NativeKnown integrator. This never integrates position, creates
//! Physics, places a rider or claims collision/asset readiness.
use super::{
    Car, Chassis, Controls,
    motion::{self, MotionError},
};
use crate::two_wheel;

#[derive(Clone, Copy)]
pub struct Input {
    pub controls: Controls,
    /// Source cap-adjusted throttle, computed before choosing handling.
    pub thrust: f64,
    pub road: f64,
    pub slope: f64,
    pub dt: f64,
    pub tuning: two_wheel::Tuning,
    pub limits: motion::Limits,
}
pub type Height<'a> = dyn FnMut(&Car, f64, f64) -> Result<f64, MotionError> + 'a;

pub fn advance(
    car: &mut Car,
    input: Input,
    mut height: Option<&mut Height<'_>>,
) -> Result<Option<two_wheel::Fall>, MotionError> {
    let Chassis::TwoWheel(kind, old) = &car.chassis else {
        return Err(MotionError::Invalid);
    };
    let kind = *kind;
    let mut state = *old;
    let p = two_wheel::profile(kind);
    let (mut h, mut w, mut vx, mut vy, mut braking, mut sf, mut sb) = (
        car.h,
        car.w,
        car.vx,
        car.vy,
        car.braking,
        car.skid_front,
        car.skid_back,
    );
    let has_height = height.is_some();
    let mut height_error = None;
    let mut sample = |x, y| match height.as_mut().expect("actual optional callback")(&*car, x, y) {
        Ok(z) => z,
        Err(e) => {
            height_error = Some(e);
            f64::NAN
        }
    };
    let fall = state
        .wheels
        .get_or_insert_default()
        .step(
            p,
            two_wheel::Rider {
                x: car.x,
                y: car.y,
                h: &mut h,
                w: &mut w,
                vx: &mut vx,
                vy: &mut vy,
                braking: &mut braking,
                skid_front: &mut sf,
                skid_back: &mut sb,
                lean: &mut state.lean,
                pedaling: &mut state.pedaling,
            },
            two_wheel::Inputs {
                controls: input.controls,
                thrust: input.thrust,
                road: input.road,
                slope: input.slope,
                dt: input.dt,
                tuning: input.tuning,
            },
            if has_height { Some(&mut sample) } else { None },
        )
        .map_err(|_| MotionError::Controller)?;
    if let Some(error) = height_error {
        return Err(error);
    }
    if let Some(fall) = fall {
        state.fell = Some(fall);
        state.tipped = Some(if state.lean >= 0. { 1 } else { -1 });
        let keep = if fall == two_wheel::Fall::Over {
            0.2
        } else {
            0.8
        };
        vx *= keep;
        vy *= keep;
    }
    motion::substeps(vx, vy, input.dt, input.limits)?;
    car.h = h;
    car.w = w;
    car.vx = vx;
    car.vy = vy;
    car.braking = braking;
    car.skid_front = sf;
    car.skid_back = sb;
    car.chassis = Chassis::TwoWheel(kind, state);
    Ok(fall)
}
