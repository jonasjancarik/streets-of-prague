//! Standing source stop pictures. Actual placement and resident height remain
//! world owners; this packs a fixed stack of poses without per-frame resources.
use crate::native_departures::Prepared;
use anyhow::{Result, ensure};
use sop_core::{Camera, play::Ground};
use sop_render::{Renderer, stop_signs::Instance};
use sop_world::models::stop_signs::{MAX_SIGNS, PreparedStopSigns};

#[allow(clippy::too_many_arguments, reason = "Actual Source model, placement, camera and current graphics look")]
pub fn update(
    renderer: &mut Renderer,
    source: &PreparedStopSigns,
    prepared: Option<&Prepared>,
    world: &impl Ground,
    camera: Camera,
    aspect: f32,
    street: bool,
    look: bool,
) -> Result<()> {
    let mut poses = [Instance {
        key: 0,
        root: [[0.; 4]; 4],
        angle: 0.,
    }; MAX_SIGNS];
    let mut count = 0;
    if let Some(prepared) = prepared {
        for sign in source.signs() {
            let stop = prepared
                .stops
                .stops
                .get(sign.key as usize)
                .ok_or_else(|| anyhow::anyhow!("source stop key outside catalogue"))?;
            if !stop.placed
                || (stop.x - camera.eye[0]).abs() >= 150.
                || (stop.y + camera.eye[2]).abs() >= 150.
                || !world.ready(stop.x, stop.y)
            {
                continue;
            }
            let height = sop_core::support::guess(world,stop.x,stop.y).1;
            ensure!(height.is_finite(), "nonfinite actual stop height");
            poses[count] = Instance {
                key: sign.key,
                root: [
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [stop.x, height, -stop.y, 1.],
                ],
                angle: stop.angle,
            };
            count += 1;
        }
    }
    renderer.update_stop_signs(source, camera, aspect, street, f32::from(look), &poses[..count])
}
