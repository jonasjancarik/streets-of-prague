//! Exact Source non-surveyed ground-stair landings and walk-only parking
//! aisles, alongside the SAME current standing-tree recipe. No new raster.
use super::{
    Inputs,
    context::Page,
    offers::{line_at, line_length, segment_distance},
};
use crate::{bounded::in_polygon, source_math::hypot2};
use anyhow::{Result, ensure};
use sop_core::{network::RawStreetEdge, tree_escape::Shape};
use std::mem::size_of;
fn endpoints(e: &RawStreetEdge) -> (&str, &str) {
    if e.u < e.v {
        (&e.u, &e.v)
    } else {
        (&e.v, &e.u)
    }
}
pub(crate) fn near_ring(p: [f64; 2], tread: &[f64]) -> bool {
    let n = tread.len().saturating_sub(1) / 2;
    if n < 3 {
        return false;
    }
    let point = |i: usize| [tread[1 + 2 * i], tread[2 + 2 * i]];
    let mut inside = false;
    for i in 0..n {
        let a = point((i + n - 1) % n);
        let b = point(i);
        if (b[1] > p[1]) != (a[1] > p[1])
            && p[0] < (a[0] - b[0]) * (p[1] - b[1]) / (a[1] - b[1]) + b[0]
        {
            inside = !inside;
        }
        if segment_distance(p, a, b) <= 1. {
            return true;
        }
    }
    inside
}
fn roadside(page: Page<'_>, visit: &mut impl FnMut(Shape) -> Result<()>) -> Result<()> {
    use crate::mapped_fences::Kind;
    let world = page.world();
    if let Some(state) = world.fence_sections.get() {
        for s in state.sections() {
            if ![Kind::Railing, Kind::GuardRail, Kind::Chain].iter().any(|k| s.kind == *k as u32) {
                continue;
            }
            let [x,y,u,v]=s.endpoints.map(f64::from);
            let z=world.parking_source_height((x+u)/2.,(y+v)/2.);
            ensure!(z.is_finite(),"parking railing height");
            if (f64::from(s.ground)-z).abs()>2.5 {continue;}
            let dx=u-x;
            let dy=v-y;
            let n=(hypot2(dx,dy)/0.4).ceil().max(1.) as usize;
            ensure!(n<=1_000_000,"parking railing sample bound");
            for i in 0..=n {
                visit(Shape{x:x+dx*i as f64/n as f64,y:y+dy*i as f64/n as f64,radius:0.25})?;
            }
        }
    }
    let roads=&world.tiles[0].metadata.roads;
    let Some(beds)=roads.get("trambed") else {return Ok(());};
    let street=["road","sett","dirt"].map(|key|roads.get(key).map_or(&[][..],Vec::as_slice));
    if street.iter().all(|polys|polys.is_empty()){return Ok(());}
    let input=page.receipt().inputs();
    for rings in beds {
        for (k,ring) in rings.iter().enumerate(){
            let edges=||ring.iter().zip(ring.iter().cycle().skip(1));
            let area=edges().map(|(a,b)|a[0]*b[1]-b[0]*a[1]).sum::<f64>();
            if area==0.{continue;}
            let side=area.signum()*if k==0 {1.}else{-1.};
            for (&[x,y],&[u,v]) in edges(){
                let dx=u-x;
                let dy=v-y;
                let len=hypot2(dx,dy);
                if len==0.{continue;}
                let nx=side*dy/len;
                let ny=-side*dx/len;
                let n=(len/1.2).ceil() as usize;
                ensure!(n<=1_000_000,"parking island sample bound");
                for j in 0..n {
                    let t=(j as f64+0.5)/n as f64;
                    let a=x+dx*t;
                    let b=y+dy*t;
                    for step in 0..10 {
                        let d=0.25+0.5*f64::from(step);
                        let px=a+nx*d;
                        let py=b+ny*d;
                        if beds.iter().any(|p|in_polygon(p,px,py)) || input.surveyed([px,py]) {break;}
                        if street.iter().any(|polys|polys.iter().any(|p|in_polygon(p,px,py))){
                            let radius=(d-0.25)/2.;
                            if radius>=0.5 {
                                visit(Shape{x:a+nx*radius,y:b+ny*radius,radius})?;
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
fn each(page: Page<'_>, mut visit: impl FnMut(Shape) -> Result<()>) -> Result<()> {
    page.visit_trunks(&mut visit)?;
    roadside(page,&mut visit)?;
    let meta = &page.world().tiles[0].metadata;
    for edge in page.walk() {
        if edge.hw != "steps"
            || edge.bridge
            || edge.tunnel
            || edge.level.is_some_and(|l| l != 0)
            || edge.levels.is_some()
            || edge.pts.len() < 2
            || edge.width <= 0.
        {
            continue;
        }
        let [x, y, _] = line_at(&edge.pts, line_length(&edge.pts) * 0.5);
        let mid = [x, y];
        let covered = meta
            .flights
            .iter()
            .flat_map(|f| &f.t)
            .any(|t| near_ring(mid, t));
        if covered {
            continue;
        }
        for (end, next) in [
            (edge.pts[0], edge.pts[1]),
            (edge.pts[edge.pts.len() - 1], edge.pts[edge.pts.len() - 2]),
        ] {
            let d = [end[0] - next[0], end[1] - next[1]];
            let len = hypot2(d[0], d[1]);
            if len > 0.01 {
                visit(Shape {
                    x: end[0] + d[0] / len,
                    y: end[1] + d[1] / len,
                    radius: 1.3f64.min(edge.width / 2.),
                })?;
            }
        }
    }
    let input = page.receipt().inputs();
    let walk = page.walk();
    let drive = page.drive();
    for (ordinal, edge) in walk.iter().enumerate() {
        if edge.hw != "service"
            || edge.bridge
            || edge.tunnel
            || edge.level.is_some_and(|l| l != 0)
            || edge.levels.is_some()
            || edge.width <= 0.
        {
            continue;
        }
        let key = endpoints(edge);
        if drive.iter().any(|e| endpoints(e) == key)
            || walk[..ordinal].iter().any(|e| {
                e.hw == "service"
                    && !e.bridge
                    && !e.tunnel
                    && !e.level.is_some_and(|l| l != 0)
                    && e.levels.is_none()
                    && e.width > 0.
                    && endpoints(e) == key
            })
        {
            continue;
        }
        for (i, pair) in edge.pts.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]];
            let n = (hypot2(b[0] - a[0], b[1] - a[1]) / 0.8).ceil() as usize;
            ensure!(n <= 1_000_000, "parking actual aisle work bound");
            if n == 0 {
                continue;
            }
            for j in usize::from(i > 0)..=n {
                let t = j as f64 / n as f64;
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if input
                    .effective_lots()
                    .any(|lot| in_polygon(lot.rings, p[0], p[1]))
                {
                    visit(Shape {
                        x: p[0],
                        y: p[1],
                        radius: 3f64.min(edge.width / 2.),
                    })?;
                }
            }
        }
    }
    Ok(())
}
pub fn prepare(page: Page<'_>, available: usize) -> Result<Vec<Shape>> {
    let mut count = 0usize;
    each(page, |_| {
        count = count
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("parking obstacle count overflow"))?;
        ensure!(count <= 250_000, "parking actual obstacle work bound");
        Ok(())
    })?;
    let bytes = count
        .checked_mul(size_of::<Shape>())
        .and_then(|n| n.checked_add(size_of::<Vec<Shape>>()))
        .ok_or_else(|| anyhow::anyhow!("parking obstacle bytes overflow"))?;
    ensure!(bytes <= available, "parking prepaid actual obstacle output");
    let mut out = Vec::new();
    out.try_reserve_exact(count)?;
    each(page, |shape| {
        out.push(shape);
        Ok(())
    })?;
    ensure!(out.len() == count, "parking obstacle owner changed");
    Ok(out)
}
pub fn passage(input: &Inputs, p: [f64; 2]) -> bool {
    input.passages.iter().flatten().any(|passage| {
        passage
            .pts
            .windows(2)
            .any(|line| segment_distance(p, line[0], line[1]) < passage.w / 2. + 1.)
    })
}
