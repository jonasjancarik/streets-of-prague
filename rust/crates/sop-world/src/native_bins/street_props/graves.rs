//! The graves of Prague's cemeteries, which the map's tiles know only as parks. The outlines
//! and the way the paths run come from assets/street-props/cemeteries.py. Rows of four stand
//! back to back on a grid that belongs to the cemetery, so neighbouring tiles continue each
//! other's; where a path, a tree or a tile's edge is in the way, single graves fill in.
use super::*;
use std::sync::OnceLock;
type P2 = [f64; 2];

/// Rows, graves and tombs on one tile, besides the LIMIT of what stands in streets.
pub(super) const PIECES: usize = 3800;
/// From one row of four to the next, and from one pair of rows to the next.
const ALONG: f64 = 5.95;
const PAIR: f64 = 6.1;
/// Between neighbours in a row, as graves.py has it.
const PITCH: f64 = 1.35;
/// Old Jewish cemeteries have no paths between their rows.
const CLOSE: P2 = [5.5, 2.5];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Faith {
    Town,
    Old,
    Jewish,
    JewishOld,
}
#[derive(serde::Deserialize)]
struct Cemetery {
    kind: Faith,
    turn: f64,
    /// Millionths of a degree, longitude first.
    rings: Vec<Vec<P2>>,
}
fn cemeteries() -> &'static [Cemetery] {
    static ALL: OnceLock<Vec<Cemetery>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_slice(include_bytes!("../../../../../assets/cemeteries-v1.json")).expect("the cemeteries are part of the program"))
}
fn size(ring: &[P2]) -> f64 {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.
}

/// One cemetery in the city's metres, closed rings, with the axes of its rows.
struct Ground {
    kind: Faith,
    area: f64,
    rings: Vec<Vec<P2>>,
    from: P2,
    along: P2,
}
impl Ground {
    fn at(&self, u: f64, v: f64) -> P2 {
        let [x, y] = self.along;
        [self.from[0] + x * u - y * v, self.from[1] + y * u + x * v]
    }
    fn own(&self, p: P2) -> P2 {
        let (dx, dy) = (p[0] - self.from[0], p[1] - self.from[1]);
        [dx * self.along[0] + dy * self.along[1], dy * self.along[0] - dx * self.along[1]]
    }
    /// Within the walls and not right at them.
    fn within(&self, p: P2, off: f64) -> bool {
        super::sports::inside(p, &self.rings) && self.rings.iter().all(|r| away(r, p[0], p[1]) > off)
    }
}
struct Laid<'a, 'b> {
    ground: &'a Ground,
    /// Paths and half their widths.
    paths: &'b [(&'b [P2], f64)],
    /// Tombs and water points, which the rows keep off.
    kept: Vec<[f64; 3]>,
    from: usize,
}

/// How a neighbourhood of about forty metres was filled: 0 lately, 1 over a century, 2 long ago.
fn age(g: &Ground, p: P2) -> usize {
    let [u, v] = g.own(p);
    let draw = unit((u / 42.).floor() * 42. + g.from[0], (v / 36.).floor() * 36. + g.from[1], 0x67a1);
    match g.kind {
        Faith::Old => if draw < 0.2 { 1 } else { 2 },
        _ if g.area > 80_000. => if draw < 0.34 { 0 } else if draw < 0.72 { 1 } else { 2 },
        _ => if draw < 0.55 { 0 } else if draw < 0.92 { 1 } else { 2 },
    }
}

impl Placer<'_> {
    /// A piece over sloping ground: its foot follows the slope and what stands in it stays
    /// upright. None where the ground is no plane or falls too steeply.
    pub(super) fn sloped(&self, [x, y]: P2, facing: P2, half: P2) -> Option<[f32; 16]> {
        let row = [-facing[1], facing[0]];
        let h = |a: f64, b: f64| self.around.world.ground(x + row[0] * a + facing[0] * b, y + row[1] * a + facing[1] * b);
        let (l, r, f, b, mid) = (h(-half[0], 0.), h(half[0], 0.), h(0., half[1]), h(0., -half[1]), h(0., 0.));
        let (across, deep) = ((r - l) / (2. * half[0]), (f - b) / (2. * half[1]));
        let level = (l + r + f + b + 2. * mid) / 6.;
        if !level.is_finite() || across.abs() > 0.3 || deep.abs() > 0.3 || [(l + r) / 2., (f + b) / 2., mid].iter().any(|v| (v - level).abs() > 0.16) {
            return None;
        }
        let mut m = matrix(x, y, level - 0.015, facing[0].atan2(-facing[1]));
        (m[1], m[9]) = (across as f32, deep as f32);
        Some(m)
    }
    fn lay(&mut self, laid: &Laid, model: Model, at: P2, facing: P2, half: P2) -> bool {
        if self.props.len() - laid.from >= PIECES {
            return false;
        }
        let Some(matrix) = self.sloped(at, facing, half) else { return false };
        self.props.push(Prop { model, design: design(at[0], at[1]), matrix });
        true
    }
    /// Room for something `wide` along the row and `deep` along the way it faces.
    fn grave_fits(&self, laid: &Laid, [x, y]: P2, facing: P2, [wide, deep]: P2, off: f64) -> bool {
        let row = [-facing[1], facing[0]];
        let n = (wide / 1.2).ceil() as i32;
        let place = |a: f64, b: f64| [x + row[0] * a + facing[0] * b, y + row[1] * a + facing[1] * b];
        let spots = || (0..=n).flat_map(|i| [-0.5, 0., 0.5].map(|b| place((f64::from(i) / f64::from(n) - 0.5) * wide, b * deep)));
        spots().all(|p| {
            laid.paths.iter().all(|(line, half)| away(line, p[0], p[1]) > half + 0.35)
                && laid.kept.iter().all(|k| (k[0] - p[0]).hypot(k[1] - p[1]) > k[2])
                && laid.ground.within(p, off)
        }) && spots().all(|p| self.field(p, 0.25))
    }
    pub(super) fn graves(&mut self, cancelled: &impl Fn() -> bool) -> Result<()> {
        let world = self.around.world;
        let t = &world.tiles[0].metadata;
        let [x0, y0, x1, y1] = t.r#box;
        let from = self.props.len();
        let projection = world.index.projection()?;
        for c in cemeteries() {
            ensure!(!cancelled(), "graves cancelled");
            let local = |p: &P2| projection.to_local(p[0] / 1e6, p[1] / 1e6);
            // Most lie nowhere near: a degree is never less than 60 km here.
            let first = local(&c.rings[0][0])?;
            let reach = c.rings[0].iter().fold(0f64, |m, p| m.max((p[0] - c.rings[0][0][0]).hypot(p[1] - c.rings[0][0][1]))) * 0.12;
            if first[0] + reach < x0 || first[0] - reach > x1 || first[1] + reach < y0 || first[1] - reach > y1 {
                continue;
            }
            let mut rings = c.rings.iter().map(|r| r.iter().map(local).collect::<Result<Vec<_>, _>>()).collect::<Result<Vec<_>, _>>()?;
            let area = size(&rings[0]).abs();
            rings.iter_mut().for_each(|r| r.push(r[0]));
            // East as the city's axes have it.
            let east = local(&[c.rings[0][0][0] + 1000., c.rings[0][0][1]])?;
            let turn = c.turn.to_radians() + (east[1] - first[1]).atan2(east[0] - first[0]);
            let ground = Ground { kind: c.kind, area, rings, from: first, along: [turn.cos(), turn.sin()] };
            let near = |line: &[P2]| line.iter().any(|p| p[0] > x0 - 60. && p[0] < x1 + 60. && p[1] > y0 - 60. && p[1] < y1 + 60.);
            let paths = t.walk.iter().chain(&t.drive).filter(|s| near(&s.pts)).map(|s| (&s.pts[..], s.width.unwrap_or(2.4).clamp(1.2, 8.) / 2.)).collect::<Vec<_>>();
            let mut laid = Laid { ground: &ground, paths: &paths, kept: Vec::new(), from };
            if !matches!(c.kind, Faith::JewishOld) {
                self.water_points(&mut laid);
            }
            if matches!(c.kind, Faith::Town | Faith::Old) && ground.area > 9000. {
                self.wall_tombs(&mut laid);
            }
            self.rows(&mut laid, cancelled)?;
        }
        Ok(())
    }
    /// A tap with its cans, and the cage for faded flowers, every fifty metres or so of path.
    fn water_points(&mut self, laid: &mut Laid) {
        for (line, half) in laid.paths {
            for p in line.windows(2) {
                let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
                let len = dx.hypot(dy);
                let (tx, ty) = (dx / len.max(1e-9), dy / len.max(1e-9));
                for k in 0..(len / 4.) as usize {
                    let s = (k as f64 + 0.5) * 4.;
                    let side = if unit(p[0][0] + s, p[0][1], 0x67b1) < 0.5 { -1. } else { 1. };
                    let n = [-ty * side, tx * side];
                    let at = |a: f64, out: f64| [p[0][0] + tx * (s + a) + n[0] * (half + out), p[0][1] + ty * (s + a) + n[1] * (half + out)];
                    let (tap, facing) = (at(0., 1.05), [-n[0], -n[1]]);
                    if laid.kept.iter().any(|q| (q[0] - tap[0]).hypot(q[1] - tap[1]) < 55.)
                        || !self.grave_fits(laid, at(0., 1.25), facing, [3., 0.9], 1.2)
                        || !self.lay(laid, Model::WaterPoint, tap, facing, [1.4, 0.4])
                    {
                        continue;
                    }
                    laid.kept.push([tap[0], tap[1], 2.1]);
                    let cage = at(3.4, 1.05);
                    if self.grave_fits(laid, at(3.4, 1.2), facing, [1.5, 0.8], 1.2) && self.lay(laid, Model::GraveWaste, cage, facing, [0.7, 0.4]) {
                        laid.kept.push([cage[0], cage[1], 1.3]);
                    }
                }
            }
        }
    }
    /// Family tombs along stretches of the wall.
    fn wall_tombs(&mut self, laid: &mut Laid) {
        const WIDE: f64 = 4.1;
        let ground = laid.ground;
        let left = size(&ground.rings[0][1..]) > 0.;
        for p in ground.rings[0].windows(2) {
            let (dx, dy) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
            let len = dx.hypot(dy);
            let n = (len / WIDE) as usize;
            let (tx, ty) = (dx / len.max(1e-9), dy / len.max(1e-9));
            let facing = if left { [-ty, tx] } else { [ty, -tx] };
            for k in 0..n {
                let s = (len - n as f64 * WIDE) / 2. + (k as f64 + 0.5) * WIDE;
                let stretch = unit(p[0][0] + (s / 33.).floor(), p[0][1], 0x67c1);
                if stretch > 0.45 || unit(p[0][0] + s, p[0][1], 0x67c2) < 0.18 {
                    continue;
                }
                // The outline and the surveyed wall may be a metre or two apart.
                for out in [0.8, 1.3, 1.9, 2.6] {
                    let at = [p[0][0] + tx * s + facing[0] * out, p[0][1] + ty * s + facing[1] * out];
                    let middle = [at[0] + facing[0] * 0.25, at[1] + facing[1] * 0.25];
                    if self.grave_fits(laid, middle, facing, [3.5, 1.5], 0.1) {
                        if self.lay(laid, Model::TombWall, at, facing, [1.7, 0.6]) {
                            laid.kept.extend([-1., 0., 1.].map(|k| [at[0] + tx * k * 1.2 + facing[0] * 0.3, at[1] + ty * k * 1.2 + facing[1] * 0.3, 1.45]));
                        }
                        break;
                    }
                }
            }
        }
    }
    fn rows(&mut self, laid: &mut Laid, cancelled: &impl Fn() -> bool) -> Result<()> {
        use Model::*;
        let ground = laid.ground;
        let close = ground.kind == Faith::JewishOld;
        let [wide, deep] = if close { CLOSE } else { [ALONG, PAIR] };
        let [x0, y0, x1, y1] = self.around.world.tiles[0].metadata.r#box;
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| ground.own(p));
        let span = |k: usize, step: f64| {
            let (lo, hi) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c[k]), hi.max(c[k])));
            ((lo / step).floor() as i64, (hi / step).ceil() as i64)
        };
        let ((i0, i1), (j0, j1)) = (span(0, wide), span(1, deep));
        let front = [-ground.along[1], ground.along[0]];
        let back = front.map(|v| -v);
        for j in j0..=j1 {
            ensure!(!cancelled(), "graves cancelled");
            for i in i0..=i1 {
                let (u, v) = (i as f64 * wide, j as f64 * deep);
                let p = ground.at(u, v);
                if p[0] < x0 - 4. || p[0] > x1 + 4. || p[1] < y0 - 4. || p[1] > y1 + 4. || !super::sports::inside(p, &ground.rings) && !ground.within(ground.at(u + 2.5, v), 0.) && !ground.within(ground.at(u - 2.5, v), 0.) {
                    continue;
                }
                let draw = |salt| unit(p[0], p[1], salt);
                if close {
                    // Eight centuries of burials keep no straight lines.
                    let (sway, turn) = ((draw(0x67d5) - 0.5) * 0.9, (draw(0x67d6) - 0.5) * 0.36);
                    let p = ground.at(u + if j % 2 == 0 { 0. } else { wide / 2. } + sway, v + (draw(0x67d7) - 0.5) * 0.7);
                    let front = [front[0] * turn.cos() - front[1] * turn.sin(), front[1] * turn.cos() + front[0] * turn.sin()];
                    if self.grave_fits(laid, p, front, [5.0, 1.7], 0.7) {
                        let model = if draw(0x67d1) < 0.5 { GravesOldJewish } else { GravesOldJewishSecond };
                        self.lay(laid, model, p, front, [2.4, 0.9]);
                    }
                    continue;
                }
                let age = age(ground, p);
                let jewish = ground.kind == Faith::Jewish;
                // Here and there a family tomb takes the depth of both rows.
                if !jewish && draw(0x67d2) < [0.004, 0.02, 0.05][age] && self.grave_fits(laid, p, front, [3.6, 4.2], 1.2) {
                    let model = if draw(0x67d3) < 0.35 { TombChapel } else { TombPortal };
                    if self.lay(laid, model, p, if draw(0x67d4) < 0.5 { front } else { back }, [1.5, 1.7]) {
                        laid.kept.push([p[0], p[1], 2.3]);
                    }
                }
                for (side, facing) in [(1.27, front), (-1.27, if jewish { front } else { back })] {
                    let at = ground.at(u, v + side);
                    let draw = |salt| unit(at[0], at[1], salt);
                    let pick = |all: &[Model], salt| all[(draw(salt) * all.len() as f64) as usize];
                    // Where nobody was buried yet, or no longer is.
                    let free = if ground.kind == Faith::Old { 0.22 } else { 0.05 };
                    if draw(0x67e1) > free && self.grave_fits(laid, at, facing, [3. * PITCH + 0.9, 2.], 1.1) {
                        let model = match age {
                            _ if jewish => pick(&[GravesJewish, GravesJewishSecond], 0x67e2),
                            0 => pick(&[GravesModern, GravesModernSecond, GravesModern, GravesModernSecond, GravesMixedSecond], 0x67e2),
                            1 => pick(&[GravesMixed, GravesMixedSecond, GravesModernSecond], 0x67e2),
                            _ => pick(&[GravesOld, GravesOldSecond, GravesOld, GravesOldSecond, GravesMixed], 0x67e2),
                        };
                        if self.lay(laid, model, at, facing, [2.3, 0.95]) {
                            continue;
                        }
                    }
                    for k in 0..4 {
                        let at = ground.at(u + (f64::from(k) - 1.5) * PITCH, v + side);
                        let draw = unit(at[0], at[1], 0x67f1);
                        if draw < free * 3. || !self.grave_fits(laid, at, facing, [0.9, 2.], 0.9) {
                            continue;
                        }
                        let all: &[Model] = match age {
                            _ if jewish => &[GraveTablet],
                            0 => &[GraveModern, GraveModernSecond, GraveModern, GravePillar],
                            1 => &[GraveModernSecond, GraveTablet, GravePillar, GraveObelisk],
                            _ => &[GraveForgotten, GraveTablet, GraveObelisk, GraveCross],
                        };
                        let model = all[(unit(at[0], at[1], 0x67f2) * all.len() as f64) as usize];
                        self.lay(laid, model, at, facing, [0.45, 0.95]);
                    }
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cemetery_has_an_outline_and_a_direction() {
        let all = cemeteries();
        assert!(all.len() > 100 && all.iter().any(|c| c.kind == Faith::JewishOld));
        for c in all {
            assert!((0. ..90.).contains(&c.turn) && c.rings.iter().all(|r| r.len() > 2));
            assert!(c.rings[0].iter().all(|p| (14.2e6..14.8e6).contains(&p[0]) && (49.9e6..50.2e6).contains(&p[1])));
        }
    }
    #[test]
    fn a_cemeterys_own_axes_lead_back() {
        let square = vec![[0., 0.], [90., 0.], [90., 60.], [0., 60.], [0., 0.]];
        let g = Ground { kind: Faith::Town, area: 5400., rings: vec![square], from: [5., -3.], along: [0.6, 0.8] };
        let [u, v] = g.own(g.at(12., -7.));
        assert!((u - 12.).abs() < 1e-9 && (v + 7.).abs() < 1e-9);
        assert!(g.within([20., 20.], 5.) && !g.within([20., 2.], 5.) && !g.within([95., 20.], 0.));
    }
}
