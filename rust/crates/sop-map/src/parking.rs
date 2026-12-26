use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
};

fn area(r: &[Point]) -> f64 {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        .abs()
        / 2.
}
fn orientation(r: &[Point]) -> V {
    let p = r
        .iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
        .sum::<f64>();
    let w = (p - (p * p - 16. * area(r)).max(0.).sqrt()) / 4.;
    json!(if w < 4.5 {
        "parallel"
    } else if w < 5.6 {
        "diagonal"
    } else {
        "perpendicular"
    })
}
fn polys(v: &V) -> Result<Vec<Polygon>> {
    let p: Vec<Polygon> = if v.is_null() { vec![] } else { parse(v)? };
    ensure!(
        p.iter()
            .all(|r| !r.is_empty() && r.iter().all(|l| l.len() >= 3)),
        "invalid parking ring"
    );
    Ok(p)
}
fn closed(mut p: Polygon) -> Polygon {
    for r in &mut p {
        if r.first() != r.last() {
            r.push(r[0]);
        }
    }
    p
}
fn split(rings: Polygon, original: &[(Polygon, V)], out: &mut Vec<V>) {
    // Use the survey strip's principal axis, retaining each overlapping lot's layout.
    let r = &rings[0];
    let n = r.len() as f64;
    let cx = r.iter().map(|p| p[0]).sum::<f64>() / n;
    let cy = r.iter().map(|p| p[1]).sum::<f64>() / n;
    let (mut xy, mut diff) = (0., 0.);
    for [x, y] in r {
        let (x, y) = (x - cx, y - cy);
        xy += x * y;
        diff += x * x - y * y;
    }
    let (uy, ux) = ((2. * xy).atan2(diff) / 2.).sin_cos();
    let span = |r: &[Point]| {
        r.iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), [x, y]| {
                let s = (x - cx) * ux + (y - cy) * uy;
                (a.min(s), b.max(s))
            })
    };
    let (lo, hi) = span(r);
    let mut spans = vec![];
    for (lot, meta) in original {
        let common = rings.overlay(lot, OverlayRule::Intersect, FillRule::EvenOdd);
        if common.iter().map(|p| area(&p[0])).sum::<f64>() < 4. {
            continue;
        }
        let (a, b) = span(
            &common
                .iter()
                .flat_map(|p| p[0].iter().copied())
                .collect::<Vec<_>>(),
        );
        spans.push((
            a,
            b,
            if meta["o"].is_null() {
                orientation(&lot[0])
            } else {
                meta["o"].clone()
            },
        ));
    }
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut at = lo;
    let mut cuts = vec![];
    for (a, b, o) in spans {
        if b <= at {
            continue;
        }
        if a - at >= 4. {
            cuts.push((at, a, V::Null));
            at = a;
        }
        cuts.push((at, b, o));
        at = b;
    }
    if hi - at >= 4. || cuts.is_empty() {
        cuts.push((at, hi, V::Null));
    } else {
        cuts.last_mut().unwrap().1 = hi;
    }
    for (a, b, o) in &cuts {
        if cuts.len() == 1 {
            out.push(json!({"o":o,"rings":rings}));
            break;
        }
        let p = |s: f64, t: f64| [cx + ux * s - uy * t, cy + uy * s + ux * t];
        let d = hi - lo + 100.;
        let slab = vec![p(*a, -d), p(*b, -d), p(*b, d), p(*a, d)];
        for poly in rings.overlay(&slab, OverlayRule::Intersect, FillRule::EvenOdd) {
            out.push(json!({"o":o,"rings":closed(poly)}));
        }
    }
}
pub fn project(tile: V) -> Result<V> {
    let mut original = vec![];
    if tile["lots"].is_null() {
        for p in polys(&tile["areas"]["parking"])? {
            original.push((p, json!({"o":null})));
        }
    } else {
        for lot in items(&tile["lots"]) {
            let mut meta = lot.clone();
            let rings = meta
                .as_object_mut()
                .context("lot")?
                .remove("rings")
                .context("lot rings")?;
            let p: Polygon = parse(&rings)?;
            ensure!(!p.is_empty() && p[0].len() >= 3, "parking lot outline");
            original.push((p, meta));
        }
    }
    let mut coverage = vec![];
    let mut bays = vec![];
    for s in items(&tile["sections"])
        .iter()
        .filter(|s| s.get("bays").is_some())
    {
        coverage.extend(polys(&s["polys"])?);
        bays.extend(polys(&s["bays"])?);
    }
    let mut out = vec![];
    for (lot, meta) in &original {
        // Subtract each coverage polygon separately so overlapping sections stay covered.
        let mut parts = vec![lot.clone()];
        for mask in &coverage {
            parts = parts
                .into_iter()
                .flat_map(|p| p.overlay(mask, OverlayRule::Difference, FillRule::EvenOdd))
                .collect();
        }
        for part in parts {
            let mut o = meta.clone();
            o["rings"] = json!(closed(part));
            out.push(o);
        }
    }
    for bay in bays {
        split(bay, &original, &mut out);
    }
    Ok(V::Array(out))
}
#[test]
fn overlapping_surveys_keep_orientation() -> Result<()> {
    let p = json!([[[0, 0], [12, 0], [12, 5], [0, 5], [0, 0]]]);
    let v = project(
        json!({"lots":[{"o":"perpendicular","rings":p}],"sections":[{"polys":[p],"bays":[p]},{"polys":[p],"bays":[]}]}),
    )?;
    assert_eq!(items(&v).len(), 1);
    assert_eq!(v[0]["o"], "perpendicular");
    Ok(())
}
