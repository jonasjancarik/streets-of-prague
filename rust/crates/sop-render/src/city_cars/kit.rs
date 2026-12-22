//! What this particular car carries and how dirty it is, settled once from where it was
//! first seen, like its registration. The parts are numbered in assets/cars/kit.py; the
//! shaders fold away the ones whose bit is clear.
use sop_core::vehicle::FourWheelClass as Class;

pub const BARS: u32 = 1;
pub const BOX: u32 = 2; // a ladder on vans
pub const CAPS: u32 = 3;
pub const STEEL: u32 = 4;
pub const SCREEN: u32 = 5;
pub const TICKET: u32 = 6;
pub const CLUTTER: u32 = 7;
pub const SHADE: u32 = 8;
pub const TOWBAR: u32 = 9;
pub const VISORS: u32 = 10;
pub const OVAL: u32 = 11;
pub const FLYER: u32 = 12;
pub const CHILD: u32 = 13;
pub const TRADE: u32 = 14;
pub const COURIER: u32 = 15;
/// Three bits above the parts: 0 leaves the shared wear alone, 1 is just washed, 7 filthy.
const DIRT: u32 = 16;
/// Above the dirt: this hatch or estate is the older one (`Body::old` in both banks).
pub const OLD: u32 = 19;
pub(super) const FAR_OLD: f32 = 512.;

pub(super) const DUST: &str = include_str!("dust.wgsl");

/// Parts in bits 1 to 15 and dirt above them. Exact in an f32.
pub fn choose(class: Class, seed: u32, paint: [f32; 4]) -> u32 {
    let mut state = u64::from(seed) ^ 0x9e37_79b9_7f4a_7c15;
    let mut chance = move || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1 << 24) as f32
    };
    let old = class == Class::Classic || chance() < 0.32;
    // Shares: roof bars, plastic wheel trims, bare steel wheels, tow bar, window visors.
    let [bars, caps, steel, tow, visors] = match class {
        Class::Hatch => [0.05, 0.40, 0.12, 0.08, 0.16],
        Class::Sedan => [0.03, 0.14, 0.06, 0.14, 0.14],
        Class::Estate => [0.15, 0.24, 0.08, 0.32, 0.24],
        Class::Suv => [0.08, 0.04, 0.02, 0.22, 0.12],
        Class::Mini => [0.02, 0.48, 0.12, 0.02, 0.08],
        Class::Mpv => [0.12, 0.34, 0.09, 0.22, 0.18],
        Class::Taxi => [0., 0.14, 0.05, 0.05, 0.10],
        Class::Van => [0.24, 0.22, 0.10, 0.24, 0.10],
        Class::Smallvan => [0.26, 0.40, 0.14, 0.16, 0.12],
        Class::Pickup => [0., 0., 0., 0.85, 0.20],
        Class::Classic => [0., 0., 0.18, 0.10, 0.],
        _ => [0.; 5],
    };
    let van = matches!(class, Class::Van | Class::Smallvan);
    let sport = class == Class::Coupe;
    let mut kit = 0;
    let mut add = |part: u32, yes: bool| kit |= u32::from(yes) << part;
    let rack = chance() < bars;
    add(BARS, rack);
    add(BOX, chance() < if van { 0.7 } else { 0.4 } && rack);
    let wheels = chance();
    add(CAPS, wheels < caps);
    add(STEEL, wheels >= caps && wheels < caps + steel * if old { 2. } else { 0.6 });
    add(SCREEN, chance() < if old { 0.7 } else { 0.05 });
    add(TICKET, chance() < 0.22);
    add(CLUTTER, chance() < if van { 0.7 } else if old { 0.4 } else { 0.16 } && !sport);
    add(SHADE, chance() < 0.045);
    add(TOWBAR, chance() < tow);
    add(VISORS, chance() < visors * if old { 1.7 } else { 0.8 });
    add(OVAL, chance() < if old { 0.30 } else { 0.03 });
    add(FLYER, chance() < if old { 0.18 } else { 0.03 });
    add(CHILD, chance() < match class {
        Class::Mpv => 0.35,
        Class::Estate | Class::Suv => 0.2,
        Class::Hatch | Class::Sedan => 0.1,
        _ => 0.,
    });
    // Lettering is made for white and silver vans.
    let light = paint[..3].iter().sum::<f32>() > 1.35;
    let firm = chance();
    add(COURIER, van && light && firm < 0.17);
    add(TRADE, van && light && (0.17..0.36).contains(&firm));
    let dirt = chance().powf(if old || van { 1.1 } else { 1.9 });
    let first = matches!(class, Class::Hatch | Class::Estate) && old && chance() < 0.8;
    kit | (1 + (dirt * 6.99) as u32) << DIRT | u32::from(first) << OLD
}

/// Nobody drives with a mat behind the screen or a card under the wiper.
pub fn driven(kit: u32) -> u32 {
    kit & !(1 << SHADE | 1 << FLYER)
}

/// What still shows from above and down the street, in the order far_bodies.mjs tags them.
const FAR: [u32; 6] = [BARS, BOX, CAPS, STEEL, TRADE, COURIER];
/// The far stream has no room for another field. Its blue is halved and the kit counted
/// above it; the shader reads it back from any row tagged 2048 or more.
pub(super) fn far_paint([r, g, b, _]: [f32; 4], kit: u32) -> [f32; 3] {
    let parts = FAR.iter().enumerate().fold(0, |all, (i, part)| all | ((kit >> part & 1) << (3 + i)));
    [r, g, b * 0.5 + (kit >> DIRT & 7 | parts) as f32 + if kit >> OLD & 1 == 1 { FAR_OLD } else { 0. }]
}
pub(super) fn far_colour(blue: f32) -> f32 {
    blue.fract() * 2.
}

/// The near bodies' shader: fold away absent parts, and dirty each car by its own amount.
pub(super) fn shader(s: &mut String, source: bool) -> anyhow::Result<()> {
    let last = if source { "return out;" } else { "}return out;" };
    let folded = format!(
        "{}let part=u32(max(painted,0.))/16u;if part>0u && ((u32(car.shift.w)>>part)&1u)==0u {{out.clip=vec4(0.,0.,2.,1.);}}\n return out;",
        if source { "" } else { "}" }
    );
    super::near::replace(s, last, &folded)?;
    if !source {
        return Ok(());
    }
    super::near::replace(s, "out.car_area=(", &format!("out.car_area=((u32(car.shift.w)>>{DIRT}u)%8u)*16u+("))?;
    super::near::replace(s, "f32(in.car_area)", "f32(in.car_area%16u)")?;
    super::near::replace(
        s,
        "let color=source_car_wear(car_weather(in.color*plate_color,n),in.wear_local,in.world,in.wear_original,n,1.);",
        "let color=car_dust(source_car_wear(car_weather(in.color*plate_color,n),in.wear_local,in.world,in.wear_original,n,car_worn(in.car_area/16u)),in.wear_local,in.wear_original,n,select(in.car_area/16u,0u,abs(in.street.w)<.5));", // a cabin has no finish code
    )?;
    super::near::replace(
        s,
        "let surface=street_opaque(in);",
        "var surface=street_opaque(in);surface.coat*=car_matt(in.wear_local,in.car_area/16u);",
    )?;
    s.push_str(DUST);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_street_of_cars_differs_and_vans_carry_the_lettering() {
        let white = [0.8, 0.8, 0.76, 1.];
        let red = [0.4, 0.02, 0.02, 1.];
        let share = |class, paint, part: u32| {
            (0..4000).filter(|&i| choose(class, 100_000 + i * 7, paint) >> part & 1 == 1).count()
        };
        assert_eq!(choose(Class::Hatch, 123_456, white), choose(Class::Hatch, 123_456, white));
        assert!((1300..1900).contains(&share(Class::Hatch, white, CAPS)));
        assert!((800..1250).contains(&share(Class::Hatch, white, OLD)));
        assert_eq!(share(Class::Mini, white, OLD), 0);
        assert!(share(Class::Estate, white, BOX) < share(Class::Estate, white, BARS));
        assert!(share(Class::Van, white, COURIER) > 500);
        assert_eq!(share(Class::Van, red, COURIER) + share(Class::Hatch, white, COURIER), 0);
        for i in 0..4000 {
            let kit = choose(Class::Smallvan, i, white);
            assert!((1..8).contains(&(kit >> DIRT & 7)) && kit >> OLD == 0 && kit & 1 == 0);
            assert!(kit >> CAPS & 1 == 0 || kit >> STEEL & 1 == 0);
            assert!(kit >> TRADE & 1 == 0 || kit >> COURIER & 1 == 0);
            assert_eq!(kit as f32 as u32, kit);
            for blue in [0., 0.3, 1.] {
                let [r, _, b] = far_paint([0.2, 0.4, blue, 1.], kit);
                assert_eq!((r, b as u32 & 7), (0.2, kit >> DIRT & 7));
                assert!((far_colour(b) - blue).abs() < 1e-4 && b < FAR_OLD);
                let [_, _, b] = far_paint([0.2, 0.4, blue, 1.], kit | 1 << OLD);
                assert!((far_colour(b) - blue).abs() < 1e-4 && (FAR_OLD..2. * FAR_OLD).contains(&b));
            }
            assert_eq!(driven(kit) >> SHADE & 1, 0);
        }
    }
}
