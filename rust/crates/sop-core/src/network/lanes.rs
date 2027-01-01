//! Source laneMiddle.ts and network.ts. Map assembly supplies surveyed paths.
//! Unsurveyed roads keep their OSM points with kerb-derived offsets.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    pub a: f64,
    pub b: f64,
    pub width: f64,
    pub rel: f64,
    pub speed: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurveyLane {
    pub path: Vec<Point>,
    pub rel: Option<Vec<f64>>,
    pub middle: f64,
    pub offset: f64,
    pub width: Option<f64>,
    pub kerbs: Option<[f64; 2]>,
    pub center: Option<Vec<Point>>,
    pub stretches: Option<Vec<Stretch>>,
    pub speed: f64,
    pub levels: Option<Vec<(f64, i32)>>,
}
impl SurveyLane {
    /// A kerb fit needs samples outside both six-metre junction mouths.
    pub const MIN_LENGTH: f64 = 16.;

    /// A much wider strip probably includes a neighbouring carriageway.
    pub fn width_limit(mapped: f64) -> f64 {
        (mapped * 1.65).max(6.)
    }

    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.path.capacity() * 16
            + self.rel.as_ref().map_or(0, |v| v.capacity() * 8)
            + self.center.as_ref().map_or(0, |v| v.capacity() * 16)
            + self
                .stretches
                .as_ref()
                .map_or(0, |v| v.capacity() * size_of::<Stretch>())
            + self.levels.as_ref().map_or(0, |v| v.capacity() * 16)
    }
    pub fn points(&self) -> usize {
        self.path.len() + self.center.as_ref().map_or(0, Vec::len)
    }
    pub fn valid(&self, limit: usize) -> bool {
        self.kerbs.is_none_or(|v| v.iter().all(|n| n.is_finite()))
            && (2..=limit).contains(&self.path.len())
            && self.path.iter().flatten().all(|n| n.is_finite())
            && self.center.as_ref().is_none_or(|v| {
                v.len() == self.path.len() && v.iter().flatten().all(|n| n.is_finite())
            })
            && self.offset.is_finite()
            && self.middle.is_finite()
            && self.speed.is_finite()
            && self.speed > 0.
            && self.width.is_none_or(|v| v.is_finite() && v > 0.)
            && self
                .rel
                .as_ref()
                .is_none_or(|v| v.len() == self.path.len() && v.iter().all(|n| n.is_finite()))
            && self.levels.as_ref().is_none_or(|v| {
                v.len() <= limit
                    && v.iter().all(|(s, _)| s.is_finite() && *s >= 0.)
                    && v.windows(2).all(|s| s[0].0 <= s[1].0)
            })
            && self.stretches.as_ref().is_none_or(|v| {
                !v.is_empty()
                    && v.len() <= limit
                    && v.iter().all(|t| {
                        [t.a, t.b, t.rel, t.width, t.speed]
                            .iter()
                            .all(|n| n.is_finite())
                            && t.a >= 0.
                            && t.b >= t.a
                            && t.width > 0.
                            && t.speed > 0.
                    })
                    && v.windows(2).all(|s| s[0].b == s[1].a)
            })
    }
}

// When a side street widens just one junction mouth, a short
// survey can send one lane over the kerb and the other towards the
// middle. Check the two lane centres together in both directions.
// A uniform shift or a street wide enough for the fit is legitimate.
fn flared_junction(e: &RawStreetEdge, lane: &SurveyLane) -> bool {
    let ([a, b], Some([Some(right), Some(left)]), Some([p, q]), Some(width)) =
        (e.pts.as_slice(), e.kerb, lane.center.as_deref(), lane.width)
    else {
        return false;
    };
    if e.oneway
        || e.lanes.is_some_and(|n| n > 2.)
        || lane.kerbs.is_none()
        || width <= e.width
        || right + left >= e.width
        || right + left < 4.6
    {
        return false;
    }
    // Both kerbs still allow the ordinary two-way offset plus the
    // metre of clearance used by offset_with_middle.
    let kerb = (e.width * 0.25 + 1.)..=e.width * 0.5;
    if !kerb.contains(&right) || !kerb.contains(&left) {
        return false;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length <= 1e-6 || length >= SurveyLane::MIN_LENGTH {
        return false;
    }
    let outside = |c: &Point| {
        let middle = ((c[0] - a[0]) * dy - (c[1] - a[1]) * dx) / length;
        middle + width * 0.25 > right || middle - width * 0.25 < -left
    };
    outside(p) != outside(q)
}

/// At some short junction links the survey has no fitted kerbs and
/// borrows a centre from a different arm of the junction. At Olšanské
/// náměstí this shifted both directions by 4.9 m, aiming buses at the
/// pedestrian island. For a shift larger than a full traffic lane, use
/// the same paired kerb calculation as an unsurveyed road. Keep variable
/// cross sections, changes of level and distinct speed limits.
pub(super) fn check_junction_middle(e: &mut RawStreetEdge) {
    let Some(lane) = &e.source_lane else { return };
    let length = || e.pts.windows(2)
        .map(|w| distance(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum::<f64>();
    let unmeasured = !e.oneway && lane.middle.abs() > 3.5
        && lane.kerbs.is_none() && lane.width == Some(e.width) && length() <= 30.;
    // An older fit can merge two separate one-way streets into a single
    // carriageway. Require both a failed width check and an entry a full
    // lane left of the mapped street. Keep short junction links as drawn.
    let merged = e.oneway && e.lanes == Some(1.) && lane.kerbs.is_some()
        && lane.middle < 0. && lane.offset == lane.middle
        && lane.width.is_some_and(|w| w > SurveyLane::width_limit(e.width))
        && length() >= SurveyLane::MIN_LENGTH && {
            let [x, y] = e.pts[0];
            let (dx, dy) = (e.pts[1][0] - x, e.pts[1][1] - y);
            let [u, v] = lane.path[0];
            (u - x) * dy - (v - y) * dx < -e.width * distance(dx, dy)
        };
    let flare = flared_junction(e, lane);
    if !(unmeasured || merged || flare)
        || lane.rel.is_some() && !flare
        || lane.stretches.is_some()
        || lane.levels.is_some()
        || e.bridge
        || e.tunnel
        || e.level.unwrap_or(0) != 0
        || e.levels.is_some()
        || e.deck.is_some()
        || !matches!(e.kerb, Some([Some(_), Some(_)]))
        || e.park
            .into_iter()
            .flatten()
            .flatten()
            .any(|p| p != ParkingOrientation::No)
    {
        return;
    }
    if let Some(lane) = e.source_lane.take()
        && lane.speed != drive_speed(e)
    {
        e.source_lane = Some(lane);
    }
}

pub fn kerb_middle(e: &RawStreetEdge) -> f64 {
    if let Some(lane) = &e.source_lane {
        return lane.middle;
    }
    let Some([Some(right), left]) = e.kerb else {
        return 0.;
    };
    let parked = |side: usize| match e.park.and_then(|v| v[side]) {
        Some(ParkingOrientation::Parallel) => 2.,
        Some(ParkingOrientation::Diagonal | ParkingOrientation::Perpendicular) => 5.,
        _ => 0.,
    };
    let w = carriageway(e);
    let r = right - parked(0);
    let multi_lane_oneway = e.oneway && e.lanes.unwrap_or(1.) >= 2.;
    let middle = if multi_lane_oneway {
        r - w / 2.
    } else {
        let Some(left) = left else {
            return 0.;
        };
        let l = left - parked(1);
        // A wide junction can include another lane beside an island
        // in one kerb estimate. When the mapped lanes fit on both
        // sides, don't shift them towards that extra strip.
        let extra_lane = e.lanes.is_some_and(|n| n >= 3.
            && r.min(l) >= w / 2. && (r - l).abs() > w / n);
        if r + l > w + 5. || extra_lane {
            return 0.;
        }
        (r - l) / 2.
    };
    if middle.abs() > 2.5 {
        return 0.;
    }
    // A kerb beyond a shoulder or on a neighbouring ramp need not
    // belong to this deck. Moving the lanes towards it can put the
    // outside wheels beyond the parapet at handoff. Shift right only
    // as far as the left edge of the mapped carriageway requires.
    if e.bridge && multi_lane_oneway && middle > 0. && let Some(l) = left {
        return middle.min((w / 2. - (l - parked(1))).max(0.));
    }
    middle
}
pub fn each_way(lanes: Option<f64>, split: Option<[f64; 2]>) -> [f64; 2] {
    if let Some(s) = split
        && s.iter().all(|v| v.is_finite() && *v >= 1.)
    {
        return s;
    }
    [(lanes.unwrap_or(2.).max(2.) / 2.).floor(); 2]
}
impl DriveEdge {
    pub fn width(&self) -> f64 {
        carriageway(self.raw())
    }
    pub fn stretches(&self) -> &[Stretch] {
        self.raw()
            .source_lane
            .as_ref()
            .and_then(|l| l.stretches.as_deref())
            .unwrap_or_default()
    }
    pub fn stretch_at(&self, s: f64) -> Stretch {
        let rows = self.stretches();
        rows.get(rows.partition_point(|t| t.a <= s).saturating_sub(1))
            .copied()
            .unwrap_or_else(|| Stretch {
                a: 0.,
                b: self.path().length(),
                width: self.width(),
                rel: self.lane_offset() - self.middle(),
                speed: self.speed(),
            })
    }
    pub fn relative_at(&self, s: f64) -> f64 {
        let Some(r) = self.raw().source_lane.as_ref().and_then(|l| l.rel.as_ref()) else {
            return self.lane_offset() - self.middle();
        };
        let cum = self.path().cum();
        let k = cum.partition_point(|v| *v < s).clamp(1, cum.len() - 1);
        let len = cum[k] - cum[k - 1];
        let f = ((s - cum[k - 1]) / if len == 0. { 1. } else { len }).clamp(0., 1.);
        r[k - 1] + (r[k] - r[k - 1]) * f
    }
    pub fn speed_along(&self, a: f64, b: f64) -> f64 {
        let rows = self.stretches();
        if rows.len() < 2 {
            return self.speed();
        }
        rows.iter()
            .filter(|t| t.b > a && t.a < b)
            .map(|t| t.speed)
            .reduce(f64::min)
            .unwrap_or_else(|| self.speed())
    }
    pub fn meets(&self) -> bool {
        self.two_way()
            && if self.stretches().is_empty() {
                self.width() < 5.6
            } else {
                self.stretches().iter().any(|s| s.width < 5.6)
            }
    }
}
