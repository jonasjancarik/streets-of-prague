//! Cold mission places in Source order: prepared tram halts, then in-map taxi
//! destinations. This prepares no vehicle, passenger, timetable or movement.
use crate::{MapIndex, timetables::TramDocument};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sop_core::taxi_mission::{MAX_PLACES, Place, Places};
use std::sync::Arc;

/// All tram lines together: 172,000 points with the surveyed curves of 23 December.
const MAX_POINTS: usize = 524_288;
const NAMED: [(&str, f64, f64); 10] = [
    ("Old Town Square", 14.4196, 50.0880),
    ("Wenceslas Square", 14.4282, 50.0802),
    ("Main Station", 14.4350, 50.0835),
    ("Charles Square", 14.4185, 50.0760),
    ("Náměstí Míru", 14.4378, 50.0754),
    ("Anděl", 14.4036, 50.0712),
    ("Újezd", 14.4052, 50.0808),
    ("Prague Castle", 14.3975, 50.0898),
    ("Letná", 14.4250, 50.0975),
    ("Vyšehrad", 14.4200, 50.0650),
];
// Source jobs.ts SIGHTS, unchanged authored order/road-side coordinates.
const SIGHTS: [(&str, f64, f64); 13] = [
    ("Pražský hrad", 14.4012, 50.0922),
    ("Karlův most", 14.4136, 50.0863),
    ("Staroměstské náměstí", 14.4199, 50.0882),
    ("Národní muzeum", 14.4307, 50.0790),
    ("Tančící dům", 14.4141, 50.0755),
    ("Národní divadlo", 14.4134, 50.0810),
    ("Rudolfinum", 14.4155, 50.0899),
    ("Obecní dům", 14.4280, 50.0875),
    ("Malostranské náměstí", 14.4034, 50.0880),
    ("Vyšehrad", 14.4178, 50.0644),
    ("Žižkovská věž", 14.4513, 50.0809),
    ("Strahovský klášter", 14.3893, 50.0861),
    ("Výstaviště", 14.4302, 50.1062),
];
/// Complete Source inMap/projected SIGHTS snapshot. An actually smaller map may
/// contain fewer than three; the planner preserves that genuine null outcome.
pub fn prepare_sights(index: &MapIndex) -> Result<Arc<Places>> {
    let projection = index.projection()?;
    let mut sights = Vec::with_capacity(SIGHTS.len());
    for (name, lon, lat) in SIGHTS {
        if projection.contains(lon, lat) {
            let [x, y] = projection.to_local(lon, lat)?;
            sights.push(Place {
                name: name.into(),
                x,
                y,
            });
        }
    }
    Ok(Places::new(sights)?)
}
fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .context("mission halt number")
}
fn name(v: &Value) -> Result<&str> {
    let s = v.as_str().context("mission halt name")?;
    ensure!(s.len() <= 4096, "mission halt name budget");
    Ok(s)
}
struct Halt<'a> {
    s: f64,
    name: &'a str,
}
/// Equivalent to trams.prepare/Loop.at followed by Passengers' stable 12 m,
/// same-name deduplication. No map filtering of tram halts exists in Source.
pub fn prepare(index: &MapIndex, document: &TramDocument) -> Result<Arc<Places>> {
    let mut places: Vec<Place> = Vec::new();
    let mut points = 0usize;
    let mut candidates = 0usize;
    for line in document.lines() {
        let raw = line["pts"].as_array().context("mission line path")?;
        points = points.checked_add(raw.len()).context("mission path size")?;
        ensure!(
            points <= MAX_POINTS && raw.len() >= 2,
            "mission path point budget"
        );
        let mut path = Vec::with_capacity(raw.len());
        let mut cum = Vec::with_capacity(raw.len());
        let mut length = 0.;
        for p in raw {
            let p = [number(&p[0])?, number(&p[1])?];
            if let Some(last) = path.last().copied() {
                let last: [f64; 2] = last;
                length += (p[0] - last[0]).hypot(p[1] - last[1]);
            }
            path.push(p);
            cum.push(length);
        }
        ensure!(
            length.is_finite() && length > 0.,
            "mission line path length"
        );
        let turns = line["turns"].as_array().context("mission line turns")?;
        let stops = line["stops"].as_array().context("mission line stops")?;
        candidates = candidates
            .checked_add(turns.len())
            .and_then(|n| n.checked_add(stops.len()))
            .context("mission halt count")?;
        ensure!(candidates <= MAX_PLACES, "mission halt candidate budget");
        let mut turn_halts = Vec::with_capacity(turns.len());
        for t in turns {
            turn_halts.push(Halt {
                s: number(&t["at"])?,
                name: name(&t["where"])?,
            });
        }
        let mut halts: Vec<Halt<'_>> = Vec::with_capacity(stops.len() + turns.len());
        for stop in stops {
            let s = number(&stop[0])?;
            let name = name(&stop[1])?;
            if turn_halts.iter().any(|t| wrap(t.s - s, length) < 40.)
                || halts.last().is_some_and(|last| s - last.s < 20.)
            {
                continue;
            }
            halts.push(Halt { s, name });
        }
        halts.extend(turn_halts);
        // Source Array.sort is stable, including a stop/turn at the same s.
        halts.sort_by(|a, b| a.s.partial_cmp(&b.s).expect("finite halt distances"));
        for halt in halts {
            let s = wrap(halt.s, length);
            let lo = cum[1..].partition_point(|c| *c < s) + 1;
            let a = path[lo - 1];
            let b = path[lo];
            let d = cum[lo] - cum[lo - 1];
            let t = (s - cum[lo - 1]) / if d == 0. { 1. } else { d };
            let x = a[0] + (b[0] - a[0]) * t;
            let y = a[1] + (b[1] - a[1]) * t;
            if !places
                .iter()
                .any(|p| p.name == halt.name && (p.x - x).hypot(p.y - y) <= 12.)
            {
                places.push(Place {
                    name: halt.name.to_owned(),
                    x,
                    y,
                });
            }
        }
    }
    let projection = index.projection()?;
    for (name, lon, lat) in NAMED {
        if projection.contains(lon, lat) {
            let [x, y] = projection.to_local(lon, lat)?;
            places.push(Place {
                name: name.to_owned(),
                x,
                y,
            });
        }
    }
    Ok(Places::new(places)?)
}
fn wrap(s: f64, length: f64) -> f64 {
    ((s % length) + length) % length
}
