//! Which tree or bush stands where. The map says only birch, conifer or in flower, so
//! the rest is inferred for the picture: streets are planted with one kind, so a tree's
//! kind follows its neighbourhood, and now and then a replacement breaks the row.

/// Order of species in crowns.wgsl.
const LIME: u32 = 0;
const MAPLE: u32 = 1;
const PLANE: u32 = 2;
const CHESTNUT: u32 = 3;
const SMALL: u32 = 4;
const GINKGO: u32 = 5;
/// False acacia, common in Prague's parks and on its slopes.
const ROBINIA: u32 = 6;
pub(super) const SPRUCE: u32 = 7;
pub(super) const PINE: u32 = 8;
pub(super) const ARCHING: u32 = 9;
const DENSE: u32 = 10;
const JUNIPER: u32 = 11;

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt;
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// `at` is the tree's place, `year` its packed calendar number (1.75 birch, 1.6875
/// ginkgo, 2 and up in flower, `big` a crown of five metres or more.
pub(super) fn at([x, z]: [f32; 2], year: f32, big: bool) -> u32 {
    let year = year.rem_euclid(4.);
    if year == sop_world::tree_instances::GINKGO_YEAR as f32 {
        return GINKGO;
    }
    if year >= 1.5 {
        return SMALL;
    }
    let own = hash(x.floor() as i32, z.floor() as i32, 7);
    // The nearest of the jittered middles of 110 m squares, so that no border is straight.
    const SIDE: f32 = 110.;
    let [cx, cz] = [x, z].map(|v| (v / SIDE).floor() as i32);
    let mut best = (f32::INFINITY, 0.);
    for i in cx - 1..=cx + 1 {
        for j in cz - 1..=cz + 1 {
            let dx = (i as f32 + hash(i, j, 1)) * SIDE - x;
            let dz = (j as f32 + hash(i, j, 2)) * SIDE - z;
            let d = dx * dx + dz * dz;
            if d < best.0 {
                best = (d, hash(i, j, 3));
            }
        }
    }
    let pick = if own < 0.10 { own * 10. } else { best.1 };
    match pick {
        p if p < 0.42 => LIME,
        p if p < 0.64 => MAPLE,
        p if p < 0.77 => PLANE,
        p if p < 0.87 => CHESTNUT,
        p if p < 0.94 || big => ROBINIA,
        _ => SMALL,
    }
}

/// Conifers: mostly spruce, with groups of pines. Young ones are always spruces.
pub(super) fn conifer([x, z]: [f32; 2], radius: f32) -> u32 {
    let group = hash((x / 45.).floor() as i32, (z / 45.).floor() as i32, 11);
    let own = hash(x.floor() as i32, z.floor() as i32, 12);
    if radius > 1.9 && own < if group < 0.3 { 0.85 } else { 0.08 } { PINE } else { SPRUCE }
}

/// Bushes. The low and wide evergreen ones are junipers. Of the others some hang over, like
/// forsythia, more often those that flower, and the rest are dense, like privet.
pub(super) fn bush([x, z]: [f32; 2], year: f32, radius: f32, height: f32) -> u32 {
    let evergreen = year.rem_euclid(4.) < 1.5;
    if evergreen && height < 0.80 * radius {
        return JUNIPER;
    }
    let arching = if evergreen { 0.35 } else { 0.65 };
    if hash(x.floor() as i32, z.floor() as i32, 13) < arching { ARCHING } else { DENSE }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_evergreen_and_bush_appears() {
        let mut seen = [0; 12];
        for i in 0..100 {
            for j in 0..100 {
                let at = [i as f32 * 9.7 - 500., j as f32 * 8.3];
                assert_eq!(super::conifer(at, 1.5), super::SPRUCE);
                seen[super::conifer(at, 2.8) as usize] += 1;
                seen[super::bush(at, 2.4, 1.2, 1.4) as usize] += 1;
                seen[super::bush(at, 1., 1.2, 0.8) as usize] += 1;
            }
        }
        assert!(seen[7] > 5_000 && seen[8] > 1_500, "{seen:?}");
        assert!(seen[9] > 5_000 && seen[10] > 2_000 && seen[11] == 10_000, "{seen:?}");
    }
    #[test]
    fn rows_share_a_species_and_the_city_has_them_all() {
        let mut seen = [0; 7];
        let mut changes = 0;
        for row in 0..60 {
            let z = row as f32 * 73. - 2000.;
            let mut last = 9;
            for k in 0..200 {
                let s = super::at([k as f32 * 8. - 4100., z], 0.3, false);
                assert_eq!(s, super::at([k as f32 * 8. - 4100., z], 0.3, false));
                seen[s as usize] += 1;
                changes += u32::from(s != last);
                last = s;
            }
        }
        assert!([0, 1, 2, 3, 4, 6].iter().all(|&s| seen[s] > 400), "{seen:?}");
        assert!(changes < 12_000 / 3, "{changes} changes along 12,000 trees");
        assert!((0..500).all(|k| super::at([k as f32 * 31., 5.], 1.75, true) == 4));
        assert!((0..500).all(|k| super::at([k as f32 * 31., 5.], 1.6875 + 4. * 77., k % 2 == 0) == 5));
        assert!((0..500).all(|k| super::at([k as f32 * 31., 5.], 0.1, true) != 4));
    }
}
