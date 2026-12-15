use super::*;
/// One mapped head (standing or carried by its detached pole). Root includes source heading, not lamp offsets.
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub root: [[f64; 4]; 4],
    pub phase: sop_core::signals::Light,
    pub walk: bool,
    pub down: bool,
    pub key: u64,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Packed {
    relative: [[f32; 4]; 4],
    world: [f32; 4],
    flags: [u32; 4],
}
const _: () = assert!(size_of::<Packed>() == 96);
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Uniform {
    projection: [[f32; 4]; 4],
    controls: [u32; 4],
}
const _: () = assert!(size_of::<Uniform>() == 80);
/// Immutable actual camera/settings/time snapshot; this bank never advances phases.
pub struct Frame {
    pub(super) uniform: Uniform,
    pub(super) camera: crate::CameraUniform,
    pub(super) eye: glam::DVec3,
    pub(super) street: bool,
    pub(super) time: f64,
}
impl Frame {
    pub fn new(
        camera: sop_core::Camera,
        aspect: f32,
        street: bool,
        wear: f32,
        time: f64,
    ) -> Result<Self> {
        ensure!(
            time.is_finite() && (0.0..604800.).contains(&time),
            "signal time outside actual weekly clock"
        );
        ensure!(
            wear.is_finite() && (0.0..=1.).contains(&wear),
            "signal wear outside source setting"
        );
        ensure!(
            aspect.is_finite()
                && aspect > 0.
                && camera
                    .eye
                    .into_iter()
                    .chain(camera.target)
                    .chain(camera.up)
                    .all(f64::is_finite)
                && camera.fov.is_finite()
                && camera.fov > 0.
                && camera.fov < 180.
                && camera.near.is_finite()
                && camera.near > 0.
                && camera.near < 4000.,
            "invalid signal camera"
        );
        let eye = glam::DVec3::from_array(camera.eye);
        let forward = glam::DVec3::from_array(camera.target) - eye;
        ensure!(
            forward.length_squared() > 0. && forward.cross(camera.up.into()).length_squared() > 0.,
            "degenerate signal camera"
        );
        let (p, mut v) = camera.matrices(aspect);
        let absolute = crate::CameraUniform::new(camera, aspect);
        v.w_axis = glam::DVec4::W;
        let relative = (p * v).as_mat4();
        ensure!(
            relative.is_finite()
                && bytemuck::cast_slice::<_, f32>(std::slice::from_ref(&absolute))
                    .iter()
                    .all(|v| v.is_finite()),
            "nonfinite signal camera matrix"
        );
        Ok(Self {
            uniform: Uniform {
                projection: relative.to_cols_array_2d(),
                controls: [0, 0, u32::from(street), wear.to_bits()],
            },
            camera: absolute,
            eye,
            street,
            time,
        })
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub heads: usize,
    pub cars: usize,
    pub walks: usize,
    pub street: bool,
    pub time: f64,
    /// Actual logical queue writes from the last successful update (not GPU cost).
    pub upload_bytes: u64,
    pub upload_writes: u32,
    /// Source packet order, first eight only; not a complete visibility catalogue.
    pub keys: [u64; 8],
}
#[derive(Clone, Copy)]
struct Tagged {
    pose: Packed,
    key: u64,
    walk: bool,
}
pub(super) struct Staging {
    scratch: Vec<Tagged>,
    pub poses: Vec<Packed>,
    keys: Vec<u64>,
    pub uniform: Uniform,
    pub camera: crate::CameraUniform,
    pub status: Status,
}
impl Staging {
    pub fn new() -> Self {
        Self {
            scratch: Vec::with_capacity(MAX_HEADS),
            poses: Vec::with_capacity(MAX_HEADS),
            keys: Vec::with_capacity(MAX_HEADS),
            uniform: bytemuck::Zeroable::zeroed(),
            camera: bytemuck::Zeroable::zeroed(),
            status: Status::default(),
        }
    }
    /// Stage into bounded scratch first: rejection cannot alter the published packet.
    pub fn prepare(
        &mut self,
        f: &Frame,
        instances: impl IntoIterator<Item = Instance>,
    ) -> Result<std::ops::Range<usize>> {
        self.scratch.clear();
        self.keys.clear();
        for i in instances {
            ensure!(
                self.scratch.len() < MAX_HEADS,
                "signal head capacity exceeded"
            );
            ensure!(
                i.root.iter().flatten().all(|v| v.is_finite()),
                "nonfinite signal head root"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.root);
            let x = m.x_axis;
            let y = m.y_axis;
            let z = m.z_axis;
            ensure!(
                (i.down || (y == glam::DVec4::Y && x.y == 0. && z.y == 0.))
                    && y.w == 0.
                    && (y.length_squared() - 1.).abs() < 1e-12
                    && y.dot(x).abs() < 1e-12
                    && y.dot(z).abs() < 1e-12
                    && x.w == 0.
                    && z.w == 0.
                    && m.w_axis.w == 1.
                    && (x.length_squared() - 1.).abs() < 1e-12
                    && (z.length_squared() - 1.).abs() < 1e-12
                    && x.dot(z).abs() < 1e-12
                    && (x.truncate().cross(y.truncate()).dot(z.truncate()) - 1.).abs() < 1e-12
                    && m.w_axis.truncate().abs().max_element() <= 600000.,
                "signal root must be a rigid transform with upright standing heads"
            );
            let origin = m.w_axis.truncate();
            let mut relative = m;
            relative.w_axis = (origin - f.eye).extend(1.);
            let packed = Packed {
                relative: relative.as_mat4().to_cols_array_2d(),
                world: origin.as_vec3().extend(1.).to_array(),
                flags: [u32::from(i.phase.code()), u32::from(i.walk), u32::from(i.down), 0],
            };
            self.scratch.push(Tagged {
                pose: packed,
                key: i.key,
                walk: i.walk,
            });
            self.keys.push(i.key);
        }
        self.keys.sort_unstable();
        ensure!(
            !self.keys.windows(2).any(|p| p[0] == p[1]),
            "duplicate signal head identity"
        );
        let cars = self.scratch.iter().filter(|p| !p.walk).count();
        let mut status = Status {
            heads: self.scratch.len(),
            cars,
            walks: self.scratch.len() - cars,
            street: f.street,
            time: f.time,
            ..Default::default()
        };
        // As in signals.ts mark(), merge changed slots into one queue write.
        // Compare the actual packed bytes, including camera-relative movement,
        // new cohort order and fallen poles. All rejection paths are above.
        let mut first = MAX_HEADS;
        let mut end = 0;
        let mut index = 0;
        for walk in [false, true] {
            for p in self.scratch.iter().filter(|p| p.walk == walk) {
                if index < status.keys.len() {
                    status.keys[index] = p.key;
                }
                if let Some(old) = self.poses.get_mut(index) {
                    if bytemuck::bytes_of(old) == bytemuck::bytes_of(&p.pose) {
                        index += 1;
                        continue;
                    }
                    *old = p.pose;
                } else {
                    self.poses.push(p.pose);
                }
                first = first.min(index);
                index += 1;
                end = index;
            }
        }
        self.poses.truncate(index);
        self.uniform = f.uniform;
        self.uniform.controls[0] = cars as u32;
        self.uniform.controls[1] = status.walks as u32;
        self.camera = f.camera;
        self.status = status;
        Ok(first.min(end)..end)
    }
    pub fn cpu_bytes(&self) -> usize {
        size_of::<Self>()
            + self.scratch.capacity() * size_of::<Tagged>()
            + self.poses.capacity() * size_of::<Packed>()
            + self.keys.capacity() * 8
    }
}
