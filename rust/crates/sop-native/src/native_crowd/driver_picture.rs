//! Source rememberDriver/DriverExit. Only a drawn cabin can supply a pose.
//! The pedestrian remains the sole gameplay actor throughout the blend.
use super::*;

#[test]
fn figure_exit_matches_typescript_pulled_and_standing_midflight() {
    // driverExit.ts place with people.ts SEATED_FIGURE_HIPS and IDENTITY.
    use glam::{DMat4, DQuat, DVec3};
    let seat = DMat4::from_scale_rotation_translation(
        DVec3::splat(0.84),
        DQuat::from_rotation_y(0.7),
        DVec3::new(3., 1., 5.),
    );
    let target = DMat4::from_translation(DVec3::new(6., 0., 9.));
    for (duration, phase, weight, x, y, z, q, scale) in [
        (
            0.62,
            0.6114873212192659,
            0.,
            3.706493505011322,
            0.40894995132758216,
            5.875100765343087,
            0.29124121438895323,
            0.8933637675808129,
        ),
        (
            0.48,
            0.41113608141669356,
            0.0232907588279489,
            4.159637011559784,
            0.3068,
            6.491882857140805,
            0.22486062914476074,
            0.92,
        ),
    ] {
        let exit = AvatarSeat {
            seat,
            door: [3.8, -6.],
            elapsed: 0.24,
            duration,
        };
        let (size, rotation, position) = exit
            .place_figure(target)
            .unwrap()
            .to_scale_rotation_translation();
        assert!(position.distance(DVec3::new(x, y, z)) < 1e-12);
        assert!(size.distance(DVec3::splat(scale)) < 1e-12);
        assert!((rotation.y - q).abs() < 1e-12);
        assert!((exit.standing_weight() - weight).abs() < 1e-12);
        assert!((exit.seated_phase() - phase).abs() < 1e-12);
    }
}
use sop_core::network::GraphMemory;
use sop_world::models::avatar::AvatarSeat;

pub(in crate::native_crowd) struct Picture {
    id: CityActorId,
    revision: crowd::PoseRevision,
    visual: Box<Visual>,
}
pub(super) struct Visual {
    _credit: GraphMemory,
    seat: Option<AvatarSeat>,
    choice: Option<usize>,
}
impl Visual {
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reserve(graph: &WalkGraph) -> Result<Box<Self>, NetworkError> {
        let credit = graph.budget().reserve_memory(std::mem::size_of::<Self>())?;
        Ok(Box::new(Self {
            _credit: credit,
            seat: None,
            choice: None,
        }))
    }
}
impl Driver {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn remember_seat(&mut self, donor: usize, seat: glam::DMat4) {
        let Some(v) = self.visual.as_mut() else {
            return;
        };
        // rocketbox.ts DRIVER_KINDS, male-adult-13 and female-adult-05.
        v.choice = [11, 2].get(donor).copied();
        v.seat = Some(AvatarSeat {
            seat,
            door: [0.; 2],
            elapsed: 0.,
            duration: 0.62,
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn prepare_door(&mut self, car: &Car, door: Door, exit: DriverExit) {
        let Some(seat) = self.visual.as_mut().and_then(|v| v.seat.as_mut()) else {
            return;
        };
        let side = if exit.side[0] * (-car.h.sin()) + exit.side[1] * car.h.cos() > 0. {
            1.
        } else {
            -1.
        };
        let opening = car
            .interaction_geometry
            .doors
            .iter()
            .find(|d| d.n <= 2 && d.side == side)
            .copied()
            .unwrap_or(door);
        seat.door = car.interaction_vehicle().beside(opening, 0.06);
        seat.duration = if exit.pulled { 0.48 } else { 0.62 };
    }
}
impl NativeCrowd {
    pub(in crate::native_crowd) fn driver_picture_bytes(&self) -> usize {
        self.driver_pictures.capacity() * std::mem::size_of::<Picture>()
            + self.driver_pictures.len() * std::mem::size_of::<Visual>()
    }
    pub(in crate::native_crowd) fn retain_driver_pictures(&mut self) {
        self.driver_pictures.retain(|p| {
            let i = self.indices[p.id.slot() as usize] as usize;
            self.core
                .people()
                .get(i)
                .is_some_and(|a| a.id() == p.id && a.pose_revision() == p.revision)
        });
    }
    pub(super) fn publish_driver_picture(&mut self, d: &mut Driver, id: CityActorId, i: usize) {
        let Some(visual) = d.visual.take().filter(|v| v.choice.is_some()) else {
            return;
        };
        self.retain_driver_pictures();
        let at = self
            .driver_pictures
            .partition_point(|p| p.id.encoded() < id.encoded());
        // One entry per live person, prepaid at the full admitted crowd bound.
        self.driver_pictures.insert(
            at,
            Picture {
                id,
                revision: self.core.people()[i].pose_revision(),
                visual,
            },
        );
    }
    pub(in crate::native_crowd) fn advance_driver_pictures(&mut self, dt: f64) {
        for p in &mut self.driver_pictures {
            if let Some(seat) = &mut p.visual.seat
                && self
                    .held_ids
                    .binary_search_by_key(&p.id.encoded(), |id| id.encoded())
                    .is_err()
            {
                seat.elapsed += dt;
                if seat.elapsed >= seat.duration {
                    p.visual.seat = None;
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn driver_picture(
        &self,
        id: CityActorId,
        revision: crowd::PoseRevision,
    ) -> Option<(usize, Option<AvatarSeat>)> {
        let i = self
            .driver_pictures
            .binary_search_by_key(&id.encoded(), |p| p.id.encoded())
            .ok()?;
        let p = &self.driver_pictures[i];
        if p.revision != revision {
            return None;
        }
        Some((p.visual.choice?, p.visual.seat))
    }
}
