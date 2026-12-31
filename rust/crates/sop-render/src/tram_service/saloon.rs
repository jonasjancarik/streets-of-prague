//! A stable, per-carriage picture of the load. The platform owns the
//! travelling people. These much smaller figures are only their in-car
//! representation and never create another boarding, actor or fare.
use super::{Instance, Packed, Surface, cab};
use glam::{DMat4, Vec3, vec3};

const SEATS: usize = 61;
const PLACES: usize = SEATS + 139;
#[derive(Clone, Copy, Debug)]
struct Place {
    part: usize,
    at: Vec3,
    seated: bool,
}

// One instance for each double doorway. The jamb is fixed at 650 mm
// from the centre. Set the validator behind the nearest paired row.
const DOORS: [[f32; 2]; 3] = [[-2.95, 2.85], [-1.95, 1.55], [-2.95, 2.85]];
const EXTENTS: [[f32; 2]; 3] = [[-4.67, 3.44], [-4.36, 4.36], [-4.39, 4.62]];
const PUNCH: [[f32; 2]; 3] = [[-3.063, 2.111], [-2.355, 1.045], [-3.126, 1.838]];
pub(super) const BAYS: usize = 6;

// Row pitches and side offsets from the three actual body draws. The bank
// has extra wooden shells, notably at the cab. Only use 61 of them. The
// ignored test with the published bank checks each base against that draw.
const fn layout() -> [Place; PLACES] {
    let mut places = [Place {
        part: 0,
        at: Vec3::ZERO,
        seated: false,
    }; PLACES];
    let mut n = 0;
    let mut car = 0;
    while car < 3 {
        let (start, pitch, rows, left_pair, right) = [
            (-4.481, 0.8611, 9, 0b101101101u16, 0b011111001u16),
            (-3.755, 0.8500, 9, 0b101101101, 0b100010001),
            (-4.481, 0.8274, 10, 0b1101101101, 0b0011110001),
        ][car];
        let mut row = 0;
        while row < rows {
            let x = start + pitch * row as f32;
            let mut j = 0;
            while j < 3 {
                if j == 0 || (if j == 1 { left_pair } else { right }) & (1 << row) != 0 {
                    places[n] = Place {
                        part: car,
                        at: vec3(x, 0.812, [-0.94, -0.51, 0.94][j]),
                        seated: true,
                    };
                    n += 1;
                }
                j += 1;
            }
            row += 1;
        }
        car += 1;
    }
    assert!(n == SEATS);
    car = 0;
    while car < 3 {
        // Two files along the aisle. Stainless posts are at z=0.95
        // on the edges of the doorways, clear of the pockets below.
        let (x0, step, rows) = [(-4.42, 0.378, 20), (-4.02, 0.398, 21), (-4.49, 0.398, 23)][car];
        let doors = DOORS[car];
        let mut j = 0;
        while j < 2 * rows + 4 - (car == 2) as usize {
            let (x, z) = if j < 2 * rows {
                (x0 + (j / 2) as f32 * step, [-0.079, 0.362][j % 2])
            } else {
                (doors[(j - 2 * rows) / 2] + [-0.216, 0.216][j % 2], 0.849)
            };
            places[n] = Place {
                part: car,
                at: vec3(x, 0.39, z),
                seated: false,
            };
            n += 1;
            j += 1;
        }
        car += 1;
    }
    assert!(n == PLACES);
    places
}
const LAYOUT: [Place; PLACES] = layout();

fn place(n: usize) -> Place {
    // At moderate load some travellers prefer to stand. Coprime strides
    // spread both groups across the train. Every prefix is stable.
    let standing = if n < 28 { 0 } else { (n - 28) / 4 };
    let slot = if n - standing >= SEATS || (n >= 28 && n % 4 == 3) {
        SEATS + ((n.saturating_sub(SEATS).max(standing) * 53 + 9) % (PLACES - SEATS))
    } else {
        ((n - standing) * 23 + 5) % SEATS
    };
    LAYOUT[slot]
}

#[derive(Clone, Copy)]
pub(super) struct Load {
    parts: [DMat4; 3],
    count: usize,
    seed: u32,
    time: f32,
    effort: f32,
    pub lamps: bool,
}
impl Load {
    pub fn from_desk(input: &[Instance], desk: &Instance) -> Option<Self> {
        let row = |draw| input.iter().find(|r| r.id == desk.id && r.draw == draw);
        let lever = row(cab::LEVER)?;
        let count = (lever.cab_indications >> 21) as usize;
        let mut parts = [DMat4::IDENTITY; 3];
        for (i, p) in parts.iter_mut().enumerate() {
            let body = input
                .iter()
                .find(|r| r.id == desk.id && r.part == i && r.surface == Surface::Body)?;
            *p = DMat4::from_cols_array_2d(&body.model);
        }
        let powered = desk.instruments[1] as u32 & 3;
        let backup = row(cab::WIPER).is_some_and(|r| r.instruments[7] as u32 & (1 << 22) != 0);
        Some(Self {
            parts,
            count: count.min(PLACES),
            seed: desk.id as u32,
            time: desk.instruments[3],
            effort: ((desk.instruments[0] as u32 >> 11) & 1023) as f32 * 0.002 - 1.,
            lamps: powered >= 2 || powered == 1 && backup,
        })
    }

    pub fn bays(self, rows: &mut Vec<Packed>) {
        // A nonstandard, nearly full bank can still draw the passengers.
        // Do not grow the fixed pose allocation or draw a partial doorway set.
        if super::MAX_INSTANCES - rows.len() < BAYS {
            return;
        }
        for (part, body) in self.parts.iter().enumerate() {
            let [tail, nose] = EXTENTS[part];
            let middle = (DOORS[part][0] + DOORS[part][1]) * 0.5;
            for (end, centre) in DOORS[part].into_iter().enumerate() {
                let (lo, hi) = if end == 0 {
                    (tail, middle)
                } else {
                    (middle, nose)
                };
                let anchor = *body * DMat4::from_translation(glam::DVec3::X * f64::from(centre));
                rows.push(Packed {
                    model: anchor.as_mat4().to_cols_array_2d(),
                    surface: Surface::Cab as u32,
                    control: u32::from(self.lamps),
                    // Translate just the ends of the window reveals
                    // (initially at -1 and +1 m) and the validator pole.
                    text: [
                        lo - centre + 1.,
                        hi - centre - 1.,
                        PUNCH[part][end] - centre,
                        0.,
                    ],
                    caption: 0,
                    aft: 0,
                });
            }
        }
    }

    pub fn append(self, rows: &mut Vec<Packed>) {
        // A single instanced draw in the existing bank, with ample slack at
        // 32 poses per tram. Never grow the reservation for a custom bank.
        let len = self.count.min(super::MAX_INSTANCES - rows.len());
        for i in 0..len {
            let Place { part, at, seated } = place(i);
            let mut key = self.seed.wrapping_mul(0x9e3779b9) ^ (i as u32).wrapping_mul(0x3c6ef35f);
            key = (key ^ (key >> 16)).wrapping_mul(0x21f0aaad);
            key = (key ^ (key >> 15)).wrapping_mul(0x735a2d97);
            key ^= key >> 15;
            let unit = |shift: u32| ((key >> shift) & 255) as f32 / 255.;
            let yaw = if seated {
                0.
            } else {
                f64::from(unit(8) - 0.5) * 0.4
                    + if key & 1 != 0 {
                        std::f64::consts::PI
                    } else {
                        0.
                    }
            };
            let body = self.parts[part]
                * DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(yaw),
                    at.as_dvec3(),
                );
            // RGB values are sRGB bytes, converted once in the vertex shader.
            const COATS: [u32; 16] = [
                0x293443, 0x535863, 0xc17a42, 0x722333, 0x3f5154, 0x2d2935, 0x344c73, 0x9a8673,
                0xa92e30, 0x2e3332, 0x5b4558, 0x376f74, 0x263542, 0x797267, 0x424635, 0x4d565f,
            ];
            const HAIR: [u32; 8] = [
                0x493227, 0x262225, 0xb18a5d, 0x322929, 0x7d5034, 0x473b38, 0x958c82, 0x553832,
            ];
            const SKIN: [u32; 8] = [
                0xe9b290, 0xc2896a, 0xe8b898, 0xd9987a, 0xdbab8c, 0x915c43, 0xf0c39d, 0xb67c63,
            ];
            rows.push(Packed {
                model: body.as_mat4().to_cols_array_2d(),
                control: COATS[(key & 15) as usize]
                    | (u32::from(seated) << 24)
                    | (u32::from(self.lamps) << 25),
                surface: Surface::Cab as u32,
                caption: HAIR[(key as usize >> 5) & 7],
                aft: SKIN[(key as usize >> 8) & 7],
                text: [
                    0.904 + 0.157 * unit(16),
                    0.859 + 0.142 * unit(24),
                    self.time + (key & 15) as f32 * 0.5,
                    self.effort,
                ],
            });
        }
    }
}

// The shared street mesh has a few extra bases near the cab and
// articulation ends. Only hide material-matched, complete seats on
// the staffed car. A changed bank keeps its original seats.
type Unused = [std::ops::Range<usize>; 9];

pub(super) fn surplus(source: &super::PreparedTrams) -> Option<Unused> {
    let sections = &source.metadata.kinds.first()?.sections;
    let mut matched = [false; SEATS];
    let mut extra: Unused = std::array::from_fn(|_| 0..0);
    let mut count = 0;
    for (part, expected) in [23, 21, 26].into_iter().enumerate() {
        let d = source.metadata.draws.get(sections.get(part)?.body)?;
        let first = d.first as usize;
        let vertices = source.vertices.get(first..first + d.count as usize)?;
        let mut i = 0;
        let mut found = 0;
        while i + 420 <= vertices.len() {
            if (vertices[i].glow - 0.57).abs() > 0.001
                || (vertices[i].colour[0] - 0.474).abs() > 0.001
            {
                i += 3;
                continue;
            }
            let seat = &vertices[i..i + 420];
            for (slice, glow, red) in [
                (&seat[..156], 0.57, 0.474),
                (&seat[156..312], 0.44, 0.061),
                (&seat[312..348], 0.25, 0.087),
                (&seat[348..384], 0.24, 0.153),
                (&seat[384..], 0.34, 0.474),
            ] {
                if slice.iter().any(|v| {
                    v.uv != [0.; 2]
                        || v.opening != [0.; 3]
                        || (v.glow - glow).abs() > 0.001
                        || (v.colour[0] - red).abs() > 0.001
                }) {
                    return None;
                }
            }
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = -lo;
            for v in &seat[384..] {
                let p = Vec3::from(v.position);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            let centre = (lo + hi) * 0.5;
            if (hi.x - lo.x) > 0.48 || (centre.y - 0.799).abs() > 0.004 {
                return None;
            }
            let key = LAYOUT[..SEATS].iter().position(|p| {
                let d = centre - p.at;
                p.part == part && d.x.hypot(d.z) < 0.007
            });
            if let Some(key) = key {
                if std::mem::replace(&mut matched[key], true) {
                    return None;
                }
            } else {
                *extra.get_mut(count)? = first + i..first + i + 420;
                count += 1;
            }
            i += 420;
            found += 1;
        }
        if found != expected {
            return None;
        }
    }
    (count == extra.len() && matched.into_iter().all(|ok| ok)).then_some(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_load_fills_each_place_once_and_keeps_door_posts_clear() {
        let mut total = [0; 3];
        let mut seats = [0; 3];
        for i in 0..PLACES {
            let p = place(i);
            total[p.part] += 1;
            seats[p.part] += usize::from(p.seated);
            if !p.seated && p.at.z > 0.6 {
                for door in DOORS[p.part] {
                    assert!(((p.at.x - door).abs() - 0.65).abs() > 0.29);
                }
            }
            for j in 0..i {
                let q = place(j);
                if p.part == q.part {
                    let delta = p.at - q.at;
                    assert!(delta.x.hypot(delta.z) > 0.37, "{i} {p:?} and {j} {q:?}");
                }
            }
        }
        assert_eq!(seats, [21, 18, 22]);
        assert_eq!(total, [65, 64, 71]);
        assert_eq!((0..56).filter(|i| !place(*i).seated).count(), 7);
    }

    #[test]
    fn doorway_bays_leave_the_aisle_and_seat_rows_clear() {
        let load = Load {
            parts: [DMat4::IDENTITY; 3],
            count: PLACES,
            seed: 1,
            time: 0.,
            effort: 0.,
            lamps: true,
        };
        let mut rows = Vec::new();
        load.bays(&mut rows);
        assert_eq!(rows.len(), BAYS);
        for (part, bays) in rows.chunks_exact(2).enumerate() {
            let mut end = EXTENTS[part][0];
            for (i, bay) in bays.iter().enumerate() {
                let centre = bay.model[3][0];
                assert_eq!(centre, DOORS[part][i]);
                assert!((centre - 1. + bay.text[0] - end).abs() < 0.0001);
                end = centre + 1. + bay.text[1];
                let punch = centre + bay.text[2];
                let mut behind_seat = false;
                for p in LAYOUT.iter().filter(|p| p.part == part) {
                    if p.seated && p.at.z < 0. {
                        // The post and case sit behind a pair. Keep clear of the head.
                        let d = p.at.x - punch;
                        assert!(d.abs() > 0.28);
                        behind_seat |= p.at.z > -0.7 && (0.285..=0.315).contains(&d);
                    }
                    if !p.seated && p.at.z > 0.6 {
                        assert!(((p.at.x - centre).abs() - 0.679).abs() > 0.37);
                    }
                    if !p.seated && p.at.z < 0.6 {
                        // The aisle widens at both ends of each handle.
                        assert!(p.at.z + 0.255 < 0.65 && p.at.z - 0.255 > -0.357);
                    }
                }
                assert!(behind_seat, "no paired seat in {part} {i}");
            }
            assert!((end - EXTENTS[part][1]).abs() < 0.0001);
        }
        let mut full = vec![rows[0]; super::super::MAX_INSTANCES - BAYS + 1];
        let count = full.len();
        load.bays(&mut full);
        assert_eq!(full.len(), count);
    }

    pub(crate) fn check_bases(source: &super::super::PreparedTrams) {
        let extra = surplus(source).expect("all 61 seats located once in stock bank");
        for (part, expected) in [2, 3, 4].into_iter().enumerate() {
            let d = &source.metadata.draws[source.metadata.kinds[0].sections[part].body];
            let end = (d.first + d.count) as usize;
            let n = extra
                .iter()
                .filter(|r| r.start >= d.first as usize && r.end <= end)
                .count();
            assert_eq!(n, expected);
        }
        assert!(extra.iter().all(|r| r.len() == 420 && r.start % 3 == 0));
    }
}
#[cfg(test)]
pub(super) use tests::check_bases;
