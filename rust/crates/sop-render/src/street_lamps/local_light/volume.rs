//! Experimental world-space daylight GI. Vertical plaster cards store direct
//! and second-hit diffuse radiance. Gather three levels of directional probes
//! into two adjacent RGBA16F tiles per level. Coordinates are in metres.
use super::{CELL, Cell, GRID, Key, LUMA, SIZE, Vec2, Vec3, index};

pub(super) const WIDTH: usize = 2 * SIZE;
pub(super) const HEIGHT: usize = 3 * SIZE;
const RAYS: usize = 12;
const STEPS: usize = 14;

#[derive(Clone, Copy, Default)]
struct Card {
    sunline: f32,
    direct: Vec3,
    indirect: Vec3,
}

fn step(j: usize, d: Vec2, k: usize) -> Option<usize> {
    let delta = (d * k as f32).round();
    index(
        (j % GRID) as i32 + delta.x as i32,
        (j / GRID) as i32 + delta.y as i32,
    )
}

fn lighting(cells: &[Cell], sun: Vec3, radiance: Vec3) -> Vec<Card> {
    let horizontal = Vec2::new(sun.x, sun.z);
    let toward = horizontal.normalize_or_zero();
    let rise = CELL * sun.y / horizontal.length().max(0.001);
    let mut cards = vec![Card::default(); cells.len()];
    for (j, card) in cards.iter_mut().enumerate() {
        let wall = cells[j];
        card.sunline = f32::NEG_INFINITY;
        for k in 1..=16 {
            let Some(i) = step(j, toward, k) else { break };
            let blocker = cells[i];
            if blocker.top > blocker.base
                && !(k == 1 && wall.top > wall.base && blocker.normal.dot(wall.normal) > 0.98)
            {
                card.sunline = card.sunline.max(blocker.top - rise * k as f32);
            }
        }
        if wall.top > wall.base {
            card.direct = wall.color * wall.normal.dot(horizontal).max(0.) * radiance;
        }
    }
    // A Jacobi iteration per card. Read only the previous direct result.
    // Back-facing walls still stop rays, even if they return no energy.
    for (j, wall) in cells.iter().enumerate().filter(|(_, w)| w.top > w.base) {
        let mut reflected = Vec3::ZERO;
        for turn in [-1.12f32, -0.56, 0., 0.56, 1.12] {
            let d = Vec2::from_angle(turn).rotate(wall.normal);
            for k in 1..=STEPS {
                let Some(i) = step(j, d, k) else { break };
                let other = cells[i];
                if other.top <= other.base || (k == 1 && other.normal.dot(wall.normal) > 0.98) {
                    continue;
                }
                let lit = (other.top - cards[i].sunline.max(other.base)).max(0.)
                    / (other.top - other.base).max(1.);
                let facing = wall.normal.dot(d) * (-d.dot(other.normal)).max(0.);
                reflected += cards[i].direct * (lit * facing / (1. + 0.08 * k as f32));
                break;
            }
        }
        cards[j].indirect = reflected * wall.color * (0.6 / 5.);
    }
    cards
}

pub(super) fn gather(cells: &[Cell], key: &Key) -> Vec<[u16; 4]> {
    let cards = lighting(cells, key.sun, key.radiance);
    let mut atlas = vec![[0u16; 4]; WIDTH * HEIGHT];
    let dirs: [Vec2; RAYS] = std::array::from_fn(|r| {
        Vec2::from_angle((r as f32 + 0.25) * std::f32::consts::TAU / RAYS as f32)
    });
    // The survey has a full ray length of padding on every side. The same
    // horizontal steps and elevation directions serve all 3,072 probes.
    const PAD: usize = (GRID - SIZE) / 2;
    const _: () = assert!(PAD >= STEPS);
    let paths = dirs.map(|d| {
        let steps: [isize; STEPS] = std::array::from_fn(|k| {
            let delta = (d * (k + 1) as f32).round();
            delta.y as isize * GRID as isize + delta.x as isize
        });
        let rays = [-0.55f32, 0.12, 0.75].map(|s| (s, Vec3::new(d.x, s, d.y).normalize()));
        (d, steps, rays)
    });
    let weights: [f32; STEPS] =
        std::array::from_fn(|k| 0.88 / (3 * RAYS) as f32 / (1. + 0.09 * k as f32));
    for z in 0..SIZE {
        for x in 0..SIZE {
            let j = (z + PAD) * GRID + x + PAD;
            for level in 0..3 {
                let y = key.floor + level as f32 * 5.;
                let mut flux = Vec3::ZERO;
                let mut moment = Vec3::ZERO;
                for (d, path, rays) in &paths {
                    for &(slope, direction) in rays {
                        for (k, &offset) in path.iter().enumerate() {
                            let i = j.wrapping_add_signed(offset);
                            let height = y + slope * (k + 1) as f32 * CELL;
                            let wall = cells[i];
                            let card = cards[i];
                            let light = if wall.top > wall.base
                                && (wall.base - 0.8..wall.top).contains(&height)
                            {
                                let lit = (height - card.sunline + 0.5).clamp(0., 1.);
                                (card.direct * lit + card.indirect) * (-wall.normal.dot(*d)).max(0.)
                            } else if height < key.floor - 2. {
                                // Flat diffuse road proxy, occluded by the same sun trace.
                                key.radiance
                                    * (key.sun.y
                                        * 0.105
                                        * (height - card.sunline + 0.5).clamp(0., 1.))
                            } else {
                                continue;
                            };
                            let contribution = light * weights[k];
                            flux += contribution;
                            moment += direction * contribution.dot(LUMA);
                            break;
                        }
                    }
                }
                let at = (level * SIZE + z) * WIDTH + x;
                atlas[at] = flux
                    .extend(1.)
                    .to_array()
                    .map(|f| half::f16::from_f32(f).to_bits());
                atlas[at + SIZE] = moment
                    .extend(0.)
                    .to_array()
                    .map(|f| half::f16::from_f32(f).to_bits());
            }
        }
    }
    atlas
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn occluded_wall_receives_only_secondary_light() {
        let mut cells = vec![Cell::default(); GRID * GRID];
        for z in 0..GRID {
            for (x, n) in [(36, 1.), (46, -1.)] {
                cells[z * GRID + x] = Cell {
                    base: 0.,
                    top: 14.,
                    normal: Vec2::new(n, 0.),
                    color: Vec3::splat(0.7),
                };
            }
        }
        let sun = Vec3::new(1., 1., 0.).normalize();
        let cards = lighting(&cells, sun, Vec3::ONE);
        let shade = cards[42 * GRID + 46];
        assert_eq!(shade.direct, Vec3::ZERO);
        assert!(shade.indirect.x > 0.);
        let key = Key {
            sun,
            probe_gi: true,
            floor: 2.,
            radiance: Vec3::ONE,
            scene: (1, 1),
            center: Vec2::ZERO,
        };
        let pixels = gather(&cells, &key);
        assert_eq!(pixels.len(), WIDTH * HEIGHT);
        assert!(
            pixels
                .iter()
                .flatten()
                .all(|v| half::f16::from_bits(*v).is_finite())
        );
        assert_ne!(
            pixels[16 * WIDTH + 16],
            pixels[(16 + 2 * SIZE) * WIDTH + 16]
        );
    }
}
