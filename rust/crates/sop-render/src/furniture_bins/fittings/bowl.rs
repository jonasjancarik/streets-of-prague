//! Lower drinking bowl on a bracket attached to the existing pítko post.
use super::super::detail::{Point, Writer};
use sop_world::native_bins::fountains::{BOWL_RADIUS, BOWL_X};
use std::f32::consts::{FRAC_PI_2, TAU};

const STEEL: u32 = 0xa2adae;
const EDGE: u32 = 0xd5dad7;
const BASIN: usize = 20;
const TAP: usize = 10;

fn circle<const N: usize>(point: impl Fn(f32, f32) -> Point) -> [Point; N] {
    std::array::from_fn(|i| {
        let (s, c) = (TAU * i as f32 / N as f32).sin_cos();
        point(s, c)
    })
}

fn cap<const N: usize>(w: &mut Writer<'_>, colour: u32, centre: Point, ring: [Point; N]) {
    for i in 0..N {
        w.triangle(colour, centre, ring[(i + 1) % N], ring[i]);
    }
}

fn bowl(w: &mut Writer<'_>) {
    // The existing post origin lies 40 mm below the paving. Leave room for
    // a sloping footway below the cupped bottom and rolled stainless lip.
    let rim = |radius: f32, y: f32| circle::<BASIN>(|s, c| [BOWL_X + radius * c, y, radius * s]);
    let mut previous = rim(0.054, 0.115);
    let mut bottom = previous;
    bottom.reverse();
    cap(w, 0x444f51, [BOWL_X, 0.115, 0.], bottom);
    for (r, y, colour) in [
        (0.080, 0.126, 0x4f5c5b),
        (0.095, 0.148, 0x6a7779),
        (0.106, 0.184, STEEL),
        (BOWL_RADIUS, 0.191, EDGE),
        (BOWL_RADIUS, 0.196, STEEL),
        (0.106, 0.200, EDGE),
        (0.100, 0.198, 0xbcc5c6),
        (0.098, 0.189, 0x6d7f82),
        (0.095, 0.177, 0x54666a),
        // A thin meniscus and the shallow water catch the sky.
        (0.091, 0.175, 0x8eafb4),
        (0.036, 0.175, 0x558088),
        (0.033, 0.176, 0x709aa3),
    ] {
        let next = rim(r, y);
        w.strip(colour, previous, next);
        previous = next;
    }
    cap(w, 0x608992, [BOWL_X, 0.175, 0.], previous);
    // A flared mounting shoe from the post to the underside of the bowl.
    let shoe = |x: f32, y: f32, b: f32, d: f32| {
        [[x, y - b, -d], [x, y + b, -d], [x, y + b, d], [x, y - b, d]]
    };
    let wall = shoe(0.112, 0.131, 0.055, 0.042);
    let knee = shoe(0.156, 0.122, 0.029, 0.038);
    let seat = shoe(0.256, 0.115, 0.011, 0.025);
    w.strip(0x465152, knee, wall);
    w.strip(0x586365, seat, knee);
    w.quad(0x4d5657, seat);
}

fn tap(w: &mut Writer<'_>) {
    // Circular cross sections rotate around the 90° elbow into the nozzle.
    let cross = |x: f32, y: f32, a: f32, r: f32| {
        let (sa, ca) = a.sin_cos();
        circle::<TAP>(|s, c| [x + r * c * sa, y + r * c * ca, -r * s])
    };
    let mut previous = cross(0.106, 0.351, 0., 0.034);
    for (x, r, colour) in [
        (0.135, 0.034, 0x707c7c),
        (0.140, 0.029, EDGE),
        (0.140, 0.015, STEEL),
        (0.200, 0.015, 0x97a4a4),
    ] {
        let next = cross(x, 0.351, 0., r);
        w.strip(colour, previous, next);
        previous = next;
    }
    for i in 1..=4 {
        let a = FRAC_PI_2 * i as f32 / 4.;
        let next = cross(0.200 + 0.040 * a.sin(), 0.311 + 0.040 * a.cos(), a, 0.015);
        w.strip(STEEL, previous, next);
        previous = next;
    }
    for (y, r, colour) in [
        (0.304, 0.015, 0x778484),
        (0.302, 0.019, EDGE),
        (0.284, 0.019, 0x9aabab),
        (0.284, 0.013, 0x626e6d),
    ] {
        let next = cross(BOWL_X, y, FRAC_PI_2, r);
        w.strip(colour, previous, next);
        previous = next;
    }
    cap(w, 0x2b3130, [BOWL_X, 0.284, 0.], previous);
}

fn button(w: &mut Writer<'_>) {
    let ring = |x: f32, r: f32| circle::<16>(|s, c| [x, 0.504 + r * c, -r * s]);
    let mut previous = ring(0.108, 0.050);
    for (x, r, colour) in [
        (0.133, 0.050, 0x596667),
        (0.138, 0.046, EDGE),
        (0.138, 0.038, STEEL),
        (0.142, 0.037, 0x203434),
    ] {
        let next = ring(x, r);
        w.strip(colour, previous, next);
        previous = next;
    }
    cap(w, 0x206456, [0.142, 0.504, 0.], previous);
    for (z, y, rx, ry) in [
        (0., 0.496, 0.016, 0.012),
        (-0.021, 0.507, 0.005, 0.007),
        (0.021, 0.507, 0.005, 0.007),
        (-0.008, 0.518, 0.006, 0.008),
        (0.008, 0.518, 0.006, 0.008),
    ] {
        let print = circle::<8>(|s, c| [0.143, y + ry * c, z - rx * s]);
        cap(w, 0xf4ecd6, [0.143, y, z], print);
    }
}

fn drain(w: &mut Writer<'_>) {
    // Drain in the original upper basin underneath its push tap.
    let ring = |r: f32, y: f32| circle::<12>(|s, c| [0.08 + r * c, y, r * s]);
    let inner = ring(0.024, 0.884);
    w.strip(EDGE, ring(0.030, 0.880), inner);
    cap(w, 0x394244, [0.080, 0.884, 0.], inner);
    for x in [0.069, 0.080, 0.091] {
        let d = if x == 0.080 { 0.024 } else { 0.021 };
        w.quad(
            STEEL,
            [
                [x - 0.002, 0.885, -d],
                [x - 0.002, 0.885, d],
                [x + 0.002, 0.885, d],
                [x + 0.002, 0.885, -d],
            ],
        );
    }
}

fn upper_tap(w: &mut Writer<'_>) {
    // A round push button fits over the square actuator on the surveyed tap.
    let rim = |r: f32, y: f32| circle::<12>(|s, c| [r * c, y, r * s]);
    let mut previous = rim(0.037, 1.033);
    for (r, y, colour) in [
        (0.037, 1.066, STEEL),
        (0.032, 1.070, EDGE),
        (0.026, 1.070, 0x455353),
        (0.024, 1.076, 0x286689),
    ] {
        let next = rim(r, y);
        w.strip(colour, previous, next);
        previous = next;
    }
    cap(w, 0x287fa8, [0., 1.076, 0.], previous);
    let droplet = circle::<8>(|s, c| {
        let x = if c < -0.95 { -0.016 } else { 0.003 + c * 0.010 };
        [x, 1.077, 0.009 * s]
    });
    cap(w, 0xe9f7fe, [0., 1.077, 0.], droplet);
    let lip = |x: f32, r: f32| circle::<10>(|s, c| [x, 1.020 + r * c, -r * s]);
    let mut previous = lip(0.074, 0.019);
    for (x, r, colour) in [
        (0.085, 0.019, STEEL),
        (0.087, 0.017, EDGE),
        (0.087, 0.012, 0x697373),
    ] {
        let next = lip(x, r);
        w.strip(colour, previous, next);
        previous = next;
    }
    cap(w, 0x202c2e, [0.087, 1.020, 0.], previous);
}

pub(super) const TRIANGLES: u32 = BASIN as u32 * (2 * 12 + 2)
    + 18
    + TAP as u32 * (2 * 12 + 1)
    + 16 * (2 * 4 + 1)
    + 5 * 8
    + 12 * 3
    + 3 * 2
    + 12 * (2 * 4 + 1)
    + 8
    + 10 * (2 * 3 + 1);

pub(super) fn append(w: &mut Writer<'_>) {
    bowl(w);
    tap(w);
    button(w);
    drain(w);
    upper_tap(w);
}
