//! Recorded-only source wall mounting. No native wall producer or readiness is
//! asserted by these types. Native `Packet` intentionally has no mount entry point.
use super::{Budget, Control, Error, MeshArrays, RecordedPacket, Sphere, build};
use crate::sign_placement::{Limits, ProviderError};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Copy)]
pub struct MountLimits {
    pub shared: Limits,
    pub wall_vertices: usize,
}
impl Default for MountLimits {
    fn default() -> Self {
        Self {
            shared: Limits::default(),
            wall_vertices: 2_000_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountError {
    Data(Error),
    Cancelled,
    Foreign,
    Stale,
}
impl From<Error> for MountError {
    fn from(e: Error) -> Self {
        Self::Data(e)
    }
}
/// Flat source Float32 attributes in scene axes (x,height,-y). Complete triangles
/// are tested; source trailing one/two vertices are retained but not visited.
pub struct WallArrays {
    pub position: Vec<f32>,
    pub normal: Vec<f32>,
}
pub struct Slots {
    pub ipr: Option<WallArrays>,
    pub roof: Option<WallArrays>,
}
struct Ledger {
    used: AtomicUsize,
    limit: usize,
}
struct Charge {
    ledger: Arc<Ledger>,
    bytes: usize,
}
impl Drop for Charge {
    fn drop(&mut self) {
        self.ledger.used.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}
impl Ledger {
    fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            used: AtomicUsize::new(0),
            limit,
        })
    }
    fn charge(self: &Arc<Self>, bytes: usize) -> Result<Charge, Error> {
        self.used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(bytes).filter(|n| *n <= self.limit)
            })
            .map_err(|_| Error::Limit)?;
        Ok(Charge {
            ledger: self.clone(),
            bytes,
        })
    }
    fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }
}
const META: usize = 1024;
fn limits(l: MountLimits) -> Result<(), Error> {
    if l.wall_vertices > MountLimits::default().wall_vertices {
        return Err(Error::Limit);
    }
    Budget::new(l.shared).map(|_| ())
}
fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).ok_or(Error::Limit)
}
fn mul(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_mul(b).ok_or(Error::Limit)
}
fn map_error(e: Error, b: &Budget) -> MountError {
    if b.cancelled {
        MountError::Cancelled
    } else {
        MountError::Data(e)
    }
}
struct WallsVersion {
    base: Arc<RecordedPacket>,
    owner: Arc<()>,
    slots: Slots,
    _charge: Charge,
}
#[derive(Clone)]
pub struct RecordedWallsSnapshot(Arc<WallsVersion>);
impl RecordedWallsSnapshot {
    pub fn slots(&self) -> &Slots {
        &self.0.slots
    }
    pub fn same_version(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn retained_bytes(&self) -> usize {
        self.0._charge.ledger.used()
    }
}
fn slot_bytes(slots: &Slots, l: MountLimits) -> Result<usize, Error> {
    let mut vertices = 0;
    let mut bytes = META;
    for a in [&slots.ipr, &slots.roof].into_iter().flatten() {
        if a.position.len() != a.normal.len() || a.position.len() % 3 != 0 {
            return Err(Error::Invalid);
        }
        vertices = add(vertices, a.position.len() / 3)?;
        bytes = add(
            bytes,
            mul(
                add(a.position.capacity(), a.normal.capacity())?,
                size_of::<f32>(),
            )?,
        )?;
    }
    if vertices > l.wall_vertices {
        return Err(Error::Limit);
    }
    Ok(bytes)
}
pub struct RecordedWallsOwner {
    current: RecordedWallsSnapshot,
}
impl RecordedWallsOwner {
    pub fn new(
        base: Arc<RecordedPacket>,
        slots: Slots,
        l: MountLimits,
    ) -> Result<Self, MountError> {
        limits(l)?;
        let bytes = slot_bytes(&slots, l)?;
        if add(base.data.charged_bytes, bytes)? > l.shared.bytes {
            return Err(Error::Limit.into());
        }
        let ledger = Ledger::new(l.shared.bytes);
        let current = Self::version(base, Arc::new(()), slots, ledger, l)?;
        Ok(Self { current })
    }
    fn version(
        base: Arc<RecordedPacket>,
        owner: Arc<()>,
        slots: Slots,
        ledger: Arc<Ledger>,
        l: MountLimits,
    ) -> Result<RecordedWallsSnapshot, Error> {
        let bytes = slot_bytes(&slots, l)?;
        // Full retained versions stay charged until their final snapshot drops.
        if add(add(base.data.charged_bytes, ledger.used())?, bytes)? > l.shared.bytes {
            return Err(Error::Limit);
        }
        let charge = ledger.charge(bytes)?;
        Ok(RecordedWallsSnapshot(Arc::new(WallsVersion {
            base,
            owner,
            slots,
            _charge: charge,
        })))
    }
    pub fn replace(&mut self, slots: Slots, l: MountLimits) -> Result<(), MountError> {
        limits(l)?;
        let v = &self.current.0;
        let next = Self::version(
            v.base.clone(),
            v.owner.clone(),
            slots,
            v._charge.ledger.clone(),
            l,
        )?;
        self.current = next;
        Ok(())
    }
    pub fn snapshot(&self) -> RecordedWallsSnapshot {
        self.current.clone()
    }
    pub fn retire(self) -> RecordedWallsSnapshot {
        self.current
    }
}
/// A recorded host refusal is different from certified null/empty source slots.
pub enum RecordedWallsInput<'a> {
    Ready(&'a RecordedWallsSnapshot),
    Unready,
    Failed(ProviderError),
}
struct Buffer<T> {
    data: Vec<T>,
    _charge: Charge,
}
#[derive(Clone)]
struct MeshState {
    position: Option<Arc<Buffer<[f32; 3]>>>,
    applied: Option<Arc<Buffer<f32>>>,
    sphere: Sphere,
}
struct State {
    base: Arc<RecordedPacket>,
    owner: Arc<()>,
    walls: Option<RecordedWallsSnapshot>,
    meshes: [Option<MeshState>; 2],
    _charge: Charge,
    moved: [usize; 2],
    work: u64,
    bytes: usize,
}
#[derive(Clone)]
pub struct RecordedMountSnapshot(Arc<State>);
impl RecordedMountSnapshot {
    pub fn base(&self) -> &Arc<RecordedPacket> {
        &self.0.base
    }
    pub fn position(&self, mesh: usize) -> Option<&[[f32; 3]]> {
        let s = self.0.meshes.get(mesh)?.as_ref()?;
        Some(s.position.as_ref().map_or_else(
            || base_mesh(&self.0.base, mesh).unwrap().position(),
            |b| b.data.as_slice(),
        ))
    }
    pub fn applied(&self, mesh: usize) -> Option<&[f32]> {
        self.0
            .meshes
            .get(mesh)?
            .as_ref()?
            .applied
            .as_ref()
            .map(|a| a.data.as_slice())
    }
    pub fn sphere(&self, mesh: usize) -> Option<Sphere> {
        self.0.meshes.get(mesh)?.as_ref().map(|s| s.sphere)
    }
    pub fn moved(&self) -> [usize; 2] {
        self.0.moved
    }
    pub fn work(&self) -> u64 {
        self.0.work
    }
    pub fn charged_bytes(&self) -> usize {
        self.0.bytes
    }
    pub fn same_version(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    /// Numeric CPU validation only; this never certifies a native wall producer.
    pub fn validate_numbers(&self) -> Result<(), Error> {
        self.0.base.data.validate_native_data()?;
        for i in 0..2 {
            if let Some(p) = self.position(i) {
                let sphere = self.sphere(i).unwrap();
                if !p.iter().flatten().all(|v| v.is_finite())
                    || !sphere.center.into_iter().all(f64::is_finite)
                    || !sphere.radius.is_finite()
                    || self
                        .applied(i)
                        .is_some_and(|a| !a.iter().all(|v| v.is_finite()))
                {
                    return Err(Error::Invalid);
                }
            }
        }
        Ok(())
    }
}
fn base_mesh(base: &RecordedPacket, i: usize) -> Option<&MeshArrays> {
    match i {
        0 => base.data.traffic(),
        1 => base.data.directions(),
        _ => None,
    }
}
pub struct RecordedMountOwner {
    current: RecordedMountSnapshot,
}
pub struct RecordedMountCandidate {
    prior: RecordedMountSnapshot,
    next: RecordedMountSnapshot,
    walls: RecordedWallsSnapshot,
}
pub struct Rejected {
    pub reason: MountError,
    pub candidate: RecordedMountCandidate,
}
impl RecordedMountCandidate {
    pub fn snapshot(&self) -> RecordedMountSnapshot {
        self.next.clone()
    }
}
impl RecordedMountOwner {
    pub fn new(base: Arc<RecordedPacket>, l: MountLimits) -> Result<Self, MountError> {
        limits(l)?;
        let bytes = add(base.data.charged_bytes, META)?;
        if bytes > l.shared.bytes {
            return Err(Error::Limit.into());
        }
        let ledger = Ledger::new(l.shared.bytes);
        let charge = ledger.charge(bytes)?;
        let meshes = std::array::from_fn(|i| {
            base_mesh(&base, i).map(|m| MeshState {
                position: None,
                applied: None,
                sphere: m.sphere,
            })
        });
        Ok(Self {
            current: RecordedMountSnapshot(Arc::new(State {
                base,
                owner: Arc::new(()),
                walls: None,
                meshes,
                _charge: charge,
                moved: [0; 2],
                work: 0,
                bytes,
            })),
        })
    }
    pub fn snapshot(&self) -> RecordedMountSnapshot {
        self.current.clone()
    }
    pub fn retire(self) -> RecordedMountSnapshot {
        self.current
    }
    pub fn prepare_recorded(
        &self,
        input: RecordedWallsInput<'_>,
        l: MountLimits,
        control: &impl Control,
    ) -> Result<RecordedMountCandidate, MountError> {
        limits(l)?;
        if control.cancelled() {
            return Err(MountError::Cancelled);
        }
        let mut b = Budget::controlled(l.shared, control).map_err(|e| {
            if control.cancelled() {
                MountError::Cancelled
            } else {
                MountError::Data(e)
            }
        })?;
        if let RecordedWallsInput::Ready(w) = &input
            && (!Arc::ptr_eq(&self.current.0.base, &w.0.base)
                || self
                    .current
                    .0
                    .walls
                    .as_ref()
                    .is_some_and(|old| !Arc::ptr_eq(&old.0.owner, &w.0.owner)))
        {
            return Err(MountError::Foreign);
        }
        let result = self.prepare(input, l, &mut b);
        result.map_err(|e| map_error(e, &b))
    }
    fn prepare(
        &self,
        input: RecordedWallsInput<'_>,
        l: MountLimits,
        b: &mut Budget,
    ) -> Result<RecordedMountCandidate, Error> {
        b.take(0)?;
        let walls = match input {
            RecordedWallsInput::Ready(w) => w,
            RecordedWallsInput::Unready => return Err(Error::Provider(ProviderError::Unready)),
            RecordedWallsInput::Failed(e) => return Err(Error::Provider(e)),
        };
        let old = &self.current.0;
        if !Arc::ptr_eq(&old.base, &walls.0.base)
            || old
                .walls
                .as_ref()
                .is_some_and(|w| !Arc::ptr_eq(&w.0.owner, &walls.0.owner))
        {
            return Err(Error::Invalid);
        }
        let arrays = [walls.0.slots.ipr.as_ref(), walls.0.slots.roof.as_ref()];
        let vertices = arrays
            .into_iter()
            .flatten()
            .try_fold(0usize, |n, a| add(n, a.position.len() / 3))?;
        if vertices > l.wall_vertices {
            return Err(Error::Limit);
        }
        let pool = old._charge.ledger.clone();
        b.bytes(add(pool.used(), walls.retained_bytes())?)?;
        b.bytes(META)?;
        // Preflight BOTH source rays, every triangle attribute visit and slot,
        // including triangles rejected by early bbox tests. No per-mount reset.
        let triangles = arrays
            .into_iter()
            .flatten()
            .try_fold(0usize, |n, a| add(n, a.position.len() / 9))?;
        let slots = arrays.into_iter().flatten().count();
        let mounts = (0..2)
            .filter_map(|i| base_mesh(&old.base, i))
            .try_fold(0usize, |n, m| add(n, m.mounts.len()))?;
        b.take(mul(mul(mounts, 2)?, add(mul(triangles, 12)?, slots)?)?)?;
        let mut meshes = old.meshes.clone();
        let mut moved = [0; 2];
        for i in 0..2 {
            let Some(mesh) = base_mesh(&old.base, i) else {
                continue;
            };
            if mesh.mounts.is_empty() || slots == 0 {
                continue;
            }
            let state = meshes[i].as_mut().ok_or(Error::Invalid)?;
            let mut applied = b.reserve::<f32>(mesh.mounts.len())?;
            b.take(mesh.mounts.len())?;
            if let Some(a) = &state.applied {
                applied.extend_from_slice(&a.data)
            } else {
                applied.resize(mesh.mounts.len(), 0.)
            }
            let mut position: Option<Vec<[f32; 3]>> = None;
            for (mi, m) in mesh.mounts.iter().enumerate() {
                b.take(1)?;
                let [x, y, z, angle, first, count] = m.map(f64::from);
                let dx = angle.cos();
                let dy = angle.sin();
                let mut found = None;
                for h in [2.1 + 0.25, 2.1 + 0.55] {
                    b.take(0)?;
                    if let Some(hit) =
                        wall_along(arrays, [x - dx * 1.4, y - dy * 1.4, z + h, dx, dy, 2.8], b)?
                    {
                        let d = hit - 1.4;
                        found = Some(found.map_or(d, |v| source_min(v, d)));
                    }
                }
                let Some(d) = found else { continue };
                // V8 Math.min canonicalizes NaN, including its single-argument path.
                let d = if d.is_nan() {
                    f64::from_bits(0xfff8_0000_0000_0000)
                } else {
                    d
                };
                let step = d - applied[mi] as f64;
                if step.abs() < 0.005 {
                    continue;
                }
                if first < 0.
                    || count < 0.
                    || first.fract() != 0.
                    || count.fract() != 0.
                    || !first.is_finite()
                    || !count.is_finite()
                {
                    return Err(Error::Invalid);
                }
                let first = first as usize;
                let end = add(first, count as usize)?;
                if end > mesh.position.len() {
                    return Err(Error::Invalid);
                }
                b.take(end - first)?;
                if position.is_none() {
                    let src = state
                        .position
                        .as_ref()
                        .map_or(mesh.position.as_slice(), |p| p.data.as_slice());
                    let mut p = b.reserve(src.len())?;
                    b.take(src.len())?;
                    p.extend_from_slice(src);
                    position = Some(p);
                }
                for p in &mut position.as_mut().unwrap()[first..end] {
                    p[0] = (p[0] as f64 + dx * step) as f32;
                    p[2] = (p[2] as f64 - dy * step) as f32;
                }
                applied[mi] = d as f32;
                moved[i] += 1;
            }
            if let Some(p) = position {
                state.sphere = build::sphere(&p, b)?;
                b.bytes(META)?;
                let charge = pool.charge(add(mul(p.capacity(), size_of::<[f32; 3]>())?, META)?)?;
                state.position = Some(Arc::new(Buffer {
                    data: p,
                    _charge: charge,
                }));
            }
            b.bytes(META)?;
            let charge = pool.charge(add(mul(applied.capacity(), size_of::<f32>())?, META)?)?;
            state.applied = Some(Arc::new(Buffer {
                data: applied,
                _charge: charge,
            }));
        }
        b.take(0)?;
        let charge = pool.charge(META)?;
        let next = RecordedMountSnapshot(Arc::new(State {
            base: old.base.clone(),
            owner: old.owner.clone(),
            walls: Some(walls.clone()),
            meshes,
            _charge: charge,
            moved,
            work: b.work,
            bytes: b.bytes,
        }));
        Ok(RecordedMountCandidate {
            prior: self.current.clone(),
            next,
            walls: walls.clone(),
        })
    }
    pub fn commit(
        &mut self,
        walls: &RecordedWallsOwner,
        candidate: RecordedMountCandidate,
    ) -> Result<RecordedMountSnapshot, Rejected> {
        let reason = if !Arc::ptr_eq(&self.current.0.owner, &candidate.prior.0.owner)
            || !Arc::ptr_eq(&walls.current.0.owner, &candidate.walls.0.owner)
        {
            Some(MountError::Foreign)
        } else if !self.current.same_version(&candidate.prior)
            || !walls.current.same_version(&candidate.walls)
        {
            Some(MountError::Stale)
        } else {
            None
        };
        if let Some(reason) = reason {
            return Err(Rejected { reason, candidate });
        }
        self.current = candidate.next;
        Ok(self.current.clone())
    }
}
fn source_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}
fn source_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
fn wall_along(
    arrays: [Option<&WallArrays>; 2],
    ray: [f64; 6],
    b: &mut Budget,
) -> Result<Option<f64>, Error> {
    let [x, y, h, dx, dy, far] = ray;
    let (ox, oz, vx, vz) = (x, -y, dx, -dy);
    let (min_x, max_x) = (
        source_min(ox, ox + vx * far) - 0.01,
        source_max(ox, ox + vx * far) + 0.01,
    );
    let (min_z, max_z) = (
        source_min(oz, oz + vz * far) - 0.01,
        source_max(oz, oz + vz * far) + 0.01,
    );
    let mut best = None;
    for a in arrays.into_iter().flatten() {
        b.take(0)?;
        for (ti, t) in a.position.as_chunks::<9>().0.iter().enumerate() {
            b.take(0)?;
            let [ax, ay, az, bx, by, bz, cx, cy, cz] = t.map(f64::from);
            if source_max(source_max(ax, bx), cx) < min_x
                || source_min(source_min(ax, bx), cx) > max_x
                || source_max(source_max(az, bz), cz) < min_z
                || source_min(source_min(az, bz), cz) > max_z
            {
                continue;
            }
            if source_max(source_max(ay, by), cy) < h || source_min(source_min(ay, by), cy) > h {
                continue;
            }
            let (e1x, e1y, e1z, e2x, e2y, e2z) =
                (bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az);
            let (px, py, pz) = (-vz * e2y, vz * e2x - vx * e2z, vx * e2y);
            let det = e1x * px + e1y * py + e1z * pz;
            if det.abs() < 1e-9 {
                continue;
            }
            let (inv, tx, ty, tz) = (1. / det, ox - ax, h - ay, oz - az);
            let u = (tx * px + ty * py + tz * pz) * inv;
            if !(0. ..=1.).contains(&u) && !u.is_nan() {
                continue;
            }
            let (qx, qy, qz) = (
                ty * e1z - tz * e1y,
                tz * e1x - tx * e1z,
                tx * e1y - ty * e1x,
            );
            let v = (vx * qx + vz * qz) * inv;
            if v < 0. || u + v > 1. {
                continue;
            }
            let t = (e2x * qx + e2y * qy + e2z * qz) * inv;
            if t < 0. || t > far || best.is_some_and(|best| t >= best) {
                continue;
            }
            let k = ti * 9;
            if a.normal[k] as f64 * vx + a.normal[k + 2] as f64 * vz > -0.3 {
                continue;
            }
            best = Some(t);
        }
    }
    Ok(best)
}

/// First Source mounting of a fresh genuine packet. The caller has authenticated
/// the exact original IPR/roof producer; recorded/manual packets are unchanged.
pub(crate) fn apply_live(parts:&mut super::LiveParts,walls:&crate::traffic_signs::walls::Input,available:usize,control:&impl Control)->Result<([usize;2],u64),MountError>{
    let limits=Limits{bytes:available.min(Limits::default().bytes),..Default::default()};
    let mut b=Budget::controlled(limits,control).map_err(MountError::Data)?;
    let arrays=walls.slots();
    let mounts=[parts.traffic.as_ref(),parts.directions.as_ref()].into_iter().flatten().map(|m|m.mounts.len()).sum::<usize>();
    walls.ready_for_mounts(mounts).map_err(|_|MountError::Data(Error::Provider(crate::sign_placement::ProviderError::Unready)))?;
    let slots=arrays.into_iter().flatten().count();let triangles=arrays.into_iter().flatten().map(|a|a.position.len()/9).sum::<usize>();
    let result=(||->Result<[usize;2],Error>{
        b.bytes(add(parts.retained_bytes(),walls.retained_bytes())?)?;
        b.take(mul(mul(mounts,2)?,add(mul(triangles,12)?,slots)?)?)?;
        let mut moved=[0;2];
        for(i,mesh)in [&mut parts.traffic,&mut parts.directions].into_iter().enumerate(){
            let Some(mesh)=mesh else{continue};
            for m in &mesh.mounts {
                b.take(1)?;let [x,y,z,angle,first,count]=m.map(f64::from);let(dx,dy)=(angle.cos(),angle.sin());let mut found=None;
                for h in [2.1+0.25,2.1+0.55]{b.take(0)?;if let Some(hit)=wall_along(arrays,[x-dx*1.4,y-dy*1.4,z+h,dx,dy,2.8],&mut b)?{let d=hit-1.4;found=Some(found.map_or(d,|old|source_min(old,d)));}}
                let Some(d)=found else{continue};if d.abs()<0.005{continue;}
                if first<0.||count<0.||first.fract()!=0.||count.fract()!=0.||!first.is_finite()||!count.is_finite(){return Err(Error::Invalid);}
                let first=first as usize;let end=add(first,count as usize)?;if end>mesh.position.len(){return Err(Error::Invalid);}
                b.take(end-first)?;
                for p in &mut mesh.position[first..end]{p[0]=(f64::from(p[0])+dx*d)as f32;p[2]=(f64::from(p[2])-dy*d)as f32;}
                moved[i]+=1;
            }
            if moved[i]>0 {mesh.sphere=build::sphere(&mesh.position,&mut b)?;}
        }
        b.take(0)?;Ok(moved)
    })();
    result.map(|m|(m,b.work)).map_err(|e|map_error(e,&b))
}
#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::io::Read;
    #[test]
    fn actual_source_wall_along_thresholds_and_order() {
        let mut raw = Vec::new();
        GzDecoder::new(&include_bytes!("../../../../../tests/fixtures/sign-mount.json.gz")[..])
            .take(64 * 1024 * 1024 + 1)
            .read_to_end(&mut raw)
            .unwrap();
        assert!(raw.len() <= 64 * 1024 * 1024);
        let f: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        let number = |v: &serde_json::Value| match v.as_str() {
            Some("nan") => f64::NAN,
            Some("inf") => f64::INFINITY,
            Some("-inf") => f64::NEG_INFINITY,
            Some("-0") => -0.,
            _ => v.as_f64().unwrap(),
        };
        for c in f["raycases"].as_array().unwrap() {
            let slots = c["slots"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| {
                    if v.is_null() {
                        None
                    } else {
                        let floats = |key: &str| {
                            v[key]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|n| f32::from_bits(n.as_u64().unwrap() as u32))
                                .collect()
                        };
                        Some(WallArrays {
                            position: floats("position"),
                            normal: floats("normal"),
                        })
                    }
                })
                .collect::<Vec<_>>();
            let ray = c["ray"]
                .as_array()
                .unwrap()
                .iter()
                .map(number)
                .collect::<Vec<_>>();
            let mut b = Budget::new(Limits::default()).unwrap();
            let actual = wall_along(
                [slots[0].as_ref(), slots[1].as_ref()],
                ray.try_into().unwrap(),
                &mut b,
            )
            .unwrap();
            let expected = if c["hit"].is_null() {
                None
            } else {
                Some(number(&c["hit"]))
            };
            assert!(
                match (actual, expected) {
                    (Some(a), Some(b)) => a.to_bits() == b.to_bits() || a.is_nan() && b.is_nan(),
                    (None, None) => true,
                    _ => false,
                },
                "{} {actual:?} {expected:?}",
                c["name"]
            );
        }
    }
}
