use super::*;
use crate::{bounded::World, roads};
type Point = [f64; 2];
struct Edge<'a> {
    source: &'a roads::Street,
    pts: Vec<Point>,
}
fn same(a: &roads::Street, b: &roads::Street) -> bool {
    std::ptr::eq(a, b) || (a.u == b.u && a.v == b.v) || (a.u == b.v && a.v == b.u)
}
fn near_tram(p: Point, trams: &[&[Point]]) -> bool {
    trams.iter().any(|line| {
        line.windows(2)
            .any(|s| sop_core::network::seg_dist(p[0], p[1], s[0], s[1]) < 3.)
    })
}
fn paints(e: &Edge<'_>, trams: &[&[Point]]) -> bool {
    let s = e.source;
    let n = s.lanes.unwrap_or(0.);
    let major = matches!(
        s.hw.as_str(),
        "motorway"
            | "trunk"
            | "primary"
            | "secondary"
            | "tertiary"
            | "motorway_link"
            | "trunk_link"
            | "primary_link"
            | "secondary_link"
            | "tertiary_link"
    );
    if matches!(
        s.surface.as_deref(),
        Some("sett" | "cobblestone" | "unhewn_cobblestone" | "paving_stones")
    ) || (!major && n < 2.)
        || (!s.oneway && s.u > s.v)
    {
        return false;
    }
    let edge = matches!(
        s.hw.as_str(),
        "motorway" | "trunk" | "primary" | "motorway_link" | "trunk_link"
    );
    if s.oneway {
        return edge
            || n > 1.
            || s.hw.ends_with("_link")
            || (major && (s.maxspeed.unwrap_or(0.) >= 70. || s.name.is_none()));
    }
    edge || n >= 4.
        || ![e.pts[0], e.pts[e.pts.len() / 2], *e.pts.last().unwrap()]
            .into_iter()
            .any(|p| near_tram(p, trams))
}
fn sides(e: &Edge<'_>, trams: &[&[Point]], m: &mut Meter<'_>) -> Result<Vec<[f64; 2]>> {
    let width = e.source.width.context("static tram source street width")?;
    ensure!(
        width.is_finite() && width > 0. && width < 100.,
        "static tram street width"
    );
    let mut off = -1_f64;
    for pair in e.pts.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len < 0.1 {
            continue;
        }
        let ux = (b[0] - a[0]) / len;
        let uy = (b[1] - a[1]) / len;
        for line in trams {
            for p in *line {
                m.work(1)?;
                let along = (p[0] - a[0]) * ux + (p[1] - a[1]) * uy;
                let across = ((p[0] - a[0]) * uy - (p[1] - a[1]) * ux).abs();
                if along >= 0. && along <= len && across < 4. {
                    off = off.max(across)
                }
            }
        }
    }
    let half = if off < 0. {
        width
    } else {
        width.max(2. * (off + 0.75 + 2.6))
    } / 2.;
    let Some(deck) = e.source.deck.as_ref().filter(|_| half <= width / 2.) else {
        return Ok(vec![[half; 2]; e.pts.len()]);
    };
    ensure!(
        deck.len() == 2 && deck.iter().flatten().all(|v| v.is_finite()),
        "static tram source deck sides"
    );
    let [a, b] = [deck[0], deck[1]];
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let d2 = dx * dx + dy * dy;
    let d2 = if d2 == 0. { 1. } else { d2 };
    Ok(e.pts
        .iter()
        .map(|p| {
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / d2).clamp(0., 1.);
            [a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
        })
        .collect())
}
fn off_others(
    line: Vec<Point>,
    own: &Edge<'_>,
    edges: &[Edge<'_>],
    m: &mut Meter<'_>,
) -> Result<Vec<Vec<Point>>> {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in &line {
        b = [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    }
    let others = edges
        .iter()
        .filter(|e| {
            if same(e.source, own.source)
                || e.source.bridge != own.source.bridge
                || e.source.tunnel != own.source.tunnel
            {
                return false;
            }
            let r = e.source.width.unwrap_or(f64::NAN) / 2.;
            e.pts.iter().any(|p| {
                p[0] > b[0] - r - 30.
                    && p[0] < b[2] + r + 30.
                    && p[1] > b[1] - r - 30.
                    && p[1] < b[3] + r + 30.
            })
        })
        .collect::<Vec<_>>();
    if others.is_empty() {
        return Ok(vec![line]);
    }
    let mut out = Vec::new();
    let mut run = Vec::new();
    let mut straight = false;
    for pair in line.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 2.).ceil().max(1.) as usize;
        ensure!(n <= 32768, "static tram kerb samples");
        for k in 0..n {
            m.work(1)?;
            let p = [
                a[0] + (b[0] - a[0]) * k as f64 / n as f64,
                a[1] + (b[1] - a[1]) * k as f64 / n as f64,
            ];
            let q = [
                a[0] + (b[0] - a[0]) * (k + 1) as f64 / n as f64,
                a[1] + (b[1] - a[1]) * (k + 1) as f64 / n as f64,
            ];
            let mid = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            let mut covered = false;
            for e in &others {
                for s in e.pts.windows(2) {
                    m.work(1)?;
                    if sop_core::network::seg_dist(mid[0], mid[1], s[0], s[1])
                        < e.source.width.unwrap() / 2. - 0.6
                    {
                        covered = true;
                        break;
                    }
                }
                if covered {
                    break;
                }
            }
            if covered {
                if run.len() > 1 {
                    out.push(std::mem::take(&mut run))
                }
                run.clear();
            } else if run.is_empty() {
                run.extend([p, q]);
                straight = true;
            } else if straight && k > 0 {
                *run.last_mut().unwrap() = q;
            } else {
                run.push(q);
                straight = true;
            }
        }
    }
    if run.len() > 1 {
        out.push(run)
    }
    Ok(out)
}
pub(super) fn prepare(
    out: &mut Prepared,
    world: &Arc<World>,
    all_trams: &[&[Point]],
    m: &mut Meter<'_>,
) -> Result<()> {
    let t = &world.tiles[0].metadata;
    ensure!(t.structures.len() <= 64, "static tram declared level bound");
    let mut tracks = vec![Vec::<Vec<Point>>::new(); t.structures.len()];
    if let Some(deck) = &t.deck_rails {
        for r in deck {
            let i = t
                .structures
                .iter()
                .position(|s| s.level == r.level)
                .context("static tram deck level absent")?;
            ensure!(
                t.structures[i].kind == crate::levels::Kind::Bridge,
                "static tram deck is not bridge"
            );
            tracks[i].push(r.pts.clone());
            m.stats.deck_spans += 1;
        }
    } else {
        for pts in all_trams {
            if pts.len() < 2 {
                continue;
            }
            let mut sampled = Vec::new();
            for pair in pts.windows(2) {
                let a = pair[0];
                let b = pair[1];
                let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 4.).ceil().max(1.) as usize;
                ensure!(n <= 32768, "static tram level samples");
                for k in 0..n {
                    sampled.push([
                        a[0] + (b[0] - a[0]) * k as f64 / n as f64,
                        a[1] + (b[1] - a[1]) * k as f64 / n as f64,
                    ]);
                }
            }
            sampled.push(*pts.last().unwrap());
            let mut run = Vec::new();
            let mut previous = None;
            for pair in sampled.windows(2) {
                let mid = [
                    (pair[0][0] + pair[1][0]) / 2.,
                    (pair[0][1] + pair[1][1]) / 2.,
                ];
                let mut best = None;
                for (i, s) in t.structures.iter().enumerate() {
                    m.work(1)?;
                    if s.kind == crate::levels::Kind::Bridge
                        && world
                            .declared_level(i)
                            .is_some_and(|(l, _)| l.mask.at(mid[0], mid[1]))
                        && best.is_none_or(|b: usize| s.level < t.structures[b].level)
                    {
                        best = Some(i)
                    }
                }
                if previous != best {
                    if let Some(i) = previous {
                        tracks[i].push(std::mem::take(&mut run));
                        m.stats.deck_spans += 1;
                    }
                    run.clear();
                    if best.is_some() {
                        run.push(pair[0])
                    }
                    previous = best;
                }
                if best.is_some() {
                    run.push(pair[1])
                }
            }
            if let Some(i) = previous {
                tracks[i].push(run);
                m.stats.deck_spans += 1;
            }
        }
    }
    if tracks.iter().all(Vec::is_empty) {
        return Ok(());
    }
    let (level_lines, work) = world.tram_level_lines((WORK - m.stats.work) as usize)?;
    m.work(work as u64)?;
    let scratch = tracks.capacity() * size_of::<Vec<Vec<Point>>>()
        + tracks
            .iter()
            .map(|t| {
                t.capacity() * size_of::<Vec<Point>>()
                    + t.iter().map(|l| l.capacity() * 16).sum::<usize>()
            })
            .sum::<usize>()
        + level_lines.capacity() * size_of::<roads::LevelLine>()
        + level_lines
            .iter()
            .map(|l| l.pts.capacity() * 16)
            .sum::<usize>();
    ensure!(scratch <= 1024 * 1024, "static tram deck input scratch");
    for (i, trams) in tracks.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
        m.stats.decks += 1;
        let trams = trams.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let mut edges = Vec::new();
        for line in level_lines.iter().filter(|e| e.level == i) {
            if line.pts.len() >= 2 {
                edges.push(Edge {
                    source: &t.drive[line.source],
                    pts: line.pts.clone(),
                });
            }
        }
        ensure!(edges.len() <= 1024, "static tram deck street bound");
        // Held lane-paint is a separate missing native family. Refuse only a
        // deck which actually requires it; the two genuine Ujezd spans do not.
        ensure!(
            !edges.iter().any(|e| paints(e, &trams)),
            "static tram deck held lane paint unavailable"
        );
        let structure = &t.structures[i];
        let mut order = -599;
        if edges.is_empty() {
            let g = geometry::polygons(&structure.polys, m)?;
            finish::append(out, world, g, Kind::DeckAsphalt, Some(i), order, m)?;
            order += 1;
        } else {
            let g = geometry::polygons(&structure.polys, m)?;
            finish::append(out, world, g, Kind::DeckMosaic, Some(i), order, m)?;
            order += 1;
            let widths = edges
                .iter()
                .map(|e| sides(e, &trams, m))
                .collect::<Result<Vec<_>>>()?;
            for (e, s) in edges.iter().zip(&widths) {
                let g = geometry::ribbon(&e.pts, s, m)?;
                finish::append(out, world, g, Kind::DeckAsphalt, Some(i), order, m)?;
                order += 1;
            }
            let mut kerbs = Vec::new();
            for (e, s) in edges.iter().zip(&widths) {
                for dist in [
                    s.iter().map(|s| s[0]).collect::<Vec<_>>(),
                    s.iter().map(|s| -s[1]).collect::<Vec<_>>(),
                ] {
                    let line = geometry::offset_by(&e.pts, &dist);
                    kerbs.extend(off_others(line, e, &edges, m)?);
                }
            }
            let refs = kerbs.iter().map(Vec::as_slice).collect::<Vec<_>>();
            let g = geometry::ribbons(&refs, &[[-0.125, 0.125]], false, m)?;
            finish::append(out, world, g, Kind::DeckKerb, Some(i), order, m)?;
            order += 1;
        }
        if let Some(s) = &structure.deck_surface {
            for (polys, kind) in [
                (&s.pavement, Kind::SurveyPavement),
                (&s.road, Kind::SurveyRoad),
            ] {
                let g = geometry::polygons(polys, m)?;
                finish::append(out, world, g, kind, Some(i), order, m)?;
                order += 1;
            }
        }
        let g = geometry::ribbons(&trams, &[[-0.648, -0.792], [0.648, 0.792]], true, m)?;
        finish::append(out, world, g, Kind::Rail, Some(i), order, m)?;
    }
    Ok(())
}
