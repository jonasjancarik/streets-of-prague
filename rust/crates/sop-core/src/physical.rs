//! Source PhysicalHandling: four sprung wheels, six degrees of freedom, 240 Hz.
//! Ordinary profiles, source contact, wheel bends and prepared rim queries.
use crate::{
    driving::{Car, Controls},
    play::Ground,
    vehicle::{Axles, Drive, PhysicalSpec},
};
use glam::{DMat3, DQuat, DVec3 as V};
#[path = "physical_rims.rs"]
mod rims;
#[path = "physical_perimeter.rs"]
mod perimeter;
use perimeter::Perimeter;
use rims::Queries;
pub use rims::{LiveRimInput, LiveRims, Rim, RimError, RimFault, RimInput, RimLimits, Rims};
#[path = "physical_handoff.rs"]
mod handoff;
pub use handoff::{Handoff, HandoffError};
const G: f64 = 9.81;
/// Actual hardest source body/ground contact, before lift and integration.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Landing {
    pub speed: f64,
    pub x: f64,
    pub y: f64,
}
pub const FRONT: f64 = 1.15;
pub const REAR: f64 = -1.27;
pub const TRACK: f64 = 1.46;
pub const RADIUS: f64 = 0.31;
#[derive(Clone, Debug, Default)]
struct Wheel {
    ax: f64,
    ay: f64,
    front: bool,
    x: f64,
    rate: f64,
    contact: bool,
    load: f64,
    at: V,
    ground: f64,
    slide: f64,
    toe: f64,
    grip: f64,
    scrub: f64,
}
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    k: f64,
    bump: f64,
    rebound: f64,
    arb: f64,
    travel: f64,
    droop: f64,
}
#[derive(Clone, Debug)]
pub struct Physics {
    class: crate::vehicle::FourWheelClass,
    mass: f64,
    spec: PhysicalSpec,
    axles: Axles,
    grip: f64,
    slip_peak: [f64; 2],
    p: V,
    v: V,
    q: DQuat,
    omega: V,
    r: DMat3,
    cg: V,
    reference_up: f64,
    inertia: V,
    wheels: [Wheel; 4],
    springs: [Spring; 2],
    statics: [f64; 4],
    hull: Vec<V>,
    around: Perimeter,
    steer: f64,
    pedal: f64,
    rear_lock: f64,
    gear: f64,
    reverse_wait: f64,
    wrote: [f64; 6],
    lit: bool,
    bent_by: Option<u64>,
    still: f64,
    fatal_rim: Option<RimFault>,
}
fn sign(x: f64) -> f64 {
    if x == 0. { 0. } else { x.signum() }
}
fn matrix(q: DQuat) -> DMat3 {
    let (w, x, y, z) = (q.w, q.x, q.y, q.z);
    DMat3::from_cols(
        V::new(
            1. - 2. * (y * y + z * z),
            2. * (x * y + w * z),
            2. * (x * z - w * y),
        ),
        V::new(
            2. * (x * y - w * z),
            1. - 2. * (x * x + z * z),
            2. * (y * z + w * x),
        ),
        V::new(
            2. * (x * z + w * y),
            2. * (y * z - w * x),
            1. - 2. * (x * x + y * y),
        ),
    )
}
fn rotation(axis: V, angle: f64) -> DQuat {
    let s = (angle / 2.).sin();
    DQuat::from_xyzw(axis.x * s, axis.y * s, axis.z * s, (angle / 2.).cos())
}
fn mul(a: DQuat, b: DQuat) -> DQuat {
    DQuat::from_xyzw(
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    )
}
fn normalise(q: DQuat) -> DQuat {
    let values = [q.w.abs(), q.x.abs(), q.y.abs(), q.z.abs()];
    let max = values.into_iter().fold(0., f64::max);
    let n = if max == 0. {
        1.
    } else {
        let (mut sum, mut correction) = (0., 0.);
        for v in values {
            let v = v / max;
            let term = v * v - correction;
            let next = sum + term;
            correction = (next - sum) - term;
            sum = next;
        }
        sum.sqrt() * max
    };
    DQuat::from_xyzw(q.x / n, q.y / n, q.z / n, q.w / n)
}
fn length(v: V) -> f64 {
    crate::damage::length3(v.x, v.y, v.z)
}
fn velocity_at(v: V, o: V, r: V) -> V {
    V::new(
        v.x + o.y * r.z - o.z * r.y,
        v.y + o.z * r.x - o.x * r.z,
        v.z + o.x * r.y - o.y * r.x,
    )
}
impl Physics {
    #[cfg(test)]
    pub(crate) fn reference_tilt(&mut self, angle: f64, still: f64) {
        self.q = rotation(V::X, angle);
        self.still = still;
    }
    pub fn fatal_rim(&self) -> Option<RimFault> {
        self.fatal_rim
    }
    pub fn low_at(&self, x: f64, y: f64) -> f64 {
        let mut low = f64::INFINITY;
        for p in self.around.points() {
            let at = self.point(p);
            if (at.x - x).abs() < 0.45 && (at.y - y).abs() < 0.45 {
                low = low.min(at.z);
            }
        }
        low
    }
    fn each_hull_point(shape:crate::vehicle::Dimensions,cabin:Option<[f64;2]>,mut visit:impl FnMut(V)) {
        let l = shape.length / 2.;
        let w = shape.width / 2.;
        let floor = (shape.height * 0.12).clamp(0.15, 0.26);
        let boxy = shape.height > 1.9;
        let top = w * if boxy { 0.96 } else { 0.86 };
        let shoulder = shape.height * if boxy { 0.85 } else { 0.6 };
        let cabin=cabin.unwrap_or([-l*0.6,l*0.5]);
        let roof_back = if boxy { -l + 0.15 } else { cabin[0] + 0.2 };
        let roof_front = if boxy {
            (cabin[1] - 0.2).max(l - 1.1)
        } else {
            cabin[1] - 0.25
        };
        for y in [w, -w] {
            for x in [l - 0.35, 0., 0.35 - l] {
                visit(V::new(x, y, floor));
            }
        }
        for y in [w - 0.2, 0.2 - w] {
            for x in [l, -l] {
                visit(V::new(x * 0.99, y, floor + 0.2));
            }
        }
        for y in [w, -w] {
            for x in [l - 0.2, 0., 0.2 - l] {
                visit(V::new(x, y, shoulder));
            }
        }
        for y in [top, -top] {
            for x in [roof_front, roof_back] {
                visit(V::new(x, y, shape.height));
            }
        }
    }
    /// Source hull sampled from the host's readback, without constructing
    /// another mover or advancing any physical state.
    pub fn external_clearance(car:&Car, g:&impl Ground)->Option<f64>{
        car.external_motion?;
        let spec=&car.four_wheel()?.physical_spec;
        let [a,b,c]=car.axes.map(V::from_array);
        let mut low=f64::INFINITY;
        let mut known=true;
        Self::each_hull_point(car.dimensions(),spec.cabin,|p|{
            let at=V::from_array(car.origin)+a*p.x+b*p.y+c*p.z;
            if !g.ready(at.x,at.y){known=false;return;}
            let delta=at.z-g.height(at.x,at.y);
            known&=delta.is_finite();
            low=low.min(delta);
        });
        known.then_some(low.max(0.))
    }
    pub fn clearance(&self, g: &impl Ground) -> f64 {
        let mut low = f64::INFINITY;
        for p in &self.hull {
            let at = self.point(*p);
            let d = at.z - g.height(at.x, at.y);
            if d.is_nan() {
                return f64::NAN;
            }
            low = low.min(d);
        }
        low.max(0.)
    }
    /// Conservative callback-count preflight, not a world-residency footprint.
    pub fn rim_query_bound(d: crate::vehicle::Dimensions, dt: f64) -> Result<usize, RimError> {
        if ![d.length, d.width, dt].into_iter().all(f64::is_finite)
            || d.length <= 0.
            || d.width <= 0.
            || dt < 0.
        {
            return Err(RimError::Invalid);
        }
        let around = Perimeter::sample_count(d)? as f64;
        let near = ((d.length + 3.) / 0.5).ceil() + 1.;
        let across = ((d.width + 3.) / 0.5).ceil() + 1.;
        let n = (dt * 240. - 1e-9).ceil().max(1.);
        let total = near * across + n * (4. + around + 20.);
        if !total.is_finite() || total >= usize::MAX as f64 {
            return Err(RimError::Limit);
        }
        Ok(total.ceil() as usize)
    }
    pub fn up(&self) -> f64 {
        self.r.z_axis.z
    }
    pub fn tipped(&self) -> bool {
        self.up() < 0.5
    }
    pub fn tumbling(&self) -> bool {
        self.tipped() && self.still < 0.2
    }
    pub fn planted(&self) -> bool {
        self.up() > 0.9 && self.wheels.iter().all(|w| w.contact)
    }
    pub fn roll_angle(&self) -> f64 {
        self.r.y_axis.z.atan2(self.r.z_axis.z)
    }
    pub fn speed(&self) -> f64 {
        crate::damage::length3(self.v.x, self.v.y, self.v.z)
    }
    pub fn spin(&self) -> f64 {
        crate::damage::length3(self.omega.x, self.omega.y, self.omega.z)
    }
    pub fn still(&self) -> f64 {
        self.still
    }
    pub fn any_contact(&self) -> bool {
        self.wheels.iter().any(|w| w.contact)
    }
    pub fn contacts(&self) -> [bool; 4] {
        std::array::from_fn(|i| self.wheels[i].contact)
    }
    pub fn bent_by(&self) -> Option<u64> {
        self.bent_by
    }
    pub fn wheel_damage(&self) -> [[f64; 3]; 4] {
        std::array::from_fn(|i| {
            let w = &self.wheels[i];
            [w.toe, w.grip, w.scrub]
        })
    }
    pub fn bend(
        &mut self,
        shifts: [[f64; 3]; 4],
        version: u64,
    ) -> Result<(), crate::damage::DamageError> {
        if !shifts.into_iter().flatten().all(f64::is_finite) {
            return Err(crate::damage::DamageError::Invalid);
        }
        for (w, [sx, sy, sz]) in self.wheels.iter_mut().zip(shifts) {
            let bend=crate::damage::WheelDamage::from_shift([sx,sy,sz],w.ay,self.axles.track)?;
            w.toe=bend.toe;w.grip=bend.grip;w.scrub=bend.scrub;
        }
        self.bent_by = Some(version);
        Ok(())
    }
    pub fn new(car: &mut Car, g: &impl Ground) -> Result<Self, crate::driving::RequiresFourWheel> {
        let mut this=Self::unplaced(car)?;
        this.place(car,g);
        Ok(this)
    }
    fn unplaced(car:&Car)->Result<Self,crate::driving::RequiresFourWheel>{
        let chassis = car.four_wheel().ok_or(crate::driving::RequiresFourWheel)?;
        let spec = chassis.physical_spec;
        let axles = chassis.axles;
        let shape = car.dimensions();
        let m = spec.mass;
        let tall = ((spec.height - 1.45) / 0.85).clamp(0., 1.);
        let hcg = shape.height * (0.36 + 0.06 * tall);
        let front_share = match spec.drive {
            Drive::Rwd => 0.51,
            Drive::Awd => 0.55,
            Drive::Fwd => 0.6,
        };
        let cg = V::new(
            axles.rear + front_share * (axles.front - axles.rear),
            0.,
            hcg,
        );
        let inertia = V::new(
            0.8 * m * (shape.width * shape.width + shape.height * shape.height) / 12.,
            0.85 * m * (shape.length * shape.length + shape.height * shape.height) / 12.,
            0.9 * m * (shape.length * shape.length + shape.width * shape.width) / 12.,
        );
        let statics = [
            m * G * front_share / 2.,
            m * G * front_share / 2.,
            m * G * (1. - front_share) / 2.,
            m * G * (1. - front_share) / 2.,
        ];
        let k = [
            statics[0] / G * (2. * std::f64::consts::PI * (1.35 + 0.3 * tall)).powi(2),
            statics[2] / G * (2. * std::f64::consts::PI * (1.5 + 0.35 * tall)).powi(2),
        ];
        let bars = (m * G * hcg * (1. + 1. / (0.085 + 0.045 * tall))
            - (k[0] + k[1]) * axles.track * axles.track / 2.)
            .max(0.);
        let springs = std::array::from_fn(|i| {
            let critical = 2. * (k[i] * statics[i * 2] / G).sqrt();
            Spring {
                k: k[i],
                bump: 0.28 * critical,
                rebound: 0.5 * critical,
                arb: bars * (if i == 0 { 0.6 } else { 0.4 }) / (axles.track * axles.track),
                travel: 0.08 + 0.04 * tall,
                droop: 0.12 + 0.05 * tall,
            }
        });
        let wheels = std::array::from_fn(|i| Wheel {
            grip: 1.,
            ax: if i < 2 { axles.front } else { axles.rear },
            ay: if i % 2 == 0 {
                axles.track / 2.
            } else {
                -axles.track / 2.
            },
            front: i < 2,
            contact: true,
            ..Default::default()
        });
        let mut hull=Vec::with_capacity(20);
        Self::each_hull_point(shape,spec.cabin,|point|hull.push(point));
        let around = Perimeter::new(shape).map_err(|_| crate::driving::RequiresFourWheel)?;
        let this = Self {
            mass: m,
            class: chassis.class,
            spec,
            axles,
            grip: (1.02 * spec.grip / 8.5).clamp(0.85, 1.1),
            slip_peak: [
                ((8.5 + 2. * tall) * std::f64::consts::PI / 180.).tan(),
                ((6. + 1.5 * tall) * std::f64::consts::PI / 180.).tan(),
            ],
            p: V::ZERO,
            v: V::ZERO,
            q: DQuat::IDENTITY,
            omega: V::ZERO,
            r: DMat3::IDENTITY,
            cg,
            reference_up: cg.z,
            inertia,
            wheels,
            springs,
            statics,
            hull,
            around,
            steer: 0.,
            pedal: 0.,
            rear_lock: 0.,
            gear: if car.forward() < -0.25 { -1. } else { 1. },
            reverse_wait: 0.,
            wrote: [0.; 6],
            lit: false,
            bent_by: None,
            still: 0.,
            fatal_rim: None,
        };
        Ok(this)
    }
    fn point(&self, p: V) -> V {
        let p = p - self.cg;
        // Source adds the origin before each transformed component. Grouping
        // the matrix-vector sum first can change a rim cell at an exact edge.
        self.p + self.r.x_axis * p.x + self.r.y_axis * p.y + self.r.z_axis * p.z
    }
    fn place(&mut self, car: &mut Car, g: &impl Ground) {
        let Axles {
            front, rear, track, ..
        } = self.axles;
        let (c, s) = (car.h.cos(), car.h.sin());
        let at = |a: f64, l: f64| g.height(car.x + c * a - s * l, car.y + s * a + c * l);
        let (fl, fr, rl, rr) = (
            at(front, track / 2.),
            at(front, -track / 2.),
            at(rear, track / 2.),
            at(rear, -track / 2.),
        );
        let pitch = ((fl + fr - rl - rr) / 2.).atan2(front - rear);
        let roll = ((fl + rl - fr - rr) / 2.).atan2(track);
        let zmid = (fl + fr + rl + rr) / 4. - (front + rear) / 2. * pitch.tan();
        self.q = mul(
            rotation(V::Z, car.h),
            mul(rotation(V::Y, -pitch), rotation(V::X, roll)),
        );
        self.r = matrix(self.q);
        self.p = V::new(
            car.x + self.r.x_axis.x * self.cg.x,
            car.y + self.r.x_axis.y * self.cg.x,
            zmid + self.r.z_axis.z * self.cg.z + self.r.x_axis.z * self.cg.x,
        );
        if self.reference_up!=self.cg.z{
            self.p.x+=self.r.z_axis.x*(self.cg.z-self.reference_up);
            self.p.y+=self.r.z_axis.y*(self.cg.z-self.reference_up);
        }
        self.v = V::new(car.vx, car.vy, 0.);
        self.omega = V::new(0., 0., car.w);
        for wheel in &mut self.wheels {
            wheel.x = 0.;
            wheel.rate = 0.;
            wheel.contact = true;
        }
        self.publish(car, 0., car.x, car.y);
    }
    fn centre(&self) -> V {
        if self.reference_up==self.cg.z{self.p-self.r.x_axis*self.cg.x}
        else{self.p-self.r*self.cg+self.r.z_axis*self.reference_up}
    }
    fn angular(&self, t: V) -> V {
        self.r * ((self.r.transpose() * t) / self.inertia)
    }
    fn impulse(&mut self, j: V, r: V) {
        self.v += j / self.mass;
        self.omega += self.angular(r.cross(j));
    }
    fn give(&self, n: V, r: V) -> f64 {
        let d = self.angular(r.cross(n));
        1. / self.mass
            + n.x * (d.y * r.z - d.z * r.y)
            + n.y * (d.z * r.x - d.x * r.z)
            + n.z * (d.x * r.y - d.y * r.x)
    }
    fn touch(&mut self, r: V, n: V, bounce: f64, mu: f64) -> f64 {
        let velocity = velocity_at(self.v, self.omega, r);
        let vn = velocity.dot(n);
        if vn >= 0. {
            return 0.;
        }
        let jn = -(1. + bounce) * vn / self.give(n, r);
        self.impulse(n * jn, r);
        let tangent = velocity - n * vn;
        let t = length(tangent);
        if mu > 0. && t > 1e-6 {
            let u = tangent / t;
            let jt = (t / self.give(u, r)).min(mu * jn);
            self.impulse(-u * jt, r);
        }
        -vn
    }
    fn absorb(&mut self, car: &mut Car, g: &impl Ground) {
        if let Some(s)=self.absorbed_motion(car){self.p=s.p;self.v=s.v;self.q=s.q;self.omega=s.omega;self.r=s.r;}
        else{self.place(car,g);}
    }
    fn publish(&mut self, car: &mut Car, dt: f64, x0: f64, y0: f64) {
        self.r = matrix(self.q);
        let centre = self.centre();
        let f = self.r.x_axis;
        if crate::interaction::distance(f.x, f.y) > 0.15 {
            car.h = f.y.atan2(f.x);
        }
        if dt > 0. {
            car.x = x0;
            car.y = y0;
            car.vx = (centre.x - x0) / dt;
            car.vy = (centre.y - y0) / dt;
        } else {
            car.x = centre.x;
            car.y = centre.y;
            let at = if self.reference_up == self.cg.z { -f * self.cg.x } else { centre - self.p };
            let v = velocity_at(self.v, self.omega, at);
            car.vx = v.x;
            car.vy = v.y;
        }
        car.w = self.omega.z;
        self.wrote = [centre.x, centre.y, car.h, car.vx, car.vy, car.w];
        car.origin = (self.p - self.r * self.cg).to_array();
        car.axes = [
            self.r.x_axis.to_array(),
            self.r.y_axis.to_array(),
            self.r.z_axis.to_array(),
        ];
        car.steer = self.steer;
        car.roll = self.r.z_axis.y.atan2(self.r.z_axis.z);
        car.pitch = f.z.atan2(crate::interaction::distance(f.x, f.y));
        car.travel = std::array::from_fn(|i| {
            self.wheels[i]
                .x
                .clamp(-self.springs[i / 2].droop, self.springs[i / 2].travel)
        });
    }
    pub fn advance(&mut self, car: &mut Car, ctl: Controls, dt: f64, g: &impl Ground) -> f64 {
        self.advance_on(car, ctl, dt, g, 1.)
    }
    pub fn advance_on(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
    ) -> f64 {
        self.advance_contact_on(car, ctl, dt, g, road)
            .map_or(0., |l| l.speed)
    }
    pub fn advance_contact(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
    ) -> Option<Landing> {
        self.advance_contact_on(car, ctl, dt, g, 1.)
    }
    /// Legacy no-rim wrapper. Requires a valid, non-poisoned instance and inputs.
    pub fn advance_contact_on(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
    ) -> Option<Landing> {
        self.advance_contact_rims_on(
            car,
            ctl,
            dt,
            g,
            road,
            RimInput {
                callback: None,
                limits: RimLimits::default(),
            },
        )
        .expect("valid no-rim Physics cannot fail; poisoned instances require explicit replacement")
    }
    /// A prepared callback must stay ready for the complete moving probe footprint.
    /// Budget rejection precedes mutation. A callback failure is fatal: state may
    /// be partially advanced and must not be retried or silently reconstructed.
    pub fn advance_contact_rims_on(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
        rims: RimInput<'_, '_>,
    ) -> Result<Option<Landing>, RimError> {
        match rims.callback {
            Some(callback) => {
                let mut live = |_: &Car, x, y| callback(x, y);
                self.advance_contact_live_rims_on(
                    car,
                    ctl,
                    dt,
                    g,
                    road,
                    LiveRimInput {
                        callback: Some(&mut live),
                        limits: rims.limits,
                    },
                )
            }
            None => self.advance_contact_live_rims_on(
                car,
                ctl,
                dt,
                g,
                road,
                LiveRimInput {
                    callback: None,
                    limits: rims.limits,
                },
            ),
        }
    }
    pub fn advance_contact_live_rims_on(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
        rims: LiveRimInput<'_, '_>,
    ) -> Result<Option<Landing>, RimError> {
        if let Some(cause) = self.fatal_rim {
            return Err(RimError::Fatal(cause));
        }
        if rims.callback.is_some()
            && Self::rim_query_bound(car.dimensions(), dt)? > rims.limits.queries
        {
            return Err(RimError::Limit);
        }
        let mut queries = rims.callback.map(|callback| Queries {
            callback,
            remaining: rims.limits.queries,
        });
        let result = self.advance_rims(car, ctl, dt, g, road, queries.as_mut());
        if let Err(error) = result {
            let cause = error.fault();
            self.fatal_rim = Some(cause);
            return Err(RimError::Fatal(cause));
        }
        result
    }
    fn advance_rims(
        &mut self,
        car: &mut Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
        mut queries: Option<&mut Queries<'_, '_>>,
    ) -> Result<Option<Landing>, RimError> {
        self.absorb(car, g);
        let (x0, y0) = (car.x, car.y);
        let mut near = false;
        if let Some(q) = queries.as_mut() {
            let (c, s) = (car.h.cos(), car.h.sin());
            let d = car.dimensions();
            let (l, w) = (d.length / 2. + 1.5, d.width / 2. + 1.5);
            let mut a = -l;
            while a <= l && !near {
                let mut b = -w;
                while b <= w && !near {
                    near = q.at(car, car.x + c * a - s * b, car.y + s * a + c * b)? != Rim::Clear;
                    b += 0.5;
                }
                a += 0.5;
            }
        }
        let steps = (dt * 240. - 1e-9).ceil().max(1.) as u32;
        let mut landing: Option<Landing> = None;
        for _ in 0..steps {
            if let Some(contact) = self.step(
                car,
                ctl,
                dt / steps as f64,
                g,
                road,
                if near { queries.as_deref_mut() } else { None },
            )? && landing.is_none_or(|old| contact.speed > old.speed)
            {
                landing = Some(contact);
            }
        }
        self.publish(car, dt, x0, y0);
        car.braking = self.lit;
        car.skid_front = self.wheels[0].slide.max(self.wheels[1].slide);
        car.skid_back = self.wheels[2].slide.max(self.wheels[3].slide);
        self.still = if self.tipped() && self.speed() < 0.35 && self.spin() < 0.35 {
            self.still + dt
        } else {
            0.
        };
        Ok(landing)
    }
    fn step(
        &mut self,
        car: &Car,
        ctl: Controls,
        dt: f64,
        g: &impl Ground,
        road: f64,
        mut queries: Option<&mut Queries<'_, '_>>,
    ) -> Result<Option<Landing>, RimError> {
        let spec = self.spec;
        self.r = matrix(self.q);
        let r = self.r;
        let upz = r.z_axis.z;
        let fl = {
            let l = crate::interaction::distance(r.x_axis.x, r.x_axis.y);
            if l == 0. { 1. } else { l }
        };
        let (fx, fy) = (r.x_axis.x / fl, r.x_axis.y / fl);
        let forward = self.v.x * fx + self.v.y * fy;
        let speed = forward.abs();
        let wb = self.axles.front - self.axles.rear;
        let lateral = -self.v.x * fy + self.v.y * fx;
        self.steer = steering_step(spec, wb, [forward, lateral], ctl.steer, self.steer, dt);
        let lateral_grip = cornering_grip(self.class, speed);
        let input = ctl.throttle.clamp(-1., 1.);
        let direction = sign(input);
        if direction != 0. && direction != self.gear && speed < 0.25 && !ctl.handbrake {
            self.reverse_wait += dt;
            if self.reverse_wait >= 0.2 {
                self.gear = direction;
                self.pedal = 0.;
            }
        } else {
            self.reverse_wait = 0.;
        }
        let foot_brake = if direction != 0. && (direction != self.gear || input * forward < -0.25) {
            input.abs()
        } else {
            0.
        };
        let over_limit = ctl.cap.map_or(0., |cap| (forward - cap).max(0.));
        let gas = if foot_brake > 0. {
            0.
        } else {
            input
                * if input > 0. {
                    ctl.cap
                        .map_or(1., |cap| ((cap - forward) / 2.).clamp(0., 1.))
                } else {
                    1.
                }
        };
        self.pedal += (gas - self.pedal) * (1. - (-(if gas != 0. { 9. } else { 22. }) * dt).exp());
        let reverse = self.gear < 0.;
        let vmax = if reverse {
            (spec.vmax * spec.reverse).min(10.)
        } else {
            spec.vmax
        };
        let pull = (if foot_brake > 0. { 0. } else { self.pedal })
            * spec.accel
            * (if reverse { 0.31 } else { 0.7 })
            / (1. + speed / (if reverse { 7. } else { 19. }))
            * (1. - (speed / vmax).powi(4)).max(0.)
            * self.mass;
        let braking = self.mass * (foot_brake * spec.brake * 0.62).max((over_limit * 2.).min(3.));
        let engine = (1. - self.pedal.abs()) * spec.drag * 0.65 * self.mass;
        let drive_front = match spec.drive {
            Drive::Rwd => 0.,
            Drive::Awd => 0.48,
            Drive::Fwd => 1.,
        };
        self.rear_lock +=
            ((ctl.handbrake as u8 as f64) - self.rear_lock) * (1. - (-14. * dt).exp());
        self.lit = foot_brake > 0. || over_limit > 0.5 || (ctl.handbrake && speed > 0.3);
        let mut force = V::new(0., 0., -self.mass * G);
        let mut torque = V::ZERO;
        for i in 0..4 {
            let at = self.point(V::new(self.wheels[i].ax, self.wheels[i].ay, 0.));
            let sp = self.springs[i / 2];
            let w = &mut self.wheels[i];
            w.ground = if upz > 0.3 {
                g.height(at.x, at.y)
            } else {
                f64::NEG_INFINITY
            };
            let x = if upz > 0.3 {
                (w.ground - at.z) / upz
            } else {
                f64::NEG_INFINITY
            };
            if x < -sp.droop {
                w.contact = false;
                w.x = -sp.droop;
                w.rate = 0.;
                w.load = 0.;
            } else {
                w.rate = if w.contact {
                    ((x - w.x) / dt).clamp(-4., 4.)
                } else {
                    ((x + sp.droop) / dt).clamp(0., 4.)
                };
                w.contact = true;
                w.x = x;
                let mut load = self.statics[i]
                    + sp.k * x
                    + (if w.rate > 0. { sp.bump } else { sp.rebound }) * w.rate;
                if x > sp.travel {
                    load += 15. * sp.k * (x - sp.travel) + sp.bump * 2. * w.rate.max(0.);
                }
                w.load = load;
            }
            w.at = at + r.z_axis * w.x;
        }
        for a in [0, 2] {
            let f = self.springs[a / 2].arb * (self.wheels[a].x - self.wheels[a + 1].x);
            if self.wheels[a].contact {
                self.wheels[a].load += f;
            }
            if self.wheels[a + 1].contact {
                self.wheels[a + 1].load -= f;
            }
            self.wheels[a].load = self.wheels[a].load.max(0.);
            self.wheels[a + 1].load = self.wheels[a + 1].load.max(0.);
        }
        let mut n = V::Z;
        if self.wheels.iter().all(|w| w.contact) {
            let w = &self.wheels;
            let sf = (w[0].ground + w[1].ground - w[2].ground - w[3].ground) / 2. / wb;
            let sl =
                (w[0].ground + w[2].ground - w[1].ground - w[3].ground) / 2. / self.axles.track;
            n = V::new(-sf * fx + sl * fy, -sf * fy - sl * fx, 1.);
            n /= length(n);
        }
        let (ca, sa) = (self.steer.cos(), self.steer.sin());
        let each = self.mass / 4. / dt;
        for i in 0..4 {
            let w = &mut self.wheels[i];
            w.slide = 0.;
            if !w.contact || w.load <= 0. {
                continue;
            }
            let lever = w.at - self.p;
            let mut heading = if w.front || w.toe != 0. {
                let turn = if w.front { self.steer } else { 0. } + w.toe;
                let (c, s) = if w.toe != 0. {
                    (turn.cos(), turn.sin())
                } else {
                    (ca, sa)
                };
                r.x_axis * c + r.y_axis * s
            } else {
                r.x_axis
            };
            heading -= n * heading.dot(n);
            let norm = length(heading);
            heading /= if norm == 0. { 1. } else { norm };
            let left = n.cross(heading);
            let velocity = velocity_at(self.v, self.omega, lever);
            let along = velocity.dot(heading);
            let across = velocity.dot(left);
            let load = w.load.min(self.statics[i] * 3.5);
            let mu = self.grip
                * w.grip
                * road
                * (1. - 0.05 * (load / self.statics[i] - 1.)).clamp(0.88, 1.04);
            let most = mu * load;
            let driven = if w.front {
                drive_front
            } else {
                1. - drive_front
            };
            let drive = traction_control(pull * driven * 0.5, most, road);
            let resist = braking
                * (if w.front { 0.67 } else { 0.33 })
                * 0.5
                * (1. - if w.front { 0. } else { self.rear_lock })
                + (0.016 + w.scrub) * load
                + engine * driven * 0.5;
            let stop = resist.min(0.97 * most).min(along.abs() * each);
            let demand = drive - sign(along) * stop;
            let u = demand / most;
            let shape = if w.front { 1.45 } else { 1.2 };
            let stiff = (std::f64::consts::PI / (2. * shape)).tan();
            let sx = if u.abs() <= 1. {
                sign(u) * (u.abs().clamp(0., 1.).asin() / shape).tan() / stiff
            } else {
                sign(u) * (1. + (u.abs() - 1.) * 3.)
            };
            let peak = self.slip_peak[if w.front { 0 } else { 1 }]
                * (load / self.statics[i]).clamp(0.3, 3.).sqrt();
            let sy = across / (along.abs().max(2.) * peak);
            let slip = crate::interaction::distance(sx, sy);
            let (mut fa, mut fs) = (0., 0.);
            if slip > 1e-9 {
                let f = most * (shape * (stiff * slip).atan()).sin();
                fa = f * sx / slip;
                fs = -f * sy / slip * lateral_grip;
            }
            fs = fs.clamp(-across.abs() * each, across.abs() * each);
            if !w.front && self.rear_lock > 0.01 {
                let sliding = crate::interaction::distance(along, across);
                let f = (most * 0.8).min(sliding * each) / sliding.max(1e-6);
                fa += (-along * f - fa) * self.rear_lock;
                fs += (-across * f - fs) * self.rear_lock;
            }
            w.slide = ((slip - 1.1) * 1.4).clamp(0., 1.)
                * (crate::interaction::distance(along, across) / 3.).clamp(0., 1.);
            if !w.front {
                w.slide = w.slide.max(self.rear_lock * (speed / 4.).clamp(0., 0.92));
            }
            if foot_brake > 0. && speed > 4. {
                w.slide = w.slide.max(0.3 * foot_brake);
            }
            let added = r.z_axis * w.load + heading * fa + left * fs;
            force += added;
            torque += lever.cross(added);
        }
        force -= self.v * (0.00032 * self.mass * length(self.v));
        self.v += force / self.mass * dt;
        let body_o = r.transpose() * self.omega;
        let body_t = r.transpose() * torque;
        let (bx, by, bz) = (body_o.x, body_o.y, body_o.z);
        let (ix, iy, iz) = (self.inertia.x, self.inertia.y, self.inertia.z);
        let next = V::new(
            bx + (body_t.x - (by * iz * bz - bz * iy * by)) / ix * dt,
            by + (body_t.y - (bz * ix * bx - bx * iz * bz)) / iy * dt,
            bz + (body_t.z - (bx * iy * by - by * ix * bx)) / iz * dt,
        );
        self.omega = r * next * (-0.05 * dt).exp();
        for i in 0..4 {
            let w = &self.wheels[i];
            if !w.contact && upz < 0.5 {
                continue;
            }
            let lever = w.at - self.p;
            let velocity = velocity_at(self.v, self.omega, lever);
            let left = V::new(-fy, fx, 0.);
            let across = velocity.dot(left);
            if across.abs() < 1.2 {
                continue;
            }
            let side = sign(across);
            let kerb = g.height(w.at.x + left.x * side * 0.28, w.at.y + left.y * side * 0.28);
            let base = if w.ground.is_finite() {
                w.ground
            } else {
                g.height(w.at.x, w.at.y)
            };
            let rise = kerb - base;
            if !(0.06..=0.8).contains(&rise) || w.at.z > kerb - 0.02 {
                continue;
            }
            self.touch(
                lever + V::Z * rise.min(self.axles.radius) * 0.7,
                -left * side,
                0.05,
                0.3,
            );
        }
        if let Some(q) = queries.as_deref_mut() {
            let (mut wall, mut wx, mut wy) = (0usize, 0., 0.);
            for i in 0..4 {
                let lever = self.wheels[i].at - self.p;
                if let Some([nx, ny]) = self.parapet(car, lever, q)? {
                    wall += 1;
                    wx += nx;
                    wy += ny;
                }
            }
            for i in 0..self.around.len() {
                let at = self.point(self.around.at(i));
                if let Some([nx, ny]) = self.parapet(car, at - self.p, q)? {
                    wall += 1;
                    wx += nx;
                    wy += ny;
                }
            }
            if wall > 0 {
                let len = crate::interaction::distance(wx, wy);
                let len = if len == 0. { 1. } else { len };
                self.p.x += wx / len * 0.004;
                self.p.y += wy / len * 0.004;
            }
        }
        let middle = self.point(V::new(0., 0., self.cg.z));
        let middle = g.height(middle.x, middle.y);
        let mut contacts = [(V::ZERO, 0.); 20];
        let mut count = 0;
        for p in &self.hull {
            let at = self.point(*p);
            let rim = if let Some(q) = queries.as_deref_mut() {
                q.at(car, at.x, at.y)?
            } else {
                Rim::Clear
            };
            let top = if let Rim::Wall { top, .. } = rim {
                if at.z > top - 0.15 { Some(top) } else { None }
            } else {
                None
            };
            if at.z > middle + 0.9 && top.is_none() {
                continue;
            }
            let ground = g.height(at.x, at.y);
            let ground = top.map_or(ground, |top| ground.max(top));
            let d = ground - at.z;
            if d > 0. {
                contacts[count] = (at - self.p, d);
                count += 1;
            }
        }
        let deep = &contacts[..count];
        let mut landing = None;
        let mut most = 0.;
        for pass in 0..3 {
            for &(lever, _) in deep {
                let into = self.touch(lever, V::Z, if pass == 0 { 0.15 } else { 0. }, 0.45);
                if pass == 0 && into > most {
                    most = into;
                    landing = Some(Landing {
                        speed: into,
                        x: self.p.x + lever.x,
                        y: self.p.y + lever.y,
                    });
                }
            }
        }
        let lift = deep.iter().map(|(_, d)| *d).fold(0., f64::max);
        if lift > 0.01 {
            self.p.z += (lift - 0.01) * 0.4;
        }
        if upz > 0.9
            && self.wheels.iter().all(|w| w.contact)
            && crate::interaction::distance(self.v.x, self.v.y) < 0.25
            && self.omega.z.abs() < 0.2
            && (foot_brake > 0.
                || ctl.handbrake
                || (input == 0. && n.x.abs() < 0.015 && n.y.abs() < 0.015))
        {
            self.v.x = 0.;
            self.v.y = 0.;
            self.omega.z = 0.;
        }
        self.p += self.v * dt;
        let o = self.omega;
        let q = self.q;
        let h = dt / 2.;
        self.q = normalise(DQuat::from_xyzw(
            q.x + (o.x * q.w + o.y * q.z - o.z * q.y) * h,
            q.y + (o.y * q.w + o.z * q.x - o.x * q.z) * h,
            q.z + (o.z * q.w + o.x * q.y - o.y * q.x) * h,
            q.w + (-o.x * q.x - o.y * q.y - o.z * q.z) * h,
        ));
        Ok(landing)
    }
    fn parapet(
        &mut self,
        car: &Car,
        lever: V,
        query: &mut Queries<'_, '_>,
    ) -> Result<Option<[f64; 2]>, RimError> {
        let at = self.p + lever;
        let Rim::Wall { top, foot, nx, ny } = query.at(car, at.x, at.y)? else {
            return Ok(None);
        };
        if at.z > top - 0.15 || at.z < foot {
            return Ok(None);
        }
        self.touch(lever, V::new(nx, ny, 0.), 0.1, 0.4);
        Ok(Some([nx, ny]))
    }
}

/// Source physicalHandling.ts rack travel and pedal-independent response.
/// The caller supplies signed forward and left speeds from its own chassis.
pub fn steering_step(
    spec: PhysicalSpec,
    wheelbase: f64,
    velocity: [f64; 2],
    input: f64,
    current: f64,
    dt: f64,
) -> f64 {
    let [forward, left] = velocity;
    let catch = if forward > 2. && input * left > 0. {
        ((left.abs() / forward - 0.04) / 0.35).clamp(0., 1.)
    } else {
        0.
    };
    let lock = (wheelbase / spec.radius).atan();
    let normal = lock.min(0.065 + (wheelbase * 12. / (forward * forward + 1.)).atan());
    let available = normal + ((2. * lock).min(0.85) - normal) * catch;
    let wanted = input.clamp(-1., 1.) * available;
    let response = if current * wanted <= 0. || wanted.abs() < current.abs() {
        11.
    } else {
        (spec.response * 0.76).min(9.)
    };
    current + (wanted - current) * (1. - (-(response + 5. * catch) * dt).exp())
}

pub fn cornering_grip(class: crate::vehicle::FourWheelClass, speed: f64) -> f64 {
    if class == crate::vehicle::FourWheelClass::Coupe {
        1. + 0.15 * ((speed * 3.6 - 50.) / 50.).clamp(0., 1.)
    } else {
        1.
    }
}

pub fn traction_control(requested: f64, peak: f64, road: f64) -> f64 {
    let traction = ((1. - road) / 0.12).clamp(0., 1.);
    let limit = 0.85 * peak.max(0.);
    requested + (requested.clamp(-limit, limit) - requested) * traction
}

#[cfg(test)]
mod handling_delta {
    use super::*;
    use crate::vehicle::FourWheelClass::{Coupe, Sedan};
    #[test]
    fn slide_catch_and_power_limits() {
        let rack = |speed, left| steering_step(PhysicalSpec::default(), 2.42, [speed, left], 1., 0., 1. / 60.);
        assert!(rack(22., 9.) > rack(22., 0.));
        assert_eq!(rack(22., -9.), rack(22., 0.));
        assert_eq!(rack(-22., 9.), rack(-22., 0.));
        assert_eq!(cornering_grip(Sedan, 40.), 1.);
        assert_eq!(cornering_grip(Coupe, 10.), 1.);
        assert_eq!(cornering_grip(Coupe, 40.), 1.15);
        assert_eq!(traction_control(-100., 40., 1.), -100.);
        assert_eq!(traction_control(-100., 40., 0.7), -34.);
        assert!((traction_control(100., 40., 0.94) - 67.).abs() < 1e-10);
    }
}
