//! Exact castleHorizon.ts update; no clock, resource or geometry authority.
use anyhow::{Result, ensure};
use sop_world::castle_horizon::{BEARINGS, Placement};
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Picture {
    pub selected: [usize; 2],
    pub day: [f32; 8],
    pub lights: [f32; 8],
    pub tint: [f32; 3],
    pub distance: f64,
    pub strength: f64,
    pub visible: bool,
}
pub struct Input {
    pub camera: sop_core::Camera,
    pub aspect: f64,
    pub street: bool,
    pub sky: crate::atmosphere::SourceSkyFrame,
    pub seconds: f64,
}
fn step(x: f64, lo: f64, hi: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
// The remaining 45% of the measured depth keeps all eight adjusted
// views inside the bounds used by the existing sphere test.
pub(super) fn telephoto_relief(fov: f64) -> f32 {
    (0.55 * (1. - step(fov, 20., 42.))) as f32
}

pub fn picture(at: Option<Placement>, input: Input) -> Result<Picture> {
    let Input {
        camera,
        aspect,
        street,
        sky,
        seconds,
    } = input;
    ensure!(
        camera
            .eye
            .into_iter()
            .chain(camera.target)
            .chain([
                camera.fov,
                aspect,
                seconds,
                sky.atmosphere.murk,
                sky.lighting.dark
            ])
            .all(f64::is_finite)
            && aspect > 0.
            && camera.fov > 0.
            && camera.fov < 180.,
        "castle actual Source camera/weather/clock"
    );
    let mut out = Picture::default();
    let Some(at) = at.filter(|_| street) else {
        return Ok(out);
    };
    let dx = camera.eye[0] - at.at[0];
    let dz = camera.eye[2] - at.at[2];
    let distance = dx.hypot(dz);
    let strength = 0.91
        * step(distance, 490., 785.)
        * (1. - step(distance, 2200., 4800.))
        * (1. - step(sky.atmosphere.murk, 0.025, 0.43));
    out.distance = distance;
    out.strength = strength;
    if strength < 0.008 {
        return Ok(out);
    }
    let direction = std::array::from_fn::<_, 3, _>(|k| camera.target[k] - camera.eye[k]);
    let length =
        (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2])
            .sqrt();
    ensure!(length > 0., "castle actual camera direction");
    let sight = direction.map(|v| v / length);
    let facing = (-dx * sight[0] - dz * sight[2]) / (distance * sight[0].hypot(sight[2])).max(1e-6);
    let half = ((camera.fov.to_radians() * 0.5).tan() * aspect).atan()
        + (675. / distance.max(1.)).min(0.97).asin();
    if facing < (half + 0.08).min(std::f64::consts::PI).cos() {
        return Ok(out);
    }
    let angle = ((dx.atan2(-dz) + at.turn).to_degrees()).rem_euclid(360.);
    let mut a = 0;
    while a < 7 && angle >= BEARINGS[a + 1] {
        a += 1;
    }
    let b = (a + 1) % 8;
    let next = if a == 7 { 360. } else { BEARINGS[a + 1] };
    let blend = step((angle - BEARINGS[a]) / (next - BEARINGS[a]), 0.39, 0.61);
    let second = strength * blend;
    let first = (strength - second) / (1. - second);
    out.selected = [a, b];
    if first > 0.003 {
        out.day[a] = first as f32;
    }
    if second > 0.003 {
        out.day[b] = second as f32;
    }
    let lighting = sky.lighting.dark * crate::street_lamps::floodlights_at(seconds)?;
    for (i, opacity) in [(a, lighting * (strength - second)), (b, lighting * second)] {
        if out.day[i] > 0. && opacity > 0.004 {
            out.lights[i] = opacity as f32;
        }
    }
    out.tint = std::array::from_fn(|k| {
        (sky.lighting.hemi_sky[k] * 0.30 + sky.lighting.sun_radiance[k] * 0.105) as f32
    });
    ensure!(
        out.tint.into_iter().all(f32::is_finite),
        "castle accepted finite Source tint"
    );
    out.visible = out.day.into_iter().any(|v| v > 0.);
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_long_lens_reduces_the_ridge_depth() {
        assert_eq!(super::telephoto_relief(8.), 0.55);
        assert_eq!(super::telephoto_relief(19.2), 0.55);
        assert!((super::telephoto_relief(31.) - 0.275).abs() < 1e-6);
        for fov in [42., 55., 62., 80.] {
            assert_eq!(super::telephoto_relief(fov), 0.);
        }
    }

    #[test]
    fn flood_factor_keeps_existing_source_native_lamp_bits() -> anyhow::Result<()> {
        for seconds in [
            0f64, 1., 60., 300., 599., 600., 43199., 43200., 79200., 86399., 86400.,
        ] {
            let clock: f64 = seconds % 86400.;
            let old = if clock >= 43200. {
                1f32
            } else {
                (1. - clock / 3600. * 6.).clamp(0., 1.) as f32
            };
            assert_eq!(
                (crate::street_lamps::floodlights_at(seconds)? as f32).to_bits(),
                old.to_bits()
            );
        }
        Ok(())
    }
}
