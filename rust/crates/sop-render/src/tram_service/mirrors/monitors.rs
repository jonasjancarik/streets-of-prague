//! Same two camera targets serve the exterior mirrors, the cab header and DISP.
//! The eight-way split refreshes one pair per frame. A change of car or view
//! invalidates every strip. We never render the main scene eight times.
use super::{H, MirrorFrame, Views, W, optics::Lens};
use crate::tram_service::cab::wing;
use crate::tram_service::{ReadyTrams, Surface, cab};
use glam::{DMat4, DVec3, dvec3};

// Read left to right, row by row, from the two AUTO4 screens in the in-service
// photograph (see docs/tram-15t-references.md, overhead monitors).
const CHANNELS: [[u32; 4]; 2] = [[4, 1, 5, 6], [2, 3, 7, 8]];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Display {
    #[default]
    Mirrors,
    Wing(usize),
    Quad,
    Pair([u32; 2]),
    Desk(u32),
    // Row 0 in both targets holds the two insets. The desk image
    // occupies row 1 in the first target only.
    RoadPreview(u32),
}
impl Display {
    pub(crate) fn insets(self) -> bool {
        matches!(self, Self::Mirrors | Self::RoadPreview(_))
    }

    fn rows(self) -> u32 {
        match self {
            Self::Quad => 4,
            Self::RoadPreview(_) => 2,
            _ => 1,
        }
    }

    // The pair of mirrors always samples one instant. On entering preview
    // we also need the selected channel in this very frame, otherwise
    // the speedometer flashes through the video when a glance ends.
    // Reuse the lower half of target zero after writing both upper halves.
    pub(crate) fn projections(
        self,
        strip: Option<Strip>,
    ) -> impl Iterator<Item = (usize, Option<Strip>)> {
        let pair = !matches!(self, Self::Desk(_) | Self::Wing(_))
            && !(matches!(self, Self::RoadPreview(_)) && strip.is_some_and(|s| s.row == 1));
        let prime = matches!(self, Self::RoadPreview(_)) && strip.is_some_and(|s| !s.preserve);
        [
            Some((0, strip)),
            pair.then_some((1, strip)),
            prime.then_some((
                0,
                Some(Strip {
                    row: 1,
                    preserve: true,
                }),
            )),
        ]
        .into_iter()
        .flatten()
    }

    fn refresh(self, next: &mut u32, valid: &mut u32) -> Option<Strip> {
        let n = self.rows();
        if n == 1 {
            return None;
        }
        let row = *next;
        let preserve = *valid > 0;
        *next = (row + 1) % n;
        *valid = if matches!(self, Self::RoadPreview(_)) {
            2
        } else {
            (*valid + 1).min(n)
        };
        Some(Strip { row, preserve })
    }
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
    water: u32,
    clock: u32,
    // Programme, intensity and F-page flag, copied from the lever pose.
    controls: u32,
}

fn exterior_display(forward: f64, up: f64, lateral: f64, fov: f64) -> Option<Display> {
    // Compact blind-spot aids only in the normal road view. Do not cover
    // the left controls or mirror pad when reading the LCD close up.
    if forward > 0.936 && up > -(cab::view::DIP + 0.025).sin() && fov >= 47. {
        return Some(Display::Mirrors);
    }
    let side = usize::from(lateral > 0.);
    let axis = (wing(side, 0.5, 0.5) - cab::view::SEATED).normalize();
    let alignment = axis.dot(dvec3(forward, up, lateral));
    let threshold = (fov.to_radians() * 0.8 + 0.07).min(0.865).cos();
    (alignment > threshold && lateral.abs() > 0.34).then_some(Display::Wing(side))
}

fn overhead(channels: u32) -> Option<Display> {
    let programme = (channels >> 8) & 7;
    let level = (channels >> 11) & 7;
    if level == 0 {
        // The bezels already contain dark glass. Blank both screens
        // without rendering two secondary views just to tint them black.
        None
    } else if programme == 4 {
        Some(Display::Quad)
    } else {
        Some(Display::Pair([channels & 15, (channels >> 4) & 15]))
    }
}

/// U11. The camera symbols on the schematic indicate the current
/// overhead programme even when the player looks down at the gauges.
pub(crate) fn camera_mask(channels: u32) -> u32 {
    match overhead(channels) {
        Some(Display::Quad) => 0xff,
        Some(Display::Pair(pair)) => pair
            .into_iter()
            .filter(|c| (1..=8).contains(c))
            .fold(0, |mask, c| mask | (1 << (c - 1))),
        _ => 0,
    }
}

impl ReadyTrams {
    pub(crate) fn cab_plan(&self, cab: DMat4, look: DVec3, fov: f64) -> Option<Plan> {
        let forward = cab.x_axis.truncate().dot(look);
        let up = cab.y_axis.truncate().dot(look);
        let lateral = cab.z_axis.truncate().dot(look);
        if forward < -0.32 {
            return None;
        }
        let rows = &self.frame.input;
        let desk = rows.iter().find(|r| r.draw == cab::DESK)?;
        let aux = desk.instruments[1] as u32;
        let selected = desk.instruments[5] as u32;
        let lever = rows
            .iter()
            .find(|r| r.draw == cab::LEVER && r.id == desk.id)?;
        let channels = lever.instruments[5] as u32;
        let display = if up > 0.192 && forward > 0.24 && lateral.abs() < 0.64 && (aux & 3) >= 2 {
            overhead(channels)?
        } else if selected != 0 && (aux & 3) >= 2 && forward > 0.67 {
            if exterior_display(forward, up, lateral, fov) == Some(Display::Mirrors) {
                Display::RoadPreview(selected)
            } else {
                Display::Desk(selected)
            }
        } else {
            exterior_display(forward, up, lateral, fov)?
        };
        // The motors move between detents. Sample their continuous pose,
        // keeping passenger visibility and the displayed image in step.
        let trim = [desk, lever]
            .map(|r| [r.opening, r.aft_opening].map(|u| (f64::from(u) - 0.5) * 16. * 0.024));
        let mut parts = [DMat4::IDENTITY; 3];
        if !matches!(display, Display::Mirrors | Display::Wing(_)) {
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
            water: (channels >> 15) & 63,
            clock: (desk.instruments[3] * 32.) as u32 & 511,
            controls: (channels >> 8) & 127,
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Zeroable, bytemuck::Pod)]
pub(super) struct Vertex {
    position: [f32; 4],
    settings: u32,
    eye: [f32; 4],
    span: [f32; 2],
    aperture: [f32; 3],
}
pub(crate) const SCREEN_BYTES: u64 = (size_of::<Vertex>() * 12) as u64;
impl Views {
    /// Keep a full colour buffer between partial strip updates, including
    /// the multisample surface. The shared depth texture is cleared each pass.
    pub(crate) fn update(
        &mut self,
        plan: &Plan,
        origin: [f64; 3],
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
        let strip = self.display.refresh(&mut self.next, &mut self.valid);
        let preview = matches!(self.display, Display::RoadPreview(_));
        let mirrors = self.display.insets() || matches!(self.display, Display::Wing(_));
        // The large and inset views must sample the very same rays.
        let mut glass = [Vertex::default(); 2];
        let mut openings = [[DVec3::ZERO; 2]; 2];
        if mirrors {
            for (index, v) in glass.iter_mut().enumerate().take(self.count()) {
                let mount = if let Display::Wing(side) = self.display {
                    side
                } else {
                    index
                };
                let lens = plan.lens(origin, mount);
                openings[index] = lens.aperture;
                v.settings = plan.mirror_glass(mount) | (u32::from(preview) << 8);
                v.eye = lens.eye.extend(lens.normal_y).as_vec4().to_array();
                v.span = lens.span.as_vec2().to_array();
            }
        }
        let corner = |idx: usize| {
            let side = idx / 4;
            let x = (idx % 2) as f64;
            let y = ((idx / 2) % 2) as f64;
            if mirrors && side < 2 {
                let (index, position) = if let Display::Wing(mount) = self.display {
                    let face = wing(mount, x, y);
                    (0, (clip * plan.cab * face.extend(1.)).as_vec4().to_array())
                } else {
                    (side, [(x * 2. - 1.) as f32, (1. - y * 2.) as f32, 0., 1.])
                };
                let [across, up] = openings[index];
                let aperture = across * (2. * x - 1.) + up * (1. - 2. * y);
                return Vertex {
                    position,
                    aperture: aperture.as_vec3().to_array(),
                    ..glass[index]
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
                Display::RoadPreview(channel) => channel | (1 << 28),
                Display::Mirrors | Display::Wing(_) => unreachable!(),
            };
            Vertex {
                position,
                settings: settings | (plan.controls << 20) | (u32::from(slot == 2) << 27),
                ..Vertex::default()
            }
        };
        // At the LCD refresh keep the last pair's optical rays together
        // with their image, even while the glass motors are moving.
        let first = if preview && strip.is_some_and(|s| s.row == 1) {
            8
        } else {
            0
        };
        let end = if preview { 12 } else { 4 * self.count() };
        let mut vertices = [Vertex::default(); 12];
        for i in first..end {
            vertices[i] = corner(i);
        }
        queue.write_buffer(
            buffer,
            (first * size_of::<Vertex>()) as u64,
            bytemuck::cast_slice(&vertices[first..end]),
        );
        strip
    }
    pub(crate) fn count(&self) -> usize {
        if matches!(self.display, Display::Desk(_) | Display::Wing(_)) {
            1
        } else {
            2
        }
    }
}

impl Plan {
    fn lens(&self, origin: [f64; 3], side: usize) -> Lens {
        let observer = self.cab.inverse().transform_point3(origin.into());
        Lens::new(side, self.trim[side], observer)
    }

    /// A zero low byte selects the mirror fragment. Bit 8 selects a half-height image.
    fn mirror_glass(&self, side: usize) -> u32 {
        (self.water << 16) | ((side as u32) << 22) | (self.clock << 23)
    }

    /// A single pose publication can be drawn repeatedly between ticks.
    /// Include every strip of AUTO4 so advancing the strip at draw time
    /// cannot remove people from a camera looking away from the driver.
    pub(crate) fn people_views(
        &self,
        origin: [f64; 3],
        radius: f32,
    ) -> [Option<crate::SphereFrustum>; 8] {
        let n = match self.display {
            Display::Quad => 8,
            Display::RoadPreview(_) => 3,
            Display::Wing(_) | Display::Desk(_) => 1,
            Display::Pair([a, b]) if a == b => 1,
            _ => 2,
        };
        std::array::from_fn(|i| {
            (i < n).then(|| {
                let strip = (self.display.rows() > 1).then_some(Strip {
                    row: (i / 2) as u32,
                    preserve: false,
                });
                // Visibility uses only the same view-projection, independent of AA.
                let lens = self.project(origin, i % 2, strip, [W, H]);
                crate::SphereFrustum::new(lens.view_projection, radius)
            })
        })
    }

    pub(crate) fn project(
        &self,
        origin: [f64; 3],
        i: usize,
        strip: Option<Strip>,
        [w, h]: [u32; 2],
    ) -> MirrorFrame {
        let i = if let Display::Wing(side) = self.display {
            side
        } else {
            i
        };
        let channel = match self.display {
            Display::Mirrors | Display::Wing(_) => 0,
            Display::Quad => CHANNELS[i][strip.unwrap().row as usize],
            Display::Pair(pair) => pair[i],
            Display::Desk(ch) => ch,
            Display::RoadPreview(ch) => {
                if strip.unwrap().row == 0 {
                    0
                } else {
                    ch
                }
            }
        };
        let mut mirror_aspect = 1.;
        let mut near = 0.09;
        let (part, position, dir, fov) = match channel {
            // Lens numbering follows the two monitor banks. Three door-side
            // cameras follow their own articulated section around corners.
            1..=3 => {
                let part = channel as usize - 1;
                let x = [4.21, 4.23, 4.78][part];
                (
                    self.parts[part],
                    dvec3(x, 2.77, 1.39),
                    dvec3(-1., -0.53, 0.49),
                    1.18,
                )
            }
            4 => (
                self.parts[0],
                dvec3(4.21, 2.77, -1.39),
                dvec3(-1., -0.48, -0.65),
                1.12,
            ),
            // 5L sits above the nose on the DPP diagram. The wide, steep
            // view covers the ground hidden behind the sill (ČVUT fig. 41).
            5 => (
                self.parts[0],
                dvec3(5.26, 2.83, 0.),
                dvec3(1., -1.23, 0.),
                1.54,
            ),
            6..=8 => {
                let part = channel as usize - 6;
                // Stay between the two ceiling strips, above the aisle.
                // All three lenses point down their own articulated section.
                let x = [3.15, 4.17, 4.71][part];
                (
                    self.parts[part],
                    dvec3(x, 2.78, 0.12),
                    dvec3(-1., -0.50, -0.012),
                    1.17,
                )
            }
            _ => {
                let lens = self.lens(origin, i);
                mirror_aspect = lens.span.x / lens.span.y;
                near = lens.near;
                (self.cab, lens.viewpoint, lens.axis, 2. * lens.span.y.atan())
            }
        };
        let eye = part.transform_point3(position);
        let direction = part.transform_vector3(dir);
        let up = if channel == 0 {
            part.y_axis.truncate().normalize()
        } else {
            DVec3::Y
        };
        let view = DMat4::look_to_rh(eye, direction, up);
        // CCTV covers its panel. A mirror only samples the curved footprint
        // inside the larger rectangular cone captured by the rear pass.
        let aspect = match self.display {
            Display::Mirrors | Display::Wing(_) => mirror_aspect,
            Display::RoadPreview(_) if channel == 0 => mirror_aspect,
            Display::Desk(_) | Display::RoadPreview(_) => 0.224 / 0.167,
            _ => 0.228 / 0.16,
        };
        let projection = DMat4::perspective_rh(fov, aspect, near, 115.);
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
            extent: [w, h / self.display.rows()],
            plane: 0.,
            texture: glam::Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn head_checks_follow_the_mounted_mirrors_but_zoom_leaves_the_lcd_clear() {
        assert_eq!(
            exterior_display(cab::view::DIP.cos(), -cab::view::DIP.sin(), 0., 55.),
            Some(Display::Mirrors)
        );
        assert_eq!(exterior_display(0.995, -0.1, 0., 22.), None);
        assert_eq!(exterior_display(0.96, -0.28, 0., 55.), None);
        for side in 0..2 {
            let d = (wing(side, 0.5, 0.5) - cab::view::SEATED).normalize();
            assert_eq!(
                exterior_display(d.x, d.y, d.z, 26.),
                Some(Display::Wing(side))
            );
            assert!(wing(side, 0., 0.).y > wing(side, 0., 1.).y);
            assert!(wing(side, 0., 0.).z < wing(side, 1., 0.).z);
        }
    }

    #[test]
    fn mirrors_share_the_glass_anchor_and_follow_the_eye_on_a_grade() {
        let car = DMat4::from_translation(dvec3(-4421., 11., -1371.))
            * DMat4::from_rotation_y(1.37)
            * DMat4::from_rotation_z(0.073);
        let mut plan = Plan {
            display: Display::Mirrors,
            car: 3,
            cab: car,
            parts: [car; 3],
            trim: [[0.; 2]; 2],
            controls: 0,
            water: 0,
            clock: 0,
        };
        for side in 0..2 {
            let mount = wing(side, 0.5, 0.5);
            let world = car.transform_point3(mount);
            let sign = if side == 0 { -1. } else { 1. };
            for [pan, tilt] in [[0., 0.], [-0.17, 0.08], [0.12, -0.17]] {
                plan.trim[side] = [pan, tilt];
                let aim = dvec3(-1., -0.231 + tilt, sign * 0.105 + pan).normalize();
                let mut high = None;
                for y in [-0.04, 0., 0.04] {
                    let head = cab::view::SEATED + DVec3::Y * y;
                    let origin = car.transform_point3(head).to_array();
                    let rear = plan.project(origin, side, None, [W, H]);
                    let eye = glam::Vec4::from_array(rear.eye).truncate().as_dvec3();
                    let axis = car.transform_vector3(plan.lens(origin, side).axis);
                    let back = world - eye;
                    assert!(back.dot(axis) > 0.5 && back.cross(axis).length() < 0.00055);
                    let clip = glam::Mat4::from_cols_array_2d(&rear.relative).as_dmat4();
                    let at = clip.project_point3(world - DVec3::from(origin));
                    assert!(at.truncate().length() < 1e-5 && (0.0..1.0).contains(&at.z));
                    let view = glam::Mat4::from_cols_array_2d(&rear.view).as_dmat4();
                    let beam = car
                        .inverse()
                        .transform_vector3(view.inverse().transform_vector3(-DVec3::Z));
                    if y == 0. {
                        assert!(beam.distance(aim) < 1e-6);
                    }
                    // Raising the driver's eye directs the ray downwards.
                    if let Some(prev) = high {
                        assert!(beam.y < prev);
                    }
                    high = Some(beam.y);
                    let bisector = (beam + (head - mount).normalize()).normalize();
                    let normal = cab::mirror_plane(side, [pan, tilt]).1;
                    assert!(normal.distance(bisector) < 1e-6);
                    plan.display = Display::Wing(side);
                    let enlarged = plan.project(origin, 0, None, [W, H]);
                    plan.display = Display::Mirrors;
                    assert_eq!(enlarged.view, rear.view);
                    assert_eq!(enlarged.projection, rear.projection);
                }
            }
            plan.trim[side] = [0.; 2];
            let observer = car.transform_point3(cab::view::SEATED).to_array();
            let cull = plan.people_views(observer, 0.);
            let rear = plan.project(observer, side, None, [W, H]);
            let clip = glam::Mat4::from_cols_array_2d(&rear.relative).as_dmat4();
            for back in [2., 6., 14., 27.] {
                let passenger = car.transform_point3(mount + dvec3(-back, -0.93, sign * 0.57));
                assert!(
                    cull[side]
                        .unwrap()
                        .intersects(passenger.extend(1.).as_vec4())
                );
                let at = clip.project_point3(passenger - DVec3::from(observer));
                assert!(at.x.abs() < 1. && at.y.abs() < 1., "passenger {at:?}");
            }
        }
    }

    #[test]
    fn schematic_marks_the_same_feeds_as_the_live_monitors() {
        let half = 2 << 11;
        for l in 1..=8 {
            for r in 1..=8 {
                let plan = l | r << 4;
                assert_eq!(camera_mask(plan), 0);
                assert_eq!(camera_mask(plan | half | (4 << 8)), 0xff);
                for m in 0..=3 {
                    let visible = camera_mask(plan | half | (m << 8));
                    for i in 1..=8 {
                        assert_eq!(visible & (1 << (i - 1)) != 0, i == r || i == l);
                    }
                }
            }
        }
        assert_eq!(camera_mask(half), 0);
    }

    #[test]
    fn disabled_header_never_uses_a_camera_target() {
        for menu in [0, 1 << 14] {
            for mode in 0..=4 {
                let plan = 7 | (2 << 4) | (mode << 8) | menu;
                assert_eq!(overhead(plan), None);
                for level in 1..=4 {
                    assert_eq!(
                        overhead(plan | (level << 11)),
                        Some(if mode == 4 {
                            Display::Quad
                        } else {
                            Display::Pair([7, 2])
                        })
                    );
                }
            }
        }
        assert_eq!(
            exterior_display(0.995, -0.1, 0., 55.),
            Some(Display::Mirrors)
        );
    }

    #[test]
    fn lens_five_resolves_the_hidden_zone_in_front_on_both_monitors() {
        let front = DMat4::from_translation(dvec3(-4438., 14.5, -1371.))
            * DMat4::from_rotation_y(1.245)
            * DMat4::from_rotation_z(-0.035);
        let mut plan = Plan {
            display: Display::Pair([5, 5]),
            car: 7,
            cab: front,
            parts: [front, DMat4::IDENTITY, DMat4::IDENTITY],
            trim: [[0.; 2]; 2],
            controls: 0,
            water: 0,
            clock: 0,
        };
        let origin = front.w_axis.truncate();
        plan.display = Display::Quad;
        let split = plan.people_views(origin.to_array(), 0.);
        assert!(split.iter().all(Option::is_some));
        let waiting = front.transform_point3(dvec3(5.425, 0., 0.));
        assert!(split[4].unwrap().intersects(waiting.extend(1.).as_vec4()));
        plan.display = Display::Pair([5, 5]);
        for screen in 0..3 {
            if screen == 2 {
                plan.display = Display::Desk(5);
            }
            let lenses = plan.people_views(origin.to_array(), 0.);
            assert_eq!(lenses.iter().flatten().count(), 1);
            let frame = plan.project(origin.to_array(), screen % 2, None, [W, H]);
            let clip = glam::Mat4::from_cols_array_2d(&frame.relative).as_dmat4();
            // The first three points are the tops of the rods in table
            // 10. Include the rails and the feet directly at the bumper.
            for (d, y) in [(0.05, 1.60), (1., 1.33), (2., 1.05), (0.05, 0.), (7., 0.)] {
                for z in [-0.7175, 0., 0.7175] {
                    let p = front.transform_point3(dvec3(5.375 + d, y, z)) - origin;
                    assert!(
                        lenses[0]
                            .unwrap()
                            .intersects((p + origin).extend(1.).as_vec4())
                    );
                    let h = clip * p.extend(1.);
                    assert!(
                        h.w > 0. && h.x.abs() < h.w && h.y.abs() < h.w && h.z > 0. && h.z < h.w,
                        "{d} {y} {z} {h:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn desk_preview_preserves_the_two_separate_mirror_views_and_people() {
        let start = DMat4::from_translation(dvec3(-4380., 9., -1380.))
            * DMat4::from_rotation_y(0.74)
            * DMat4::from_rotation_z(0.055);
        let parts = std::array::from_fn(|i| {
            start * DMat4::from_translation(dvec3(-10. * i as f64, 0., 0.))
        });
        let origin = start.transform_point3(cab::view::SEATED).to_array();
        let mut plan = Plan {
            display: Display::Mirrors,
            car: 3,
            cab: start,
            parts,
            trim: [[-0.06, 0.07], [0.12, -0.01]],
            controls: 0,
            water: 63,
            clock: 510,
        };
        for channel in 1..=8 {
            let combined = Display::RoadPreview(channel);
            let (mut next, mut valid) = (0, 0);
            assert!(combined.insets());
            for n in 0..6 {
                plan.display = combined;
                let strip = combined.refresh(&mut next, &mut valid).unwrap();
                assert_eq!(strip.row, n % 2);
                assert_eq!(strip.preserve, n > 0);
                assert_eq!(valid, 2);
                assert_eq!(plan.people_views(origin, 0.).iter().flatten().count(), 3);
                let passes = combined.projections(Some(strip));
                let expected: &[(usize, u32, bool)] = if n == 0 {
                    &[(0, 0, false), (1, 0, false), (0, 1, true)]
                } else if n % 2 == 0 {
                    &[(0, 0, true), (1, 0, true)]
                } else {
                    &[(0, 1, true)]
                };
                let mut count = 0;
                for (side, row) in passes {
                    let row = row.unwrap();
                    assert_eq!((side, row.row, row.preserve), expected[count]);
                    count += 1;
                    plan.display = combined;
                    let actual = plan.project(origin, side, Some(row), [W, H]);
                    plan.display = if row.row == 0 {
                        Display::Mirrors
                    } else {
                        Display::Desk(channel)
                    };
                    let full = plan.project(origin, side, None, [W, H]);
                    assert_eq!(actual.eye, full.eye);
                    assert_eq!(actual.view_projection, full.view_projection);
                    assert_eq!(actual.extent, [W, H / 2]);
                }
                assert_eq!(count, expected.len());
            }
        }
        let (mut next, mut valid) = (0, 0);
        for n in 0..8 {
            let strip = Display::Quad.refresh(&mut next, &mut valid).unwrap();
            assert_eq!(strip.row, n % 4);
            assert_eq!(valid, (n + 1).min(4));
            assert_eq!(Display::Quad.projections(Some(strip)).count(), 2);
        }
    }

    #[test]
    fn saloon_previews_keep_both_banks_and_the_aisle_in_each_car() {
        let start = DMat4::from_translation(dvec3(-4380., 9., -1380.));
        let parts = std::array::from_fn(|i| {
            start
                * DMat4::from_rotation_y(0.39 * i as f64)
                * DMat4::from_translation(dvec3(i as f64 * -10.0, 0., 0.))
                * DMat4::from_rotation_z(0.036 * i as f64)
        });
        let origin = start.w_axis.truncate();
        let mut plan = Plan {
            display: Display::Desk(6),
            car: 7,
            cab: start,
            parts,
            trim: [[0.; 2]; 2],
            controls: 0,
            water: 0,
            clock: 0,
        };
        for (i, section) in parts.iter().enumerate() {
            plan.display = Display::Desk(6 + i as u32);
            let f = plan.project(origin.to_array(), 0, None, [W, H]);
            let vp = glam::Mat4::from_cols_array_2d(&f.relative).as_dmat4();
            for x in [-3.5, 0., 1.] {
                for (y, z) in [(0.4, 0.), (1.66, -0.94), (1.68, 0.94), (2.16, 0.)] {
                    let p = section.transform_point3(dvec3(x, y, z)) - origin;
                    let h = vp * p.extend(1.);
                    assert!(
                        h.w > 0. && h.x.abs() < h.w && h.y.abs() < h.w && h.z > 0. && h.z < h.w,
                        "car {i} {x} {y} {z} {h:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn four_way_contains_every_channel_and_uses_each_car() {
        assert_eq!(CHANNELS, [[4, 1, 5, 6], [2, 3, 7, 8]]);
        let mut all = CHANNELS.concat();
        all.sort_unstable();
        assert_eq!(all, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let plan = Plan {
            display: Display::Quad,
            car: 7,
            cab: DMat4::IDENTITY,
            parts: [0., -10., -20.].map(|x| DMat4::from_translation(dvec3(x, 0., 0.))),
            trim: [[0.; 2]; 2],
            controls: 4 | (3 << 3),
            water: 0,
            clock: 0,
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
                    [W, H],
                );
                assert_eq!(frame.extent, [W, H / 4]);
                let x = frame.eye[0];
                assert!(match ch {
                    5 => (5.2..5.375).contains(&x),
                    3 | 8 => (-17. ..-15.).contains(&x),
                    2 | 7 => (-10. ..-4.).contains(&x),
                    _ => x > 0.,
                });
            }
        }
    }
}
