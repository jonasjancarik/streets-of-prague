//! Same two camera targets serve the exterior mirrors, the cab header and DISP.
//! The eight-way split refreshes one pair per frame. A change of car or view
//! invalidates every strip. We never render the main scene eight times.
use super::{H, MirrorFrame, Views, W};
use crate::tram_service::{ReadyTrams, Surface, cab};
use glam::{DMat4, DVec3, dvec3};

const CHANNELS: [[u32; 4]; 2] = [[4, 1, 8, 7], [2, 3, 5, 6]];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Display {
    #[default]
    Mirrors,
    Quad,
    Pair([u32; 2]),
    Desk(u32),
}
#[derive(Clone, Copy)]
pub(crate) struct Strip {
    pub row: u32,
    pub preserve: bool,
}

pub(crate) struct Plan {
    pub display: Display,
    car: u64,
    cab: DMat4,
    parts: [DMat4; 3],
    trim: [[f64; 2]; 2],
    heated: bool,
    auto: u32,
}

impl ReadyTrams {
    pub(crate) fn cab_plan(&self, cab: DMat4, look: DVec3) -> Option<Plan> {
        let forward = cab.x_axis.truncate().dot(look);
        let up = cab.y_axis.truncate().dot(look);
        if forward < 0.24 {
            return None;
        }
        let rows = &self.frame.input;
        let desk = rows.iter().find(|r| r.draw == cab::DESK)?;
        let aux = desk.instruments[1] as u32;
        let mirror = desk.instruments[5] as u32;
        let selected = mirror >> 20;
        let channels = rows
            .iter()
            .find(|r| r.draw == cab::LEVER && r.id == desk.id)?
            .instruments[5] as u32;
        let auto = channels >> 8;
        let display = if up > 0.192 && (aux & 3) >= 2 {
            if auto == 4 {
                Display::Quad
            } else {
                Display::Pair([channels & 15, (channels >> 4) & 15])
            }
        } else if selected != 0 && (aux & 3) >= 2 {
            Display::Desk(selected)
        } else if forward > 0.936 {
            Display::Mirrors
        } else {
            return None;
        };
        let trim = std::array::from_fn(|s| {
            let v = mirror >> (s * 10);
            [v & 31, (v >> 5) & 31].map(|u| (f64::from(u) - 8.) * 0.024)
        });
        let mut parts = [DMat4::IDENTITY; 3];
        if display != Display::Mirrors {
            for (part, matrix) in parts.iter_mut().enumerate() {
                let row = rows
                    .iter()
                    .find(|r| r.id == desk.id && r.part == part && r.surface == Surface::Body)?;
                *matrix = DMat4::from_cols_array_2d(&row.model);
            }
        }
        Some(Plan {
            display,
            car: desk.id,
            cab,
            parts,
            trim,
            heated: aux & 8 != 0,
            auto,
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
pub(super) struct Vertex {
    position: [f32; 4],
    settings: u32,
}
pub(crate) const SCREEN_BYTES: u64 = (size_of::<Vertex>() * 8) as u64;
impl Views {
    /// Keep a full colour buffer between partial strip updates, including
    /// the multisample surface. The shared depth texture is cleared each pass.
    pub(crate) fn update(
        &mut self,
        plan: &Plan,
        clip: DMat4,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
    ) -> Option<Strip> {
        if self.car != plan.car || self.display != plan.display {
            self.car = plan.car;
            self.display = plan.display;
            self.valid = 0;
            self.next = 0;
        }
        let strip = (self.display == Display::Quad).then(|| {
            let row = self.next;
            let preserve = self.valid > 0;
            self.next = (row + 1) % 4;
            self.valid = (self.valid + 1).min(4);
            Strip { row, preserve }
        });
        let vertices: [Vertex; 8] = std::array::from_fn(|idx| {
            let side = idx / 4;
            let x = (idx % 2) as f64;
            let y = ((idx / 2) % 2) as f64;
            if self.display == Display::Mirrors {
                return Vertex {
                    position: [(x * 2. - 1.) as f32, (1. - y * 2.) as f32, 0., 1.],
                    settings: u32::from(plan.heated) << 24,
                };
            }
            let slot = if matches!(self.display, Display::Desk(_)) {
                2
            } else {
                side
            };
            let (origin, q, [w, h]) = cab::screen(slot);
            let local = origin.as_dvec3()
                + q.as_dquat() * dvec3(0., (0.5 - y) * f64::from(h), (x - 0.5) * f64::from(w));
            let position = (clip * plan.cab * local.extend(1.)).as_vec4().to_array();
            let settings = match self.display {
                Display::Quad => {
                    CHANNELS[side]
                        .iter()
                        .enumerate()
                        .fold(0u32, |a, (j, ch)| a | (*ch << (j * 4)))
                        | (1 << 16)
                        | (self.valid << 17)
                }
                Display::Pair(pair) => pair[side],
                Display::Desk(channel) => channel,
                Display::Mirrors => unreachable!(),
            };
            Vertex {
                position,
                settings: settings | (plan.auto << 20),
            }
        });
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&vertices));
        strip
    }
    pub(crate) fn count(&self) -> usize {
        if matches!(self.display, Display::Desk(_)) {
            1
        } else {
            2
        }
    }
}

impl Plan {
    pub(crate) fn project(&self, origin: [f64; 3], i: usize, strip: Option<Strip>) -> MirrorFrame {
        let channel = match self.display {
            Display::Mirrors => 0,
            Display::Quad => CHANNELS[i][strip.unwrap().row as usize],
            Display::Pair(pair) => pair[i],
            Display::Desk(ch) => ch,
        };
        let (part, position, dir, fov) = match channel {
            // Lens numbering follows the two monitor banks. Three door-side
            // cameras follow their own articulated section around corners.
            1..=3 => {
                let part = channel as usize - 1;
                let x = [4.84, 4.23, 4.78][part];
                (
                    self.parts[part],
                    dvec3(x, 2.77, 1.48),
                    dvec3(-1., -0.53, 0.22),
                    1.18,
                )
            }
            4 => (
                self.parts[0],
                dvec3(4.84, 2.77, -1.48),
                dvec3(-1., -0.42, -0.23),
                1.12,
            ),
            5..=7 => {
                let part = channel as usize - 5;
                let x = [3.17, 4.08, 4.65][part];
                (
                    self.parts[part],
                    dvec3(x, 2.49, -0.39),
                    dvec3(-1., -0.48, 0.18),
                    1.26,
                )
            }
            8 => (
                self.parts[2],
                dvec3(-5.52, 2.4, 0.),
                dvec3(-1., -0.38, 0.),
                1.16,
            ),
            _ => {
                let side = if i == 0 { -1. } else { 1. };
                let [pan, tilt] = self.trim[i];
                (
                    self.cab,
                    dvec3(1.05, 0.68, 0.34 + side * 1.72),
                    dvec3(-1., -0.31 + tilt, side * 0.185 + pan),
                    1.13,
                )
            }
        };
        let eye = part.transform_point3(position);
        let direction = part.transform_vector3(dir);
        let view = DMat4::look_to_rh(eye, direction, DVec3::Y);
        // Pixel aspect on the render target intentionally differs from the
        // physical display. Project to the final panel aspect in all modes.
        let aspect = match self.display {
            Display::Mirrors => W as f64 / H as f64,
            Display::Desk(_) => 0.224 / 0.167,
            _ => 0.228 / 0.16,
        };
        let projection = DMat4::perspective_rh(fov, aspect, 0.09, 115.);
        let vp = projection * view;
        MirrorFrame {
            view_projection: vp.as_mat4().to_cols_array_2d(),
            eye: eye.extend(1.).as_vec4().to_array(),
            projection: projection.as_mat4().to_cols_array_2d(),
            view: view.as_mat4().to_cols_array_2d(),
            origin,
            relative: (vp * DMat4::from_translation(origin.into()))
                .as_mat4()
                .to_cols_array_2d(),
            extent: [W, if strip.is_some() { H / 4 } else { H }],
            plane: 0.,
            texture: glam::Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_way_contains_every_channel_and_uses_each_car() {
        let mut all = CHANNELS.concat();
        all.sort_unstable();
        assert_eq!(all, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let plan = Plan {
            display: Display::Quad,
            car: 7,
            cab: DMat4::IDENTITY,
            parts: [0., -10., -20.].map(|x| DMat4::from_translation(dvec3(x, 0., 0.))),
            trim: [[0.; 2]; 2],
            auto: 4,
            heated: false,
        };
        for (side, channels) in CHANNELS.iter().enumerate() {
            for (row, &ch) in channels.iter().enumerate() {
                let frame = plan.project(
                    [0.; 3],
                    side,
                    Some(Strip {
                        row: row as u32,
                        preserve: false,
                    }),
                );
                assert_eq!(frame.extent, [W, H / 4]);
                let x = frame.eye[0];
                assert!(match ch {
                    3 | 7 | 8 => x < -15.,
                    2 | 6 => (-10. ..-4.).contains(&x),
                    _ => x > 0.,
                });
            }
        }
    }
}
