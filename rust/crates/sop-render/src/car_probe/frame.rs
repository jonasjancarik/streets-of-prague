//! probe.ts's rendered-frame cadence and three completed/working cube roles.
//! No gameplay clock, RNG, world query or visibility selection lives here.
use super::street::Street;
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3};
pub const SIZE: u32 = 128;
pub const FAR: f64 = 150.;
pub const EVERY: u64 = 3;
pub const CUBE_BYTES: u64 = 6 * SIZE as u64 * SIZE as u64 * 8;
pub const FACE_BYTES: u64 = CUBE_BYTES / 6;
pub const CUBES_BYTES: u64 = 3 * CUBE_BYTES;
pub const DEPTH_BYTES: u64 = SIZE as u64 * SIZE as u64 * 4;
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniform {
    pub at: [f32; 4],
    pub fade: [f32; 4],
    pub layers: [u32; 4],
    previous: [f32; 4],
    street: Street,
    previous_street: Street,
}
pub const UNIFORM_BYTES: u64 = std::mem::size_of::<Uniform>() as u64;
const _: () = assert!(UNIFORM_BYTES == 160);
impl Default for Uniform {
    fn default() -> Self {
        Self {
            at: [0.; 4],
            fade: [1., 1.2, 70., 35.],
            layers: [0, 1, 0, 0],
            previous: [0.; 4],
            street: Street::default(),
            previous_street: Street::default(),
        }
    }
}
/// Genuine Source camPos/camGround, supplied by the accepted Native camera and
/// selected support. y is the world height, z is Three's negative map-y.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub(crate) at: [f64; 3],
    pub(crate) epoch: u64,
    pub(crate) on: bool,
    pub(crate) local: bool,
    street: Street,
}
impl Input {
    /// A disable command needs no terrain/camera proof. Its position is never
    /// consumed: State handles Off before any capture/projection operation.
    pub const fn off(epoch: u64) -> Self {
        Self {
            at: [0.; 3],
            epoch,
            on: false,
            local: false,
            street: Street {
                walls: [[0.; 4]; 2],
                limits: [0.; 4],
            },
        }
    }
    pub fn from_source(point: [f64; 2], ground: f64, epoch: u64, on: bool) -> Result<Self> {
        ensure!(
            point.into_iter().chain([ground]).all(f64::is_finite),
            "Source probe current camera/support"
        );
        Ok(Self {
            at: [point[0], ground + 2., -point[1]],
            epoch,
            on,
            local: false,
            street: Street::default(),
        })
    }

    /// Keep a single anchor and pair of walls throughout each six-face cycle.
    pub fn with_street<'a>(
        mut self,
        starting: bool,
        facades: impl Iterator<Item = &'a sop_world::building_close::Source>,
    ) -> Self {
        self.local = true;
        if starting {
            self.street = Street::gather(self.at, facades);
        }
        self
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub layer: u32,
    pub previous: Uniform,
    pub frame: crate::source_mirror::MirrorFrame,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    epoch: Option<u64>,
    tick: u64,
    face: u32,
    done: u64,
    roles: [u32; 3],
    at: [f64; 3],
    street: Street,
    mix: f64,
    pub uniform: Uniform,
}
impl Default for State {
    fn default() -> Self {
        Self {
            epoch: None,
            tick: 0,
            face: 0,
            done: 0,
            roles: [0, 1, 2],
            at: [0.; 3],
            street: Street::default(),
            mix: 1.,
            uniform: Uniform::default(),
        }
    }
}
impl State {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn starts_cube(&self) -> bool {
        self.face == 0 && self.tick.wrapping_add(1).is_multiple_of(EVERY)
    }
    /// Candidate-only mutation. Publish it only after this face was encoded into
    /// the same accepted frame; a refused capture leaves all current roles intact.
    pub fn next(&mut self, input: Input, origin: [f64; 3]) -> Result<Option<Face>> {
        if self.epoch != Some(input.epoch) {
            self.reset();
            self.epoch = Some(input.epoch);
        }
        self.uniform.layers[2] = u32::from(input.local && input.on);
        if !input.on {
            self.uniform.at[3] = 0.;
            self.done = 0;
            self.face = 0;
            return Ok(None);
        }
        self.mix = (self.mix + 1. / (6 * EVERY - 1) as f64).min(1.);
        self.uniform.fade[0] = self.mix as f32;
        self.tick = self.tick.wrapping_add(1);
        if !self.tick.is_multiple_of(EVERY) {
            return Ok(None);
        }
        if self.face == 0 {
            self.at = input.at;
            self.street = input.street;
        }
        let face = Face {
            // The sixth face still sees the previous pair before publication.
            previous: self.uniform,
            layer: self.roles[2] * 6 + self.face,
            frame: cube_frame(self.at, self.face, origin)?,
        };
        self.face += 1;
        if self.face == 6 {
            self.face = 0;
            self.roles = [self.roles[2], self.roles[0], self.roles[1]];
            self.done = self.done.saturating_add(1);
            // The previous cube still contributes during the crossfade. Each
            // lookup must use the origin that its own six faces were drawn from.
            self.uniform.previous = self.uniform.at;
            self.uniform.previous_street = self.uniform.street;
            self.uniform.street = self.street;
            self.uniform.at = [
                self.at[0] as f32,
                self.at[1] as f32,
                self.at[2] as f32,
                if self.done > 1 { 1. } else { 0. },
            ];
            self.uniform.layers = [
                self.roles[0],
                if self.done > 1 {
                    self.roles[1]
                } else {
                    self.roles[0]
                },
                u32::from(input.local),
                0,
            ];
            self.mix = 0.;
            self.uniform.fade[0] = 0.;
        }
        Ok(Some(face))
    }
    pub fn is_reset(&self) -> bool {
        self.epoch.is_none()
    }
    pub fn projected_walls(&self) -> usize {
        if self.uniform.layers[2] == 0 || self.uniform.at[3] < 0.5 {
            return 0;
        }
        self.uniform
            .street
            .walls
            .iter()
            .filter(|wall| wall[2] > 0.)
            .count()
    }
    pub fn completed(&self) -> u64 {
        self.done
    }
    pub fn capture_anchor(&self) -> Option<[f64; 2]> {
        (self.face != 0).then_some([self.at[0], -self.at[2]])
    }
    pub fn next_face(&self) -> u32 {
        self.face
    }
}
fn cube_frame(
    at: [f64; 3],
    face: u32,
    origin: [f64; 3],
) -> Result<crate::source_mirror::MirrorFrame> {
    ensure!(
        face < 6 && at.into_iter().chain(origin).all(f64::is_finite),
        "Source probe cube face camera"
    );
    // Pinned Three CubeCamera WebGPUCoordinateSystem, paired with the Source
    // CubeTextureNode x-negation at the sampler. Keep authored face order.
    let directions = [
        DVec3::NEG_X,
        DVec3::X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ];
    let ups = [
        DVec3::NEG_Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
        DVec3::NEG_Y,
        DVec3::NEG_Y,
    ];
    let eye = DVec3::from_array(at);
    let view = DMat4::look_at_rh(eye, eye + directions[face as usize], ups[face as usize]);
    let mut projection = DMat4::perspective_rh(std::f64::consts::FRAC_PI_2, 1., 0.5, FAR);
    // Three CubeCamera deliberately uses fov=-90: both projection axes flip.
    projection.x_axis.x = -projection.x_axis.x;
    projection.y_axis.y = -projection.y_axis.y;
    let vp = projection * view;
    let matrix = |m: DMat4| m.as_mat4().to_cols_array_2d();
    Ok(crate::source_mirror::MirrorFrame {
        view_projection: matrix(vp),
        eye: [at[0] as f32, at[1] as f32, at[2] as f32, 1.],
        texture: [[0.; 4]; 4],
        plane: at[1] - 2.,
        extent: [SIZE, SIZE],
        projection: matrix(projection),
        view: matrix(view),
        relative: matrix(vp * DMat4::from_translation(DVec3::from_array(origin))),
        origin,
    })
}

#[test]
fn street_projection_tracks_each_completed_cube_and_skips_intermediate_scans() {
    let mut state = State::default();
    let mut scans = 0;
    for tick in 1..=54 {
        let mut input = Input::from_source([tick as f64, -1.], 0., 1, true).unwrap();
        input.local = true;
        if state.starts_cube() {
            scans += 1;
            input.street.walls[0] = [1., 0., tick as f32, 12.];
        }
        let face = state.next(input, [0.; 3]).unwrap();
        if tick == 54 {
            let previous = face.unwrap().previous;
            assert_eq!(previous.at[0], 21.);
            assert_eq!(previous.previous[0], 3.);
            assert_eq!(previous.previous_street.walls[0][2], 3.);
        }
    }
    assert_eq!(scans, 3);
    assert_eq!(state.uniform.at[0], 39.);
    assert_eq!(state.uniform.previous[0], 21.);
    assert_eq!(state.uniform.street.walls[0][2], 39.);
    assert_eq!(state.uniform.previous_street.walls[0][2], 21.);
    assert_eq!(state.uniform.layers[2], 1);
    assert_eq!(state.projected_walls(), 1);
    state
        .next(Input::from_source([0.; 2], 0., 1, true).unwrap(), [0.; 3])
        .unwrap();
    assert_eq!(state.uniform.layers[2], 0);
    assert_eq!(state.projected_walls(), 0);
    state.next(Input::off(2), [0.; 3]).unwrap();
    assert_eq!(state.uniform.street, Street::default());
}

#[cfg(test)]
pub(crate) fn assert_source_rules() {
    let mut state = State::default();
    let mut layers = Vec::new();
    for tick in 1..=36 {
        let input = Input::from_source([f64::from(tick), -20.], 3., 7, true).unwrap();
        let face = state.next(input, [2., 3., 4.]).unwrap();
        assert_eq!(face.is_some(), tick % 3 == 0);
        if let Some(face) = face {
            layers.push(face.layer);
            assert_eq!(face.frame.extent, [128, 128]);
            assert_eq!(face.frame.eye[1], 5.);
            assert_eq!(face.frame.eye[0], if tick <= 18 { 3. } else { 21. });
        }
        assert_eq!(state.uniform.at[3] > 0.5, tick >= 36);
        if (3..18).contains(&tick) || (21..36).contains(&tick) {
            assert_eq!(
                state.capture_anchor(),
                Some([if tick <= 18 { 3. } else { 21. }, -20.])
            );
        } else {
            assert_eq!(state.capture_anchor(), None);
        }
    }
    assert_eq!(layers, [12, 13, 14, 15, 16, 17, 6, 7, 8, 9, 10, 11]);
    assert_eq!(state.completed(), 2);
    assert_eq!(state.uniform.layers, [1, 2, 0, 0]);
    assert_eq!(state.uniform.fade, [0., 1.2, 70., 35.]);
    let mut third = state;
    for tick in 37..=54 {
        if let Some(face) = third
            .next(Input::from_source([0., 0.], 0., 7, true).unwrap(), [0.; 3])
            .unwrap()
        {
            assert_eq!(face.previous.layers, [1, 2, 0, 0]);
            assert_eq!(face.previous.at[3], 1.);
            assert_eq!(face.layer, tick / 3 - 13);
            if tick == 54 {
                assert_eq!(face.previous.fade[0], 1.);
                assert_eq!(third.uniform.layers, [0, 1, 0, 0]);
                assert_eq!(third.uniform.fade[0], 0.);
            }
        }
    }
    assert_eq!(third.completed(), 3);
    let before = state;
    let mut unpublished = state;
    assert!(
        unpublished
            .next(Input::from_source([0., 0.], 0., 7, true).unwrap(), [0.; 3])
            .unwrap()
            .is_none()
    );
    assert_eq!(state.uniform, before.uniform);
    assert_eq!(state.tick, before.tick);
    let roles = state.roles;
    let tick = state.tick;
    state
        .next(Input::from_source([0., 0.], 0., 7, false).unwrap(), [0.; 3])
        .unwrap();
    assert_eq!(state.uniform.at[3], 0.);
    assert_eq!(state.completed(), 0);
    assert_eq!(state.roles, roles);
    assert_eq!(state.tick, tick);
    state
        .next(Input::from_source([0., 0.], 0., 8, true).unwrap(), [0.; 3])
        .unwrap();
    assert_eq!(state.tick, 1);
    assert_eq!(state.roles, [0, 1, 2]);
    assert_eq!(state.uniform.at[3], 0.);
    for face in 0..6 {
        let f = cube_frame([10., 5., 20.], face, [2., 3., 4.]).unwrap();
        assert!(f.view_projection.into_iter().flatten().all(f32::is_finite));
    }
    assert_eq!(CUBES_BYTES, 2_359_296);
    assert_eq!(DEPTH_BYTES, 65_536);
    assert_eq!(UNIFORM_BYTES, 160);
    assert!(Input::from_source([f64::NAN, 0.], 0., 1, true).is_err());
}
