use super::*;
#[derive(Deserialize, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Section {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    left: f64,
    right: f64,
    z: f64,
    slope: f64,
    grade: f64,
    rough: bool,
    bank_rise: Option<f64>,
    steady: bool,
    underpass: bool,
    dip: bool,
    shoulder: bool,
    rail: bool,
    crossing: bool,
    shared: bool,
}
impl Fit {
    pub(super) fn index_sections(&mut self) -> Result<()> {
        for (i, p) in self.sections.iter().enumerate() {
            if p.bank_rise == Some(0.) {
                continue;
            }
            let mid = if p.bank_rise.is_some() {
                (p.left + 2.5) / 2.
            } else {
                0.
            };
            let r = if mid != 0. {
                hypot2(mid, 3.)
            } else {
                p.left.max(p.right) + if p.rail { 11. } else { 7. }
            };
            self.section_cells
                .add([p.x - mid * p.dy, p.y + mid * p.dx], r, 8., i)?;
        }
        Ok(())
    }
    pub(super) fn sections_at(&self, q: Query, h: f64) -> f64 {
        let Query {
            x,
            y,
            reference,
            side,
            ..
        } = q;
        if side == Some(1) {
            return h;
        }
        let edge = q.edge();
        let (
            mut xx,
            mut xy,
            mut correction,
            mut weights,
            mut road,
            mut count,
            mut total,
            mut sum,
            mut amount,
        ) = (0., 0., 0., 0., 0., 0., 0., 0., 0.);
        let (mut peak, mut share, mut blend, mut cut, mut fill) =
            (0_f64, 0_f64, 0_f64, 0_f64, 0_f64);
        for &i in self.section_cells.at(x, y, 8.) {
            let p = &self.sections[i];
            let (u, v) = (x - p.x, y - p.y);
            let d = u * p.dx + v * p.dy;
            if d.abs() >= 6. {
                continue;
            }
            let off = v * p.dx - u * p.dy;
            let extra = (off - p.left).max(-off - p.right);
            if extra >= if p.rail { 10. } else { 2.5 } {
                continue;
            }
            let delta = p.z - reference + d * p.grade + off * p.slope - h;
            let along = ease((6. - d.abs()) / 5.);
            let taper = along * ease((2.5 - extra) / 2.5);
            if p.bank_rise.is_some() {
                if q.labelled() || off <= 0. || d.abs() >= 3. {
                    continue;
                }
                let strength = ease(off / 0.7)
                    * ease((2.5 - extra) / 2.2)
                    * ease(edge / 3.)
                    * ease((3. - d.abs()) / 2.)
                    * ease((1.6 - delta.abs()) / 0.6);
                let w = strength * (-d * d / 3.).exp();
                correction += delta * w;
                weights += w;
                peak = peak.max(strength);
                continue;
            }
            if p.shared {
                let w = taper * ease((2.5 - delta.abs()) / 0.8);
                if w != 0. {
                    return h + delta * w;
                }
                continue;
            }
            if p.crossing {
                let w = (-d * d / 8.).exp();
                road += delta * w;
                count += w;
                share = share.max(ease((2.5 - extra) / 2.) * ease(edge / 3.) * along);
                continue;
            }
            if p.shoulder || p.rail {
                if q.labelled() || d.abs() >= 4. {
                    continue;
                }
                let across = if p.rail {
                    ease((10. - extra) / 10.)
                } else {
                    ease((extra + 1.1) / 0.7) * ease((1.6 - extra) / 1.15)
                };
                let strength = across
                    * ease((4. - d.abs()) / 2.8)
                    * ease(edge / 3.)
                    * if p.rail {
                        ease((4. - delta.abs()) / 1.2)
                    } else {
                        ease((1.8 - delta.abs()) / 0.65)
                    };
                let w =
                    strength * (-d * d / 5. - if p.rail { 0.35 * extra.max(0.) } else { 0. }).exp();
                correction += delta * w;
                weights += w;
                peak = peak.max(strength);
                continue;
            }
            if p.dip {
                fill = fill.max(
                    delta
                        * along
                        * ease((2.5 - extra) / 2.5)
                        * ease(edge / 3.)
                        * ease((3. - delta) / 0.7),
                );
                continue;
            }
            if p.underpass {
                cut = cut.min(delta * along * ease((2.5 - extra) / 2.5));
                continue;
            }
            let taper = if p.rough {
                ease(edge / 1.5)
            } else {
                ease((edge - 4.) / 24.)
            };
            let strength =
                taper * along * ease((2.5 - extra) / 2.8) * ease((1.8 - delta.abs()) / 1.2);
            let w = strength * (-d * d / 6. - 0.8 * extra).exp();
            xx += w * (p.dx * p.dx - p.dy * p.dy);
            xy += w * 2. * p.dx * p.dy;
            amount += w * if p.steady && (p.rough || p.grade.abs() < 0.19) {
                0.75
            } else if p.rough && p.grade.abs() < 0.1 {
                0.6
            } else {
                0.43
            };
            sum += delta * w;
            total += w;
            blend = blend.max(strength);
        }
        if fill > 0. {
            return h + fill * 0.65;
        }
        if cut < 0. {
            return h + cut;
        }
        if count != 0. && !q.labelled() {
            return h
                + share * road / count
                + if weights != 0. {
                    (1. - share) * peak * correction / weights
                } else {
                    0.
                };
        }
        if weights != 0. {
            return h + peak * correction / weights;
        }
        if total == 0. {
            return h;
        }
        let agreement = hypot2(xx, xy) / total;
        h + (0.4 + 0.6 * agreement) * amount / total * blend * 0.44 * (sum / total / 0.44).tanh()
    }
}
