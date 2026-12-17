//! Actual source Car dent records and wheelBend, without native deformation.
use crate::interaction::distance;
use serde::{Deserialize, Serialize};
pub const CAPACITY: usize = 8;
/// Source physicalHandling.bend outputs, in the canonical four-wheel order.
/// Geometry displacement stays in DentState; these are driving coefficients.
#[derive(Clone,Copy,Debug,PartialEq,Serialize)]
pub struct WheelDamage {pub toe:f64,pub grip:f64,pub scrub:f64}
impl Default for WheelDamage{fn default()->Self{Self{toe:0.,grip:1.,scrub:0.}}}
impl WheelDamage{
    pub fn from_shift(shift:[f64;3],side:f64,track:f64)->Result<Self,DamageError>{
        if !shift.into_iter().chain([side,track]).all(f64::is_finite)||track<=0.{return Err(DamageError::Invalid);}
        let l=length3(shift[0],shift[1],shift[2]);
        let out=Self{toe:(1.5*(-shift[0]*sign(side)).atan2(track)).clamp(-0.12,0.12),grip:0.5_f64.max(1.-2.5*l),scrub:0.35_f64.min(1.5*l)};
        out.validate()?;Ok(out)
    }
    pub fn validate(self)->Result<(),DamageError>{
        if ![self.toe,self.grip,self.scrub].into_iter().all(f64::is_finite)||self.toe.abs()>0.12||!(0.5..=1.).contains(&self.grip)||!(0. ..=0.35).contains(&self.scrub){return Err(DamageError::Invalid);}Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Blow {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub depth: f64,
    pub r: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageError {
    Invalid,
    VersionLimit,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DentState {
    blows: [Blow; CAPACITY],
    len: u8,
    version: u64,
    broken: u8,
    ram: bool,
}
impl Default for DentState {
    fn default() -> Self {
        Self {
            blows: [Blow::default(); CAPACITY],
            len: 0,
            version: 0,
            broken: 0,
            ram: false,
        }
    }
}
impl DentState {
    /// A newly constructed source car resumes the first eight normalized blow
    /// records, then increments dentVersion once when a blows array was present.
    /// This installs records only; the host separately admits armour geometry.
    pub fn from_saved(blows: Option<&[Blow]>, broken: u8, ram: bool) -> Result<Self, DamageError> {
        let values = blows.unwrap_or(&[]);
        if values.len() > CAPACITY || broken > 15 || values.iter().any(|b| !valid_saved_blow(b)) {
            return Err(DamageError::Invalid);
        }
        let mut out = Self {
            broken,
            ram,
            version: u64::from(blows.is_some()),
            ..Self::default()
        };
        out.blows[..values.len()].copy_from_slice(values);
        out.len = values.len() as u8;
        Ok(out)
    }
    pub fn blows(&self) -> &[Blow] {
        &self.blows[..self.len as usize]
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub(crate) fn break_lamps(&mut self, along:f64, left:f64, l:f64, w:f64, reach:f64) {
        for (bit, a, side) in [
            (1, l, w - 0.3),
            (2, l, 0.3 - w),
            (4, -l, w - 0.3),
            (8, -l, 0.3 - w),
        ] {
            if self.ram && a > 0. {
                continue;
            }
            if distance(along - a, left - side) < reach {
                self.broken |= bit;
            }
        }
    }
    pub fn broken(&self) -> u8 {
        self.broken
    }
    pub fn ram(&self) -> bool {
        self.ram
    }
    /// Source Car.armour changes the body key and headlamp protection, not its
    /// dent version, existing blows, dimensions, or retained solver.
    pub(crate) fn armour(&mut self) {
        self.ram = true;
        self.broken &= !3;
    }
    pub fn undamaged(&self) -> bool {
        self.len == 0 && self.broken == 0 && !self.ram
    }
    fn add(
        &mut self,
        mut n: Blow,
        reach: impl Fn(f64) -> f64,
        most: f64,
    ) -> Result<(), DamageError> {
        let version = self
            .version
            .checked_add(1)
            .ok_or(DamageError::VersionLimit)?;
        n.r = reach(n.depth);
        if !valid_blow(&n) {
            return Err(DamageError::Invalid);
        }
        let far = |o: &Blow| length3(o.x - n.x, o.y - n.y, o.z - n.z);
        let mut at = self.blows().iter().position(|o| {
            o.landed == n.landed
                && far(o) < 0.4 * o.r.max(n.r)
                && o.dx * n.dx + o.dy * n.dy + o.dz * n.dz > 0.7
        });
        if at.is_none() && self.len as usize >= CAPACITY {
            let mut nearest = 0;
            for i in 1..CAPACITY {
                if far(&self.blows[i]) < far(&self.blows[nearest]) {
                    nearest = i;
                }
            }
            at = Some(nearest);
        }
        if let Some(at) = at {
            let mut b = self.blows[at];
            let k = n.depth / (b.depth + n.depth);
            let ex = b.dx + (n.dx - b.dx) * k;
            let ey = b.dy + (n.dy - b.dy) * k;
            let ez = b.dz + (n.dz - b.dz) * k;
            let e = length3(ex, ey, ez);
            let e = if e == 0. { 1. } else { e };
            b.x += (n.x - b.x) * k;
            b.y += (n.y - b.y) * k;
            b.z += (n.z - b.z) * k;
            b.dx = ex / e;
            b.dy = ey / e;
            b.dz = ez / e;
            b.depth = most.min(b.depth + n.depth);
            b.r = b.r.max(n.r).max(reach(b.depth));
            if !valid_blow(&b) {
                return Err(DamageError::Invalid);
            }
            self.blows[at] = b;
        } else {
            self.blows[self.len as usize] = n;
            self.len += 1;
        }
        self.version = version;
        Ok(())
    }
    pub fn dent(
        &mut self,
        length: f64,
        width: f64,
        along: f64,
        left: f64,
        levels: f64,
        push: Option<[f64; 2]>,
    ) -> Result<(), DamageError> {
        if ![length, width, along, left, levels]
            .into_iter()
            .all(f64::is_finite)
            || length <= 0.
            || width <= 0.
            || push.is_some_and(|p| !p.into_iter().all(f64::is_finite))
        {
            return Err(DamageError::Invalid);
        }
        let depth = 0.4_f64.min(levels * 0.16);
        if depth <= 0.005 {
            return Ok(());
        }
        let (l, w) = (length / 2., width / 2.);
        let mut x = along.clamp(-l, l);
        let mut z = -left.clamp(-w, w);
        let mut dx = -sign(x) * (x.abs() / l).powi(4) / l;
        let mut dz = -sign(z) * (z.abs() / w).powi(4) / w;
        if let Some(p) = push.filter(|p| p[0] * dx - p[1] * dz > 0.) {
            dx = p[0];
            dz = -p[1];
        }
        let n = distance(dx, dz);
        if n < 1e-9 {
            dx = 0.;
            dz = if z > 0. { -1. } else { 1. };
        } else {
            dx /= n;
            dz /= n;
        }
        let tx = if dx == 0. {
            f64::INFINITY
        } else {
            (if dx < 0. { l - x } else { x + l }) / dx.abs()
        };
        let tz = if dz == 0. {
            f64::INFINITY
        } else {
            (if dz < 0. { w - z } else { z + w }) / dz.abs()
        };
        let t = tx.min(tz);
        if t.is_finite() {
            x -= dx * t;
            z -= dz * t;
        }
        let most = 0.3 + (0.4 - 0.3) * dx * dx;
        self.add(
            Blow {
                x,
                y: 0.5,
                z,
                dx,
                dy: 0.,
                dz,
                depth: most.min(depth),
                r: 0.,
                landed: false,
            },
            |d| 1.4_f64.min((0.3 + 1.6 * d) * (1. + 0.5 * dx.abs())),
            most,
        )
    }
    pub fn knock(
        &mut self,
        pose: [f64; 3],
        dimensions: [f64; 2],
        point: [f64; 2],
        force: f64,
        push: Option<[f64; 2]>,
    ) -> Result<(), DamageError> {
        if !pose
            .into_iter()
            .chain(dimensions)
            .chain(point)
            .chain([force])
            .all(f64::is_finite)
            || push.is_some_and(|p| !p.into_iter().all(f64::is_finite))
        {
            return Err(DamageError::Invalid);
        }
        if force < 3. {
            return Ok(());
        }
        let (c, s) = (pose[2].cos(), pose[2].sin());
        let (dx, dy) = (point[0] - pose[0], point[1] - pose[1]);
        let (l, w) = (dimensions[0] / 2., dimensions[1] / 2.);
        if l <= 0. || w <= 0. {
            return Err(DamageError::Invalid);
        }
        let along = (dx * c + dy * s).clamp(-l, l);
        let left = (dy * c - dx * s).clamp(-w, w);
        let mut next = *self;
        next.dent(
            dimensions[0],
            dimensions[1],
            along,
            left,
            (force - 3.) / 5.,
            push.map(|p| [p[0] * c + p[1] * s, p[1] * c - p[0] * s]),
        )?;
        if force >= 4.5 && next.broken != 15 {
            let reach = 1.7_f64.min(0.5 + 0.1 * (force - 4.5)) * 1_f64.max(w / 0.95);
            next.break_lamps(along,left,l,w,reach);
        }
        *self = next;
        Ok(())
    }
    pub fn landed(
        &mut self,
        across: f64,
        up: f64,
        angle: f64,
        speed: f64,
    ) -> Result<(), DamageError> {
        if ![across, up, angle, speed].into_iter().all(f64::is_finite) {
            return Err(DamageError::Invalid);
        }
        let depth = 0.35_f64.min((speed - 1.5) * 0.14 * (1. + 0_f64.max(-angle.cos())));
        if depth <= 0.005 {
            return Ok(());
        }
        self.add(
            Blow {
                x: 0.,
                y: up,
                z: -across,
                dx: 0.,
                dy: angle.cos(),
                dz: -angle.sin(),
                depth,
                r: 0.,
                landed: true,
            },
            |d| 1.4_f64.min(1.2 + 1.6 * d * 0.5),
            0.35,
        )
    }
    pub fn wheel_dynamics(&self,axles:crate::vehicle::Axles)->Result<[WheelDamage;4],DamageError>{
        let mut out=[WheelDamage::default();4];
        for (i,w) in out.iter_mut().enumerate(){
            let x=if i<2{axles.front}else{axles.rear};let side=if i%2==0{axles.track/2.}else{-axles.track/2.};
            let b=self.wheel_bend(x,axles.radius,-side);
            *w=WheelDamage::from_shift([b[0],-b[2],b[1]],side,axles.track)?;
        }
        Ok(out)
    }
    pub fn wheel_bend(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let m = self.displacement(x, y, z);
        let l = length3(m[0], m[1], m[2]);
        let k = if l > 0.1 {
            0.12_f64.min((l - 0.1) * 0.6) / l
        } else {
            0.
        };
        m.map(|v| v * k)
    }
    pub fn displacement(&self, x: f64, y: f64, z: f64) -> [f64; 3] {
        let mut m = [0.; 3];
        for b in self.blows() {
            blow_move(b, x, y, z, &mut m);
        }
        let l2 = m[0] * m[0] + m[1] * m[1] + m[2] * m[2];
        if l2 == 0. {
            return m;
        }
        let q = l2 / ((0.4 - (0.4 - 0.3) * m[2] * m[2] / l2) * 1.25).powi(2);
        let k = 1. / (1. + q * q).sqrt().sqrt();
        m.map(|v| v * k)
    }
}
fn valid_blow(b: &Blow) -> bool {
    b.depth > 0. && valid_saved_blow(b)
}
fn valid_saved_blow(b: &Blow) -> bool {
    [b.x, b.y, b.z, b.dx, b.dy, b.dz, b.depth, b.r]
        .into_iter()
        .all(f64::is_finite)
        && b.depth >= 0.
        && b.depth <= 0.4
        && b.r > 0.
        && b.r <= 1.4
        && {
            let l = length3(b.dx, b.dy, b.dz);
            l == 0. || (l - 1.).abs() <= 1e-6
        }
}
fn sign(v: f64) -> f64 {
    if v == 0. { 0. } else { v.signum() }
}
pub(crate) fn length3(x: f64, y: f64, z: f64) -> f64 {
    let n = x.abs().max(y.abs()).max(z.abs());
    if n == 0. {
        return 0.;
    }
    let (mut sum, mut c) = (0., 0.);
    for v in [x / n, y / n, z / n] {
        let term = v * v - c;
        let next = sum + term;
        c = (next - sum) - term;
        sum = next;
    }
    sum.sqrt() * n
}
fn ease(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn fract(v: f64) -> f64 {
    v - v.floor()
}
fn blow_move(b: &Blow, x: f64, y: f64, z: f64, out: &mut [f64; 3]) {
    let (rx, ry, rz) = (x - b.x, y - b.y, z - b.z);
    let s = 0_f64.max(rx * b.dx + ry * b.dy + rz * b.dz);
    let flat = b.dx * b.dx + b.dz * b.dz > 0.1;
    let h = if flat { distance(b.dx, b.dz) } else { 1. };
    let e1 = if flat {
        [-b.dz / h, 0., b.dx / h]
    } else {
        [1., 0., 0.]
    };
    let e2 = [
        b.dy * e1[2] - b.dz * e1[1],
        b.dz * e1[0] - b.dx * e1[2],
        b.dx * e1[1] - b.dy * e1[0],
    ];
    let u = rx * e1[0] + ry * e1[1] + rz * e1[2];
    let v = rx * e2[0] + ry * e2[1] + rz * e2[2];
    let landed = if b.landed { 1. } else { 0. };
    let seed = fract((b.x * 12.9898 + b.z * 78.233).sin() * 43758.5453) * 7.;
    let end = b.dx.abs();
    let w = 1. - ease(0.3 * (1. - end) * b.r, b.r, distance(u, v * landed));
    let fold = 1.2 * (fract(u * 2.4 + v * 0.6 + seed) - 0.5).abs()
        + 0.8 * (fract(v * 3.3 - u * 0.5 + seed * 1.7) - 0.5).abs();
    let zone = 0.35 + 1.1 * b.depth;
    let t = 1_f64.min(s / zone);
    let keep = 1. - 0.65 * ease(0.85, 1.35, y) * (1. - landed);
    let push = b.depth * w * (1. + 0.45 * (fold - 0.5)) * (1. - t) * keep;
    let crest = 0.3 + 0.15 * fract(seed);
    let ridge = if t < crest {
        t / crest
    } else {
        (1. - t) / (1. - crest)
    };
    let tent = 0.18
        * (b.depth * zone).sqrt()
        * w
        * ridge
        * (0.85 + 0.3 * fold)
        * ease(0.6, 0.85, y)
        * end
        * keep
        * (1. - landed);
    out[0] += b.dx * push;
    out[1] += b.dy * push + tent;
    out[2] += b.dz * push;
}

impl Serialize for DentState {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut out = s.serialize_struct("DentState", 4)?;
        out.serialize_field("blows", self.blows())?;
        out.serialize_field("version", &self.version)?;
        out.serialize_field("broken", &self.broken)?;
        out.serialize_field("ram", &self.ram)?;
        out.end()
    }
}
struct Records {
    values: [Blow; CAPACITY],
    len: u8,
}
impl<'de> Deserialize<'de> for Records {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Records;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most eight source blows")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Records, A::Error> {
                let mut out = Records {
                    values: [Blow::default(); CAPACITY],
                    len: 0,
                };
                while let Some(b) = seq.next_element::<Blow>()? {
                    if out.len as usize == CAPACITY {
                        return Err(serde::de::Error::custom("more than eight source blows"));
                    }
                    out.values[out.len as usize] = b;
                    out.len += 1;
                }
                Ok(out)
            }
        }
        d.deserialize_seq(Visitor)
    }
}
impl<'de> Deserialize<'de> for DentState {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            blows: Records,
            version: u64,
            broken: u8,
            #[serde(default)]
            ram: bool,
        }
        let w = Wire::deserialize(d)?;
        if w.broken > 15
            || w.blows.values[..w.blows.len as usize]
                .iter()
                .any(|b| !valid_saved_blow(b))
        {
            return Err(serde::de::Error::custom("invalid source dent state"));
        }
        Ok(Self {
            blows: w.blows.values,
            len: w.blows.len,
            version: w.version,
            broken: w.broken,
            ram: w.ram,
        })
    }
}
