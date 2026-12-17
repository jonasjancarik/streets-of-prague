use super::*;
use sop_core::{
    interaction::distance,
    network::{DriveEdge, ParkingOrientation},
};
type Output = (
    Option<Vec<Point>>,
    Option<Vec<DirectionSign>>,
    Vec<IndexRequest>,
);
struct RawLine<'a> {
    pts: &'a [Point2],
    cum: Vec<f64>,
    angles: Vec<f64>,
    length: f64,
}
impl<'a> RawLine<'a> {
    fn new(pts: &'a [Point2], b: &mut Budget) -> Result<Self> {
        let mut cum = b.reserve(pts.len())?;
        let mut angles = b.reserve(pts.len())?;
        cum.push(0.0);
        angles.push(0.0);
        for p in pts.windows(2) {
            b.take(1)?;
            let dx = p[1][0] - p[0][0];
            let dy = p[1][1] - p[0][1];
            cum.push(cum.last().copied().unwrap() + distance(dx, dy));
            angles.push(dy.atan2(dx));
        }
        let length = *cum.last().unwrap();
        Ok(Self {
            pts,
            cum,
            angles,
            length,
        })
    }
    fn at(&self, s: f64, b: &mut Budget) -> Result<[f64; 3]> {
        let s = 0.0_f64.max(self.length.min(s));
        let (mut lo, mut hi) = (1, self.cum.len() - 1);
        while lo < hi {
            b.take(1)?;
            let mid = (lo + hi) >> 1;
            if self.cum[mid] < s {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        let a = self.pts[lo - 1];
        let c = self.pts[lo];
        let den = self.cum[lo] - self.cum[lo - 1];
        let t = (s - self.cum[lo - 1]) / if den == 0.0 { 1.0 } else { den };
        Ok([
            a[0] + (c[0] - a[0]) * t,
            a[1] + (c[1] - a[1]) * t,
            self.angles[lo],
        ])
    }
}
struct Row<'a> {
    side: f64,
    o: ParkingOrientation,
    kerb: f64,
    line: RawLine<'a>,
}
fn kerb_rows<'a>(edge: &'a DriveEdge, b: &mut Budget) -> Result<Vec<Row<'a>>> {
    let e = edge.raw();
    let mut out = Vec::new();
    if e.bridge || e.tunnel || edge.path().length() < 30.0 {
        return Ok(out);
    }
    for side in if e.oneway {
        &[1.0, -1.0][..]
    } else {
        &[1.0][..]
    } {
        b.take(1)?;
        let index = usize::from(*side < 0.0);
        let tagged = e.park.and_then(|p| p[index]);
        let o = tagged.unwrap_or_else(|| {
            if [
                "motorway",
                "motorway_link",
                "trunk",
                "trunk_link",
                "primary_link",
                "secondary_link",
                "tertiary_link",
            ]
            .contains(&e.hw.as_str())
            {
                ParkingOrientation::No
            } else {
                ParkingOrientation::Parallel
            }
        });
        if o == ParkingOrientation::No {
            continue;
        }
        let kerb = e.kerb.and_then(|p| p[index]);
        if tagged.is_none()
            && kerb.is_some()
            && e.oneway
            && e.lanes.unwrap_or(0.0) >= 2.0
            && ["primary", "secondary"].contains(&e.hw.as_str())
            && kerb.unwrap() - (e.lanes.unwrap() * 3.0) / 2.0 < 1.9
        {
            continue;
        }
        let kerb = if let Some(k) = kerb {
            if o == ParkingOrientation::Parallel {
                k - 1.05
            } else {
                (k - 2.45).max(e.width / 2.0 + 2.55)
            }
        } else {
            e.width / 2.0
                + match o {
                    ParkingOrientation::Parallel => -1.05,
                    ParkingOrientation::Diagonal => 2.55,
                    ParkingOrientation::Perpendicular => 2.5,
                    ParkingOrientation::No => unreachable!(),
                }
        };
        if o == ParkingOrientation::Parallel && (*side * kerb - edge.lane_offset()).abs() < 2.3 {
            continue;
        }
        let line = RawLine::new(&e.pts, b)?;
        b.grow(&mut out, 2)?;
        out.push(Row {
            side: *side,
            o,
            kerb,
            line,
        });
    }
    Ok(out)
}
fn bounds(inputs: &InputsVersion, b: &mut Budget) -> Result<Vec<[f64; 4]>> {
    let mut out = b.reserve(inputs.sections.len())?;
    for s in &inputs.sections {
        let mut box_ = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for poly in &s.polys {
            b.take(1)?;
            for &[x, y] in &poly[0] {
                b.take(1)?;
                box_[0] = box_[0].min(x);
                box_[1] = box_[1].min(y);
                box_[2] = box_[2].max(x);
                box_[3] = box_[3].max(y);
            }
        }
        out.push(box_);
    }
    Ok(out)
}
fn in_ring(x: f64, y: f64, ring: &[Point2], b: &mut Budget) -> Result<bool> {
    let mut inside = false;
    let mut j = ring.len().saturating_sub(1);
    for (i, &[xi, yi]) in ring.iter().enumerate() {
        b.take(1)?;
        let [xj, yj] = ring[j];
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            inside = !inside
        }
        j = i;
    }
    Ok(inside)
}
fn zone<'a>(
    inputs: &'a InputsVersion,
    boxes: &[[f64; 4]],
    x: f64,
    y: f64,
    b: &mut Budget,
) -> Result<Option<&'a Section>> {
    for (s, box_) in inputs.sections.iter().zip(boxes) {
        b.take(1)?;
        if x < box_[0] || x > box_[2] || y < box_[1] || y > box_[3] {
            continue;
        }
        for poly in &s.polys {
            b.take(1)?;
            if !in_ring(x, y, &poly[0], b)? {
                continue;
            }
            let mut hole = false;
            for ring in &poly[1..] {
                b.take(1)?;
                if in_ring(x, y, ring, b)? {
                    hole = true;
                    break;
                }
            }
            if !hole {
                return Ok(Some(s));
            }
        }
    }
    Ok(None)
}
fn allows(inputs:&InputsVersion,x:f64,y:f64,b:&mut Budget)->Result<bool>{
    let mut detailed=false;
    for s in &inputs.sections {
        let Some(bays)=&s.bays else {continue;};
        for p in bays {
            b.take(1+p.iter().map(Vec::len).sum::<usize>())?;
            if crate::bounded::in_polygon(p,x,y){return Ok(true);}
        }
        if !detailed {
            for p in &s.polys {
                b.take(1+p.iter().map(Vec::len).sum::<usize>())?;
                if crate::bounded::in_polygon(p,x,y){detailed=true;break;}
            }
        }
    }
    Ok(!detailed)
}
fn near_crossing(inputs: &InputsVersion, x: f64, y: f64, b: &mut Budget) -> Result<bool> {
    for line in &inputs.crossings {
        b.take(1)?;
        for (i, p) in line.iter().enumerate() {
            b.take(1)?;
            if i == 0 {
                continue;
            }
            let a = line[i - 1];
            let dx = p[0] - a[0];
            let dy = p[1] - a[1];
            let den = dx * dx + dy * dy;
            let t = 0.0_f64.max(
                1.0_f64
                    .min(((x - a[0]) * dx + (y - a[1]) * dy) / if den == 0.0 { 1.0 } else { den }),
            );
            if distance(x - a[0] - dx * t, y - a[1] - dy * t) < 5.0 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
fn area(code: &str) -> Option<(&str, &str)> {
    let s = code.as_bytes();
    if s.first() != Some(&b'P') {
        return None;
    }
    let mut n = 1;
    while s.get(n).is_some_and(u8::is_ascii_digit) {
        n += 1
    }
    if n == 1 || s.get(n) != Some(&b'-') || !s.get(n + 1).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let tail = if matches!(s[n + 1], b'0' | b'9') {
        ""
    } else {
        &code[n + 1..n + 2]
    };
    Some((&code[1..n], tail))
}
fn request(
    parts: &[&str],
    catalogue: &mut Catalogue,
    requests: &mut Vec<IndexRequest>,
    limits: ParkingLimits,
    b: &mut Budget,
) -> Result<Option<u32>> {
    if requests.len() >= limits.requests {
        return Err(Error::Limit.into());
    }
    let n = parts
        .iter()
        .try_fold(0usize, |n, s| n.checked_add(s.len()))
        .ok_or(Error::Limit)?;
    b.bytes(n)?;
    b.take(n + 1)?;
    b.text = b.text.checked_add(n).ok_or(Error::Limit)?;
    if b.text > b.limits.text {
        return Err(Error::Limit.into());
    }
    let mut name = String::new();
    name.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
    for s in parts {
        name.push_str(s)
    }
    let index = catalogue.index_in(&name, b)?;
    b.grow(requests, limits.requests)?;
    requests.push(IndexRequest { name, index });
    Ok(index)
}
pub(super) fn prepare(
    asset: &Asset,
    inputs: &InputsVersion,
    catalogue: &mut Catalogue,
    islands:&[[f64;3]],
    flags: Flags,
    limits: ParkingLimits,
    b: &mut Budget,
) -> Result<(Output, usize)> {
    let boxes = bounds(inputs, b)?;
    let [x0, y0, x1, y1] = inputs.box_;
    let mut points: Vec<[f64; 4]> = Vec::new();
    for p in asset.points() {
        b.take(1)?;
        let x = p[1] as f64;
        let y = p[2] as f64;
        if x >= x0 && x < x1 && y >= y0 && y < y1 {
            b.grow(&mut points, b.limits.points)?;
            points.push(p.map(f64::from));
        }
    }
    let mut requests = Vec::new();
    let mut steps = 0usize;
    if !flags.no_parking_signs && !inputs.sections.is_empty() {
        for e in inputs.batch.edges() {
            b.take(1)?;
            let rows = kerb_rows(e, b)?;
            for row in rows {
                b.take(1)?;
                if row.side < 0.0 {
                    continue;
                }
                let offset = row.kerb
                    + match row.o {
                        ParkingOrientation::Parallel => 1.05,
                        ParkingOrientation::Diagonal | ParkingOrientation::Perpendicular => 2.3,
                        ParkingOrientation::No => unreachable!(),
                    };
                let span = row.line.length - 20.0;
                if span < 12.0 {
                    continue;
                }
                let n = (span / 2.0).ceil() as usize;
                if n.checked_add(1)
                    .and_then(|n| steps.checked_add(n))
                    .is_none_or(|n| n > limits.steps)
                {
                    return Err(Error::Limit.into());
                }
                let mut code: Option<&str> = None;
                let mut since = 0.0;
                for i in 0..=n {
                    steps += 1;
                    b.take(1)?;
                    let at = 10.0 + (span * i as f64) / n as f64;
                    let q = row.line.at(at, b)?;
                    let x = q[0] + q[2].sin() * offset;
                    let y = q[1] - q[2].cos() * offset;
                    let section = zone(inputs, &boxes, x, y, b)?;
                    let bx=q[0]+q[2].sin()*row.kerb*row.side;
                    let by=q[1]-q[2].cos()*row.kerb*row.side;
                    if !allows(inputs,bx,by,b)? {code=None;continue;}
                    let here =
                        section.filter(|s| ["RES", "MIX", "VIS"].contains(&s.category.as_str()));
                    let next = here.map(|s| s.code.as_str());
                    if next != code {
                        code = next;
                        since = f64::NEG_INFINITY
                    }
                    let Some(here) = here else { continue };
                    if at - since < 70.0 || row.line.length - 10.0 - at < 12.0 {
                        continue;
                    }
                    if x < x0 || x >= x1 || y < y0 || y >= y1 || near_crossing(inputs, x, y, b)? {
                        continue;
                    }
                    let area = area(&here.code);
                    let sign = request(
                        &["parking ", &here.category],
                        catalogue,
                        &mut requests,
                        limits,
                        b,
                    )?;
                    let plate = if here.category == "VIS" {
                        request(&["parking plate VIS"], catalogue, &mut requests, limits, b)?
                    } else if let Some((district, digit)) = area {
                        request(
                            &["parking plate ", &here.category, " ", district, digit],
                            catalogue,
                            &mut requests,
                            limits,
                            b,
                        )?
                    } else {
                        request(&[""], catalogue, &mut requests, limits, b)?
                    };
                    let Some(sign) = sign else { continue };
                    let angle = q[2] - std::f64::consts::FRAC_PI_2;
                    b.grow(&mut points, b.limits.points)?;
                    points.push([sign as f64, x, y, angle]);
                    if let Some(plate) = plate {
                        b.grow(&mut points, b.limits.points)?;
                        points.push([plate as f64, x, y, angle]);
                    }
                    since = at;
                }
            }
        }
    }
    for &[x,y,angle] in islands{
        b.take(1)?;
        if let Some(index)=request(&["keep right board"],catalogue,&mut requests,limits,b)?{
            b.grow(&mut points,b.limits.points)?;
            points.push([f64::from(index),x,y,angle-std::f64::consts::FRAC_PI_2]);
        }
    }
    // Source always filters directions after parking, before no-sign delivery.
    let mut selected = Vec::new();
    for (i, d) in asset.directions().iter().enumerate() {
        b.take(1)?;
        if d.x >= x0 && d.x < x1 && d.y >= y0 && d.y < y1 {
            b.grow(&mut selected, b.limits.directions)?;
            selected.push(i);
        }
    }
    if flags.no_signs {
        return Ok(((None, None, requests), steps));
    }
    let mut packed = b.reserve(points.len())?;
    for p in points {
        b.take(1)?;
        packed.push(p.map(|n| n as f32));
    }
    let mut directions = b.reserve(selected.len())?;
    for i in selected {
        let d = std::slice::from_ref(&asset.directions()[i]);
        super::super::directions::inspect(d, b)?;
        let mut copy = super::super::directions::copy_signs(d, b)?;
        directions.push(copy.pop().unwrap());
        b.bytes -= copy.capacity() * size_of::<DirectionSign>();
    }
    Ok(((Some(packed), Some(directions), requests), steps))
}
