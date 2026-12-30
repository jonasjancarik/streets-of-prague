//! The tram underpass at U Bulhara, below the Wilsonova off-ramp.
//! In the first native survey both modelled tracks stop short, and the
//! footprint of the bore follows just one of them. The return track can
//! end up on the viaduct 10 m above. Retain the through alignment of the
//! two tracks across the tile boundary and use one grade for both rails.

use crate::{
    MapIndex, TileMetadata,
    levels::Kind,
    static_tram::{DeckRail, Rail},
};
type Point = [f64; 2];
mod lining;
pub(crate) use lining::lining;
struct Portal {
    boundary: &'static [Point],
    rails: [&'static [Point]; 2],
    old_corner: Point,
    old_count: usize,
}

// Generated Prague data from tiles 60_63 and 61_63 on 19 December.
// These are the two short level -1 spans and the matching floor polygons.
// There is no road edge through this tram-only passage.
const WEST: Portal = Portal {
    boundary: &[
        [-2074.99, 2888.36],
        [-2083.29, 2888.35],
        [-2091.68, 2889.18],
        [-2091.18, 2894.16],
        [-2088.38, 2893.88],
        [-2088.24, 2897.03],
        [-2077.38, 2896.55],
        [-2067.33, 2897.47],
        [-2063.84, 2898.27],
        [-2063.84, 2889.71],
    ],
    rails: [
        &[
            [-2091.43, 2891.67],
            [-2083.29, 2890.85],
            [-2074.99, 2890.86],
            [-2063.84, 2892.23],
        ],
        &[
            [-2063.84, 2895.7],
            [-2066.94, 2895.],
            [-2077.32, 2894.04],
            [-2088.35, 2894.53],
        ],
    ],
    old_corner: [-2063.84, 2887.56],
    old_count: 4,
};
const EAST: Portal = Portal {
    boundary: &[
        [-2058.03, 2899.58],
        [-2048.29, 2903.16],
        [-2039.78, 2907.61],
        [-2030.52, 2914.22],
        [-2027.62, 2910.16],
        [-2029.55, 2908.77],
        [-2027.68, 2905.95],
        [-2038.42, 2898.85],
        [-2046.81, 2894.81],
        [-2054.21, 2892.09],
        [-2063.84, 2889.71],
        [-2063.84, 2898.27],
    ],
    rails: [
        &[
            [-2063.84, 2892.23],
            [-2063.73, 2892.24],
            [-2055.07, 2894.44],
            [-2047.89, 2897.06],
            [-2039.5, 2901.1],
            [-2029.06, 2908.03],
        ],
        &[
            [-2029.07, 2912.19],
            [-2038.47, 2905.48],
            [-2047.27, 2900.87],
            [-2057.32, 2897.18],
            [-2063.84, 2895.7],
        ],
    ],
    old_corner: [-2053.55, 2890.07],
    old_count: 10,
};

// Further east the same survey omitted the two street tracks beneath
// the railway viaduct. They stay at road level, even under the bridge.
// The corrected survey cuts both lines at the same north tile boundary.
const VIADUCT_SOUTH: [&[Point]; 2] = [
    &[[-1927.13, 2930.67], [-1904.26, 2918.45]],
    &[[-1902.65, 2921.22], [-1920.36, 2930.67]],
];
const VIADUCT_NORTH: [&[Point]; 2] = [
    &[[-1961.02, 2947.97], [-1957.78, 2947.05], [-1927.13, 2930.67]],
    &[[-1920.36, 2930.67], [-1958.46, 2950.99]],
];

fn viaduct(j: i32, rails: &mut Vec<Rail>) {
    let (old_count, missing) = match j {
        63 => (5, VIADUCT_SOUTH),
        64 => (4, VIADUCT_NORTH),
        _ => return,
    };
    let trams = || rails.iter().filter(|r| r.kind == "tram");
    // Both interior ends must be dangling and neither seam may already
    // be occupied. Leave partial, updated and differently routed maps alone.
    if trams().count() != old_count
        || !missing.iter().all(|p| {
            [p[0], p[p.len() - 1]].into_iter().all(|end| {
                let expected = usize::from(end[1] != 2930.67);
                trams()
                    .filter(|r| r.pts.first() == Some(&end) || r.pts.last() == Some(&end))
                    .count() == expected
            })
        })
    {
        return;
    }
    rails.extend(missing.map(|pts| Rail {
        kind: "tram".into(),
        pts: pts.to_vec(),
    }));
}

pub(crate) fn fit(t: &mut TileMetadata, index: &MapIndex) {
    if index.area != "praha" || index.reference() != 180. {
        return;
    }
    if t.i == 61
        && t.deck_rails.as_ref().is_some_and(Vec::is_empty)
        && let Some(rails) = &mut t.rails
    {
        viaduct(t.j, rails);
    }
    let portal = match (t.i, t.j) {
        (60, 63) => &WEST,
        (61, 63) => &EAST,
        _ => return,
    };
    let Some(s) = t
        .structures
        .iter_mut()
        .find(|s| s.level == -1 && s.kind == Kind::Tunnel)
    else {
        return;
    };
    let [poly] = s.polys.as_mut_slice() else {
        return;
    };
    let [ring] = poly.as_mut_slice() else { return };
    let Some(tracks) = &mut t.deck_rails else {
        return;
    };

    // Repair only the recognised incomplete survey, once. Never replace
    // a new alignment or alter a map which already contains other rails.
    if tracks.is_empty() && ring.len() == portal.old_count && ring[0] == portal.old_corner {
        let connects = |end: Point| {
            t.rails.iter().flatten().any(|r| {
                r.kind == "tram" && (r.pts.first() == Some(&end) || r.pts.last() == Some(&end))
            })
        };
        if !portal
            .rails
            .iter()
            .all(|pts| connects(pts[0]) || connects(*pts.last().unwrap()))
        {
            return;
        }
        *ring = portal.boundary.to_vec();
        tracks.extend(portal.rails.map(|pts| DeckRail {
            level: -1,
            pts: pts.to_vec(),
        }));
    }
    t.bulhar = ring.as_slice() == portal.boundary
        && portal
            .rails
            .iter()
            .all(|p| tracks.iter().any(|r| r.level == -1 && r.pts == *p));
}

// Cross sections from the two line 9 centre lines, in the surveyed
// east/north basis. Heights are relative to the Prague datum. The outer
// anchors are the open road on both sides. The bottom and the two changes
// of slope follow the tunnel grids. Gate tangents are shared by adjoining
// spans so that the two portals and the boundary inside have no step.
struct Gate {
    centre: Point,
    tangent: Point,
    height: f64,
    grade: f64,
}
impl Gate {
    fn along(&self, x: f64, y: f64) -> f64 {
        (x - self.centre[0]) * self.tangent[0] + (y - self.centre[1]) * self.tangent[1]
    }
    fn across(&self, x: f64, y: f64) -> f64 {
        (y - self.centre[1]) * self.tangent[0] - (x - self.centre[0]) * self.tangent[1]
    }
}
const fn gate(centre: Point, tangent: Point, height: f64, grade: f64) -> Gate {
    Gate {
        centre,
        tangent,
        height,
        grade,
    }
}
const PROFILE: [Gate; 15] = [
    gate([-2115.77, 2901.22], [0.91625, -0.40060], 19.150, 0.003),
    gate([-2106.85, 2897.32], [0.93894, -0.34408], 19.160, -0.002),
    gate([-2098.36, 2894.84], [0.97424, -0.22553], 19.030, -0.034),
    gate([-2087.80, 2892.91], [0.99461, -0.10373], 18.480, -0.062),
    gate([-2076.02, 2892.51], [0.99989, 0.01502], 17.796, -0.057),
    gate([-2069.16, 2893.19], [0.99153, 0.12990], 17.412, -0.053),
    gate([-2062.51, 2894.28], [0.97911, 0.20331], 17.152, -0.019),
    gate([-2055.82, 2895.96], [0.95594, 0.29358], 17.228, 0.033),
    gate([-2049.29, 2898.34], [0.92111, 0.38931], 17.514, 0.044),
    gate([-2041.34, 2902.08], [0.87238, 0.48882], 17.866, 0.035),
    gate([-2032.30, 2907.86], [0.80072, 0.59904], 18.167, 0.013),
    gate([-2022.56, 2916.13], [0.74814, 0.66354], 18.279, 0.012),
    gate([-2013.02, 2924.96], [0.73375, 0.67942], 18.627, 0.052),
    gate([-2005.68, 2931.76], [0.73359, 0.67959], 19.257, 0.064),
    gate([-1998.35, 2938.55], [0.73361, 0.67957], 19.900, 0.064),
];

fn profile(x: f64, y: f64) -> Option<(f64, f64)> {
    if !(-2122. ..-1992.).contains(&x) || !(2883. ..2944.).contains(&y) {
        return None;
    }
    for span in PROFILE.windows(2) {
        let a = &span[0];
        let b = &span[1];
        let before = a.along(x, y);
        let after = b.along(x, y);
        if before < 0. || after > 0. {
            continue;
        }
        let t = before / (before - after);
        let distance = (a.across(x, y) * (1. - t) + b.across(x, y) * t).abs();
        if distance > 6. {
            return None;
        }
        let length = (b.centre[0] - a.centre[0]).hypot(b.centre[1] - a.centre[1]);
        let h = a.height
            + (b.height - a.height) * ease(t)
            + length * t * (1. - t) * (a.grade * (1. - t) - b.grade * t);
        return Some((h, distance));
    }
    None
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(crate) fn floor(x: f64, y: f64) -> Option<f64> {
    profile(x, y).map(|p| p.0)
}

impl crate::bounded::World {
    /// A seated driver sees into the passage before the leading bogie reaches
    /// level -1. Keep the existing bore open through both portals, including
    /// the trailing mirror view, only while the eye follows the rail grade.
    pub fn sees_tram_portal(&self, [x, h, z]: [f64; 3]) -> bool {
        self.tiles[0].metadata.bulhar
            && profile(x, -z)
                .is_some_and(|(floor, d)| d < 4.5 && (0.25..=4.5).contains(&(h - floor)))
    }
}

/// Both approach surfaces meet the bore on the exposed portions of the
/// rails. The upper road, the bridges and the ground beyond the track
/// shoulders retain their independent surveyed elevations.
pub(crate) fn approach(x: f64, y: f64, h: f64, depth: impl FnOnce() -> f64) -> f64 {
    let Some((floor, d)) = profile(x, y) else {
        return h;
    };
    let delta = floor + depth() - h;
    // The survey slopes abruptly up to the ramp inside the eastern
    // opening. Some clipped road triangles use one vertex from that
    // upper lip and another already on the apron. Seat the last strip
    // on the grade across *both* rail ends. The fall-off ends before
    // the nearest edge of the road overhead.
    let [a, b] = EAST.rails;
    let [ax, ay] = a[a.len() - 1];
    let [bx, by] = b[0];
    let dx = bx - ax;
    let dy = by - ay;
    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    let mouth = ease((3.0 - (x - ax - t * dx).hypot(y - ay - t * dy)) / 1.3);
    let weight = ease((5.5 - d) / 2.)
        * ease((x + 2115.) / 9.)
        * ease((2930.67 - y) / 6.)
        * ease((3. - delta.abs()) / 0.8).max(mouth * ease((7. - delta.abs()) / 0.8));
    h + delta * weight
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_only_the_two_dangling_street_tracks_once() {
        for (j, missing, n) in [(63, VIADUCT_SOUTH, 5), (64, VIADUCT_NORTH, 4)] {
            let mut rails = Vec::new();
            for line in missing {
                let end = if line[0][1] == 2930.67 { *line.last().unwrap() } else { line[0] };
                rails.push(Rail { kind: "tram".into(), pts: vec![end, [end[0] + 1., end[1]]] });
            }
            for i in 2..n {
                rails.push(Rail { kind: "tram".into(), pts: vec![[i as f64, 0.], [i as f64, 10.]] });
            }
            rails[0].pts[0][0] += 1.;
            viaduct(j, &mut rails);
            assert_eq!(rails.len(), n);
            rails[0].pts[0][0] -= 1.;
            viaduct(j, &mut rails);
            viaduct(j, &mut rails);
            assert_eq!(rails.len(), n + 2);
            assert_eq!(rails[n].pts, missing[0]);
            assert_eq!(rails[n + 1].pts, missing[1]);
        }
    }

    #[test]
    fn both_pairs_of_rails_share_the_grade_through_the_curve() {
        for g in &PROFILE[1..PROFILE.len() - 1] {
            for across in [-2.4, -0.8, 0., 0.8, 2.4] {
                let x = g.centre[0] - across * g.tangent[1];
                let y = g.centre[1] + across * g.tangent[0];
                let at = |s: f64| floor(x + s * g.tangent[0], y + s * g.tangent[1]).unwrap();
                assert!((at(0.) - g.height).abs() < 1e-8);
                assert!((at(-0.02) - at(0.02)).abs() < 0.003);
                assert!((at(-0.02) + at(0.02) - 2. * at(0.)).abs() < 0.0002);
            }
        }
    }

    #[test]
    fn leave_crossing_decks_and_distant_ground_alone() {
        let [x, y] = PROFILE[6].centre;
        let h = PROFILE[6].height;
        let depth = 0.105;
        assert_eq!(approach(x, y, h + 10., || depth), h + 10.);
        assert_eq!(approach(x, y, h - 4., || depth), h - 4.);
        assert!((approach(x, y, h + 1.4, || depth) - depth - h).abs() < 1e-9);
        assert_eq!(approach(x, y + 9., 12., || unreachable!()), 12.);
        assert!(floor(x + 500., y).is_none());
    }
}
