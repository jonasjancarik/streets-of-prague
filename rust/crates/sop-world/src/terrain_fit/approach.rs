use super::*;
#[derive(Deserialize, Debug)]
struct Cut {
    drift: f64,
    floor: Vec<f64>,
}
#[derive(Deserialize, Debug)]
struct Span {
    level:i32,
    length: f64,
    #[serde(rename = "box")]
    bounds: [f64; 4],
}
#[derive(Deserialize, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
struct Axis {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    half: f64,
    z: f64,
    depth: f64,
    skew: f64,
    grade: f64,
    slope: f64,
    length: f64,
    left: bool,
    right: bool,
    elevated: bool,
    cut: Option<Cut>,
    cover: bool,
    short_span: bool,
    span: Option<Span>,
    continuation: f64,
    tracks: Vec<[[f64; 2]; 2]>,
    top: f64,
    horizontal: bool,
    level: i32,
    profile: Vec<f64>,
    before: f64,
    after: f64,
}
impl Axis {
    fn station(&self, q: Query) -> (f64, f64) {
        let (u, v) = (q.x - self.x, q.y - self.y);
        (u * self.dx + v * self.dy, v * self.dx - u * self.dy)
    }
    fn landing(&self, q: Query, h: f64) -> f64 {
        let (s, v) = self.station(q);
        if s < self.span.as_ref().map_or(-3., |p| -p.length / 2.) || s > self.length {
            return h;
        }
        let offset = v.abs() - self.half;
        if offset >= 2.9 {
            return h;
        }
        if self.continuation != 0. {
            let weight = fade((offset - 0.3) / 2.6)
                * if s < 0. {
                    fade(-s / 3.)
                } else {
                    fade((s - self.length / 2.) / (self.length / 2.))
                };
            return h + weight * (self.z - q.reference + s * self.grade - h);
        }
        let delta = self.z + s * self.grade - q.reference - h;
        if let Some(span) = &self.span {
            let edge = Query {
                bounds: span.bounds,
                ..q
            }
            .edge();
            let blend = if delta > 0. && s < 0. {
                fade((-s - 0.6) / 1.4)
            } else {
                fade((s - 1.) / (self.length - 1.))
            };
            return h + delta * blend * fade((offset - 0.3) / 2.6) * fade(1. - edge / 2.);
        }
        if self.cover {
            let weight = fade((offset - 0.4) / 2.5) * fade((5. - s.min(self.length - s)) / 4.);
            return h + weight * (self.z - q.reference - h).max(0.);
        }
        let taper = if self.short_span {
            -s
        } else {
            (-s - 0.5) / 2.5
        };
        let mut w = fade((offset - 0.4) / 2.5)
            * fade(if s < 0. {
                taper
            } else {
                (s / self.length - 0.8) / 0.2
            });
        for &[a, b] in &self.tracks {
            w = w.min(fade(1.3 - sop_core::network::seg_dist(q.x, q.y, a, b)))
        }
        h + if delta < 0. {
            delta * fade(-delta - 0.8) * fade(offset + 1.)
        } else {
            delta
        } * w
    }
    fn under(&self, q: Query, h: f64, high: Option<bool>) -> f64 {
        let (s, v) = self.station(q);
        let offset = v.abs() - self.half;
        if s <= -self.before || s >= self.length + self.after || offset >= 2. {
            return h;
        }
        let t = (s / self.length).clamp(0., 1.) * (self.profile.len() - 1) as f64;
        let i = (t.floor() as usize).min(self.profile.len() - 2);
        let floor = self.profile[i] + (self.profile[i + 1] - self.profile[i]) * (t - i as f64);
        let reach = if s < self.length / 2. {
            self.before
        } else {
            self.after
        };
        let depth = s.min(self.length - s);
        let blend = fade(1. - depth / if self.level == 0 { 8. } else { 2. });
        let approach = if reach != 0. {
            fade(-depth / reach)
        } else {
            blend
        };
        let base = h + (floor - q.reference - h) * approach;
        let z = if high.unwrap_or(offset > 0.) {
            base + (self.top - q.reference - base) * blend
        } else {
            base
        };
        h + (z - h) * fade(offset / 2.)
    }
}
#[derive(Deserialize, Debug)]
struct Flyover {
    from:i32,to:i32,
    x: f64,
    y: f64,
    z: f64,
    gx: f64,
    gy: f64,
    upper: [f64; 2],
    axis: [f64; 2],
    limit: [f64; 2],
    tracks: Vec<[[f64; 2]; 2]>,
    stub: [f64; 2],
}
impl Flyover {
    fn at(&self, q: Query, h: f64, high: Option<bool>) -> f64 {
        let (u, v) = (q.x - self.x, q.y - self.y);
        if u.abs() > 31. || v.abs() > 31. {
            return h;
        }
        let dot = |[x, y]: [f64; 2], [a, b]: [f64; 2]| (q.x - x) * a + (q.y - y) * b;
        if dot(self.stub, self.axis)
            < match high {
                None => -0.45,
                Some(true) => -0.55,
                Some(false) => 2.,
            }
        {
            return h;
        }
        let mut w =
            fade((hypot2(u, v) - 18.) / 13.) * fade((dot(self.upper, self.limit) - 2.) / 3.);
        for &[a, b] in &self.tracks {
            w = w.min(fade(
                (7. - sop_core::network::seg_dist(q.x, q.y, a, b)) / 4.,
            ))
        }
        h + (self.z - q.reference + self.gx * u + self.gy * v - h) * w
    }
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Approaches {
    boxes: Vec<Axis>,
    flyover: Option<Flyover>,
    joints: Vec<Axis>,
    landings: Vec<Axis>,
    seams: Vec<Axis>,
    pair: Option<Axis>,
    portals: Vec<Axis>,
    ramps: Vec<Axis>,
}
impl Approaches {
    pub(super) fn portal_axes(&self)->impl ExactSizeIterator<Item=[f64;6]>+'_{
        self.portals.iter().map(|p|[p.x,p.y,p.dx,p.dy,p.half,p.depth])
    }
    pub(super) fn in_box_pass(&self,x:f64,y:f64,level:i32)->bool {
        self.boxes.iter().any(|p| {
            let station=(x-p.x)*p.dx+(y-p.y)*p.dy;
            level==p.level && station>=0. && station<=p.length
                && ((y-p.y)*p.dx-(x-p.x)*p.dy).abs()<=p.half
        })
    }
    pub(super) fn formation(&self)->bool{self.boxes.iter().any(|b|b.level==0)}
    pub(super) fn lift(&self,level:i32,x:f64,y:f64)->f64{
        let d=|a,b|crate::source_math::hypot2(x-a,y-b);
        let mut nearest=f64::INFINITY;
        let mut reach=15.;
        if let Some(f)=&self.flyover{
            if f.from==level {nearest=d(f.upper[0],f.upper[1]); reach=7.}
            else if f.to==level{nearest=d(f.stub[0],f.stub[1]);}
        }
        for p in &self.landings{
            if p.span.as_ref().is_some_and(|s|s.level==level){nearest=nearest.min(d(p.x,p.y))}
        }
        if nearest.is_infinite(){return 0.12}
        0.015+0.105*((nearest-reach)/5.).clamp(0.,1.)
    }
    pub(super) fn extend(&self,level:i32,points:&mut [[f64;2]]){
        for [x,y] in points{
            if let Some(p)=self.landings.iter().find(|p|p.span.as_ref().is_some_and(|s|s.level==level)&&crate::source_math::hypot2(*x-p.x,*y-p.y)<0.3){
                *x+=p.dx;*y+=p.dy;
            }
            if let Some(f)=&self.flyover && f.from==level && crate::source_math::hypot2(*x-f.upper[0],*y-f.upper[1])<0.3{
                *x-=4.*f.limit[0];*y-=4.*f.limit[1];
            }
        }
    }
    pub(super) fn bytes(&self) -> usize {
        [
            &self.boxes,
            &self.joints,
            &self.landings,
            &self.seams,
            &self.portals,
            &self.ramps,
        ]
        .into_iter()
        .map(|v| {
            heap(v)
                + v.iter()
                    .map(|a| {
                        heap(&a.tracks)
                            + heap(&a.profile)
                            + a.cut.as_ref().map_or(0, |c| heap(&c.floor))
                    })
                    .sum::<usize>()
        })
        .sum::<usize>()
            + self.flyover.as_ref().map_or(0, |f| heap(&f.tracks))
    }
    pub(super) fn validate(&self) -> Result<()> {
        ensure!(
            self.boxes
                .iter()
                .all(|b| b.profile.len() >= 2 && b.length > 0.)
                && self
                    .portals
                    .iter()
                    .all(|p| p.cut.as_ref().is_none_or(|c| c.floor.len() >= 2)),
            "invalid cut profile"
        );
        Ok(())
    }
    pub(super) fn at(
        &self,
        q: Query,
        h: f64,
        label: Option<u8>,
        raw: &dyn Fn(Query) -> f64,
    ) -> f64 {
        if q.side == Some(1) {
            return h;
        }
        let high = q.side.map(|v| Some(v) == label);
        let terrace = q.labelled();
        for p in &self.boxes {
            let z = p.under(q, h, high);
            if z != h {
                return z;
            }
        }
        if let Some(p) = &self.flyover {
            let z = p.at(q, h, high);
            if z != h {
                return z;
            }
        }
        if !terrace {
            for p in &self.joints {
                let (along, v) = p.station(q);
                if along < -4. || along >= p.length || v.abs() > p.half + 2. {
                    continue;
                }
                let w = fade(((v.abs() - p.half) / 2.).max((along / p.length - 0.5) * 2.));
                return h + w * (p.z - q.reference + p.slope * along.max(0.) - h);
            }
        }
        for p in &self.landings {
            if p.cover && terrace {
                continue;
            }
            let z = p.landing(q, h);
            if z != h {
                return z;
            }
        }
        if !terrace || high == Some(true) {
            for p in &self.seams {
                let along = if p.horizontal {
                    (q.y - p.y) / p.dy
                } else {
                    (q.x - p.x) / p.dx
                }
                .abs();
                let offset = p.station(q).1.abs() - p.half - 1.4;
                if along >= 22. || offset >= 2. {
                    continue;
                }
                let weight = fade(offset / 2.) * fade((along - 8.) / 14.);
                let z = h
                    + (if high.unwrap_or(offset > 0.) {
                        p.top
                    } else {
                        p.z
                    } - q.reference
                        - h)
                        * weight;
                if z != h {
                    return z;
                }
            }
        }
        if !terrace && let Some(p) = &self.pair {
            let (s, v) = p.station(q);
            let w = fade((v.abs() - p.half - 0.5) / 4.)
                * fade(if s < 0. {
                    (-s - 2.) / 3.
                } else {
                    (s - 15.) / 17.
                });
            let raised = h + (p.z - q.reference - h).max(0.) * w;
            if raised > h {
                return raised;
            }
        }
        for p in &self.portals {
            if terrace && (!p.elevated || h > p.z - q.reference + 1.) {
                continue;
            }
            let (along, v) = p.station(q);
            if along > p.depth + 0.75 {
                continue;
            }
            if along < 0.
                && let Some(c) = &p.cut
            {
                let d = -along;
                let k = d.floor() as usize;
                if k >= c.floor.len() - 1 || (v - c.drift * d).abs() > p.half + 1.6 {
                    continue;
                }
                let lo = c.floor[k] + (c.floor[k + 1] - c.floor[k]) * (d - k as f64);
                return h
                    + (lo - q.reference - h) * (((c.floor.len() - 1) as f64 - d) / 2.).min(1.);
            }
            if v.abs() >= p.half + 2. {
                continue;
            }
            if q.side.is_none() {
                if along > p.depth + p.skew * v {
                    return raw(q);
                }
                if h > p.z - q.reference + 4.5 {
                    continue;
                }
            }
            let joined = p.cut.is_some() || if v > 0. { p.left } else { p.right };
            let behind = if p.left && p.right { 4. } else { 1. };
            if along <= -behind {
                continue;
            }
            let w = 1_f64
                .min((along + behind) / if behind == 4. { 2. } else { 1. })
                .min((p.half + 2. - v.abs()) / if joined { 0.4 } else { 0.75 });
            return h + (p.z - q.reference - h) * w;
        }
        if !terrace {
            for r in &self.ramps {
                let (d, v) = r.station(q);
                let edge = v.abs() - r.half;
                if d <= -4. || d >= 12. || edge >= 1.5 {
                    continue;
                }
                let weight = fade(if d < 0. { -d / 4. } else { d / 12. }) * fade(edge / 1.5);
                return h + (r.z - q.reference + d * r.grade - h) * weight;
            }
        }
        h
    }
}
