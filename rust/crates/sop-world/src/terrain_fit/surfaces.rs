use super::*;
#[derive(Debug, Deserialize)]
pub(super) struct Joint {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    left: f64,
    right: f64,
    z: f64,
    slope: f64,
}
#[derive(Debug, Deserialize)]
pub(super) struct Tip {
    x: f64,
    y: f64,
    z: f64,
}
#[derive(Debug, Deserialize)]
pub(super) struct Post {
    x: f64,
    y: f64,
    z: f64,
    half: f64,
    #[serde(default)]
    vertical: bool,
}
#[derive(Debug, Deserialize)]
pub(super) struct Stair {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    length: f64,
    half: f64,
    low: f64,
    high: f64,
}
impl Fit {
    pub(super) fn index_rail(&mut self) -> Result<()> {
        for (i, p) in self.rail_bed.iter().enumerate().skip(1) {
            self.rail_cells.add([p.x, p.y], 14., 12., i)?;
        }
        Ok(())
    }
    fn railway(&self, q: Query, base: f64) -> f64 {
        if q.labelled() {
            return base;
        }
        let Query {
            x, y, reference, ..
        } = q;
        let mut h = base;
        let mut best = f64::INFINITY;
        let mut target = 0.;
        let mut half = 0.;
        for &i in self.rail_cells.at(x, y, 12.) {
            let (a, b) = (&self.rail_bed[i - 1], &self.rail_bed[i]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let den = dx * dx + dy * dy;
            let t = (((x - a.x) * dx + (y - a.y) * dy) / if den == 0. { 1. } else { den })
                .clamp(0., 1.);
            let d = (x - a.x - dx * t).powi(2) + (y - a.y - dy * t).powi(2);
            if d >= best {
                continue;
            }
            best = d;
            target = a.z + t * (b.z - a.z) - reference;
            half = a.half + t * (b.half - a.half);
        }
        if best.is_finite() {
            h += (target - h)
                * fade((best.sqrt() - half) / 7.)
                * fade(((target - h).abs() - 2.) / 1.5)
        }
        for p in &self.rail_ends {
            let (dx, dy) = ((x - p.x).abs(), (y - p.y).abs());
            let (d, t) = if p.vertical { (dx, dy) } else { (dy, dx) };
            if d >= 5. || t >= 13. {
                continue;
            }
            let delta = p.z - reference - base;
            let z = base + delta * fade((t - p.half) / 6.) * fade((delta.abs() - 2.) / 1.5);
            return h + (z - h) * fade(d / 5.);
        }
        if !self.rail_bed.is_empty() && q.edge() < 5. {
            return h + (base - h) * fade(q.edge() / 5.);
        }
        h
    }
    fn joint(&self, q: Query, h: f64) -> f64 {
        for j in &self.deck_joints {
            let (u, v) = (q.x - j.x, q.y - j.y);
            let d = u * j.dx + v * j.dy;
            let t = v * j.dx - u * j.dy;
            let outside = (t - j.left).max(-t - j.right);
            if outside >= 2. || d <= -16. || d >= 10. {
                continue;
            }
            let target = j.z - q.reference + j.slope * d;
            let w = ease(q.edge() / 2.) * ease((2. - outside) / 2.);
            if d < -1. && h > target && h < target + 2. {
                return h
                    + (target - h)
                        * ease(q.edge() / 2.)
                        * ease((2. - outside) / 2.)
                        * ease((d + 16.) / 7.);
            }
            if d < -3. {
                continue;
            }
            return h + w * ease((10. - d) / 7.) * ease((d + 3.) / 1.5) * (target - h);
        }
        h
    }
    pub(super) fn joined(&self, q: Query, h: f64) -> f64 {
        let mut h = self.joint(q, self.railway(q, h));
        if let Some(caps) = &self.caps {
            let top = caps.sample(&self.slab_caps, || f64::NAN, q.x, q.y, q.reference);
            if h > top && h < top + 4. {
                h = top
            }
        }
        if q.labelled() {
            return h;
        }
        let (mut total, mut sum, mut peak) = (0., 0., 0_f64);
        for p in &self.tram_joints {
            let d = hypot2(p.x - q.x, p.y - q.y);
            let delta = p.z - q.reference - h;
            if d >= 13. || delta.abs() >= 1.6 {
                continue;
            }
            let w = ease((13. - d) / 7.) * ease((1.6 - delta.abs()) / 0.75);
            total += w;
            sum += w * delta;
            peak = peak.max(w);
        }
        if total != 0. {
            h += peak * sum / total * ease(q.edge() / 4.)
        }
        if let Some(r) = &self.floor_index {
            r.sample(&self.floors, || h, q.x, q.y, q.reference)
        } else {
            h
        }
    }
    pub(super) fn stair(&self, q: Query, h: f64) -> f64 {
        if q.labelled() {
            return h;
        }
        let mut weight = 0.;
        let mut target = h;
        for p in &self.stairs {
            let (u, v) = (q.x - p.x, q.y - p.y);
            let w = (v * p.dx - u * p.dy).abs();
            let d = u * p.dx + v * p.dy;
            if w >= p.half + 1.5 || d < -3. || d > p.length + 3. {
                continue;
            }
            let z = p.low - q.reference + (p.high - p.low) * (d / p.length).clamp(0., 1.);
            let mix = fade(
                ((w - p.half) / 1.5)
                    .max((-d - 1.) / 2.)
                    .max((d - p.length - 1.) / 2.)
                    .max(((h - z).abs() - 0.6) / 0.4),
            );
            if mix > weight {
                weight = mix;
                target = z
            }
        }
        h + weight * (target - h)
    }
}
