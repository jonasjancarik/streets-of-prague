//! Source umbrellas.ts canopy/serial policy and current-pose placement.
//! No gameplay RNG, actor allocation, collision or independent clock.
use anyhow::{Result, bail, ensure};
use glam::{DMat4, DQuat, DVec3};
use std::mem::size_of;
pub const VERTICES: usize = 48;
pub const GEOMETRY_BYTES: usize = VERTICES * 36;
const PALETTE: [u32; 18] = [
    0x1b1c20, 0x1b1c20, 0x1b1c20, 0x222b40, 0x222b40, 0x34363b, 0x4a2a2e, 0x24463f, 0x8a2227,
    0xb9282d, 0x2c4f8c, 0xdcb520, 0xe8e5dc, 0x62967a, 0xcc5f8f, 0x56437a, 0xb0652a, 0x3f7fa8,
];
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
}
const _: () = assert!(size_of::<Vertex>() == 36);
pub fn chance(serial: u64, salt: u32) -> f64 {
    let n = ((serial as f64) * 12.9898 + f64::from(salt) * 78.233).sin() * 43758.5453;
    n - n.floor()
}
/// Source brightUmbrella(r() * 1e4). The caller owns the one Source draw;
/// this bounded palette search performs no RNG, allocation or actor mutation.
pub fn bright_serial(seed: f64) -> Result<u64> {
    ensure!(seed.is_finite() && (0. ..10_000.).contains(&seed), "Source guide umbrella seed");
    let start = 1_000_000 + seed.floor() as u64 * 97;
    // Every one of the 10,000 legal floor(seed) buckets is covered by the
    // Source-word test below (maximum 21 increments on the pinned runtime).
    for serial in start..start + 128 {
        if matches!(PALETTE[(chance(serial, 6) * 18.).floor() as usize],
            0xb9282d | 0xdcb520 | 0x2c4f8c | 0xcc5f8f | 0xb0652a | 0x3f7fa8)
        {
            return Ok(serial);
        }
    }
    bail!("Source guide umbrella bounded palette search")
}
pub fn up(serial: u64, rain: f64) -> Result<bool> {
    ensure!(
        serial <= 9007199254740991 && rain.is_finite() && (0. ..=1.).contains(&rain),
        "Source umbrella serial/rain"
    );
    Ok(chance(serial, 1) < 0.6 && rain > 0.2 + 0.35 * chance(serial, 2))
}
/// Exact Source walking states, serial/rain and published-cover policy.
pub fn eligible(state:sop_core::crowd::State,serial:u64,rain:f64,street:bool,sheltered:impl FnOnce()->bool)->Result<bool>{
    Ok(matches!(state,sop_core::crowd::State::Walk|sop_core::crowd::State::Rejoin|sop_core::crowd::State::Hold)&&up(serial,rain)?&&(!street||!sheltered()))
}
/// A genuine upright guide may hold a distinct umbrella in dry weather. Its
/// cover callback exists only for rainy street views (main.ts).
pub fn eligible_with_override(
    state: sop_core::crowd::State,
    ordinary_serial: u64,
    override_serial: Option<u64>,
    rain: f64,
    street: bool,
    sheltered: impl FnOnce() -> bool,
) -> Result<bool> {
    let Some(serial) = override_serial else {
        return eligible(state, ordinary_serial, rain, street, sheltered);
    };
    if !matches!(state, sop_core::crowd::State::Walk | sop_core::crowd::State::Rejoin | sop_core::crowd::State::Hold) {
        return Ok(false);
    }
    ensure!(ordinary_serial <= 9007199254740991 && serial <= 9007199254740991
        && rain.is_finite() && (0. ..=1.).contains(&rain), "Source guide umbrella serial/rain");
    Ok((serial != ordinary_serial || up(ordinary_serial, rain)?) && (!street || rain <= 0.01 || !sheltered()))
}
pub fn colour(serial: u64) -> [f32; 4] {
    let hex = PALETTE[(chance(serial, 6) * 18.).floor() as usize];
    let c = |shift: u32| {
        let v = f64::from((hex >> shift) & 255u32) / 255.;
        (if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }) as f32
    };
    [c(16), c(8), c(0), 1.]
}
pub fn geometry() -> Result<Vec<Vertex>> {
    let mut out = Vec::new();
    out.try_reserve_exact(VERTICES)?;
    ensure!(
        out.capacity() == VERTICES,
        "umbrella exact geometry allocation"
    );
    let mut triangle = |a: [f64; 3], b: [f64; 3], c: [f64; 3], shade: f32| {
        let points = [a, b, c].map(|p| p.map(|n| n as f32));
        let [a, b, c] = points.map(|p| DVec3::from_array(p.map(f64::from)));
        let normal = (c - b)
            .cross(a - b)
            .normalize()
            .to_array()
            .map(|n| n as f32);
        for position in points {
            out.push(Vertex {
                position,
                normal,
                colour: [shade; 3],
            });
        }
    };
    for i in 0..8 {
        let a = f64::from(i) / 8. * std::f64::consts::TAU;
        let b = f64::from(i + 1) / 8. * std::f64::consts::TAU;
        triangle(
            [0.1, 2.04, 0.],
            [0.1 + b.cos() * 0.54, 1.86, -b.sin() * 0.54],
            [0.1 + a.cos() * 0.54, 1.86, -a.sin() * 0.54],
            if i % 2 == 1 { 0.74 } else { 1. },
        );
    }
    for i in 0..4 {
        let a = f64::from(i) / 4. * std::f64::consts::TAU + std::f64::consts::FRAC_PI_4;
        let b = a + std::f64::consts::FRAC_PI_2;
        let p = |t: f64, y| [0.1 + t.cos() * 0.014, y, -t.sin() * 0.014];
        triangle(p(a, 1.15), p(a, 2.04), p(b, 2.04), 0.3);
        triangle(p(a, 1.15), p(b, 2.04), p(b, 1.15), 0.3);
    }
    ensure!(
        out.len() == VERTICES,
        "complete Source umbrella canopy/stick"
    );
    Ok(out)
}
pub fn standing(
    serial: u64,
    point: [f64; 3],
    heading: f64,
    phase: f64,
    gait: f64,
    figure_size: f64,
) -> Result<DMat4> {
    ensure!(
        serial <= 9007199254740991
            && point
                .into_iter()
                .chain([heading, phase, gait, figure_size])
                .all(f64::is_finite)
            && (0. ..=1.).contains(&phase)
            && gait >= 0.
            && figure_size > 0.,
        "umbrella actual current person pose"
    );
    let size = 1.35f64.min(figure_size) * (0.92 + 0.16 * chance(serial, 3));
    let w = std::f64::consts::TAU * (phase + chance(serial, 7) * 0.1);
    let k = gait.min(1.);
    let q = DQuat::from_rotation_y(heading + (chance(serial, 4) - 0.5) * 0.8)
        * DQuat::from_rotation_z(-0.06 - 0.14 * chance(serial, 5))
        * DQuat::from_rotation_x(0.07 * k * w.sin())
        * DQuat::from_rotation_z(0.04 * k * (w * 2.).sin());
    let mut at = DVec3::from_array(point);
    at.y += 0.025 * size * k * (w * 2.).cos();
    Ok(DMat4::from_scale_rotation_translation(
        DVec3::splat(size),
        q,
        at,
    ))
}
pub fn gripped(serial: u64, hand: [f64; 3], heading: f64) -> Result<DMat4> {
    ensure!(
        serial <= 9007199254740991 && hand.into_iter().chain([heading]).all(f64::is_finite),
        "umbrella actual authored hand"
    );
    let size = 0.96 + 0.1 * chance(serial, 3);
    let q =
        DQuat::from_rotation_y(heading) * DQuat::from_rotation_x(0.16 + 0.12 * chance(serial, 5));
    Ok(
        DMat4::from_scale_rotation_translation(DVec3::splat(size), q, DVec3::from_array(hand))
            * DMat4::from_translation(DVec3::new(-0.1, -1.22, 0.)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_bright_words_floor_seed_and_every_source_bucket_are_bounded() {
        for (seed, serial) in [(0.,1_000_000),(1.,1_000_106),(2.,1_000_195),(42.,1_004_075),(777.,1_075_371),(9999.,1_969_903)] {
            assert_eq!(bright_serial(seed).unwrap(), serial);
            assert_eq!(bright_serial(seed + 0.75).unwrap(), serial);
        }
        let bright = |serial| matches!(PALETTE[(chance(serial,6)*18.).floor() as usize],
            0xb9282d | 0xdcb520 | 0x2c4f8c | 0xcc5f8f | 0xb0652a | 0x3f7fa8);
        for seed in 0..10_000 {
            let first = 1_000_000 + seed*97;
            let serial = bright_serial(seed as f64).unwrap();
            assert!((first..first+128).contains(&serial));
            assert!(bright(serial));
            assert!((first..serial).all(|earlier| !bright(earlier)), "must select first Source bright umbrella");
        }
        for invalid in [f64::NAN,f64::INFINITY,f64::NEG_INFINITY,-0.01,10_000.,1e12] {
            assert!(bright_serial(invalid).is_err());
        }
    }
    #[test]
    fn upright_guide_only_checks_cover_in_rainy_street_views() {
        use sop_core::crowd::State::*;
        let ordinary = 7;
        let guide = bright_serial(42.).unwrap();
        for state in [Walk,Rejoin,Hold] {
            for street in [false,true] {
                assert!(eligible_with_override(state,ordinary,Some(guide),0.,street,||false).unwrap());
                for rain in [0., 0.01, 0.0100001, 1.] {
                    for covered in [false, true] {
                        let mut queried = false;
                        let held = eligible_with_override(state, ordinary, Some(guide), rain, street, || {
                            queried = true;
                            covered
                        }).unwrap();
                        assert_eq!(queried, street && rain > 0.01);
                        assert_eq!(held, !(queried && covered));
                    }
                }
                assert!(!eligible_with_override(state,ordinary,Some(ordinary),0.,street,||panic!("Source dry ordinary umbrella stays down")).unwrap());
            }
        }
        for state in [Flee,Down] {
            assert!(!eligible_with_override(state,ordinary,Some(guide),1.,true,||panic!("Source dropped umbrella cannot query cover")).unwrap());
        }
        assert!(eligible_with_override(Walk,ordinary,Some(u64::MAX),0.,true,||false).is_err());
        assert!(eligible_with_override(Walk,u64::MAX,Some(guide),0.,true,||false).is_err());
        for rain in [f64::NAN,-0.01,1.01] {
            assert!(eligible_with_override(Walk,ordinary,Some(guide),rain,true,||false).is_err());
        }
    }
    #[test]
    fn absent_guide_keeps_every_ordinary_source_policy_branch() {
        use sop_core::crowd::State::*;
        for state in [Walk,Rejoin,Hold,Flee,Down] {
            for serial in 0..40 {
                for rain in [0.,0.19,0.3,1.] {
                    for street in [false,true] {
                        for cover in [false,true] {
                            let before=std::cell::Cell::new(0);
                            let after=std::cell::Cell::new(0);
                            let old=eligible(state,serial,rain,street,||{before.set(before.get()+1);cover}).unwrap();
                            let new=eligible_with_override(state,serial,None,rain,street,||{after.set(after.get()+1);cover}).unwrap();
                            assert_eq!((new,after.get()),(old,before.get()));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn source_serial_roster_rain_thresholds_and_whole_mesh() {
        assert_eq!((0..2400).filter(|s| up(*s, 1.).unwrap()).count(), 1392);
        assert!((0..2400).all(|s| !up(s, 0.2).unwrap()));
        let g = geometry().unwrap();
        assert_eq!(
            (g.len(), g.capacity(), size_of::<Vertex>() * g.len()),
            (48, 48, 1728)
        );
        for v in g {
            assert!(
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.colour)
                    .all(f32::is_finite)
            );
            assert!((DVec3::from_array(v.normal.map(f64::from)).length() - 1.).abs() < 0.00001);
            assert!((1.15f32..=2.04f32).contains(&v.position[1]));
        }
    }
    #[test]
    fn actual_grip_point_and_current_stride_are_stable() {
        let at = [-9.390728950500488, 13.26748957892768, 89.38492584228516];
        let hand = [at[0] + 0.3, at[1] + 1.4, at[2] - 0.2];
        let m = gripped(1150, hand, 0.7).unwrap();
        assert!(
            (m.transform_point3(DVec3::new(0.1, 1.22, 0.)) - DVec3::from_array(hand)).length()
                < 0.000001
        );
        let a = standing(1150, at, 0.7, 0.3, 0.8, 1.).unwrap();
        assert_eq!(a, standing(1150, at, 0.7, 0.3, 0.8, 1.).unwrap());
        assert_ne!(a, standing(1150, at, 0.7, 0.4, 0.8, 1.).unwrap());
        assert_eq!(colour(1150), colour(1150));
        assert!(up(u64::MAX, 1.).is_err());
    }
}
