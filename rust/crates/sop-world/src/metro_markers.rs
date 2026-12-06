//! Source Metro constructor/place/sync data for entrance pictures only. No trip,
//! station choice, ticket, progression or underground world is created here.
use crate::{asset_hash::sha256, streaming::Coverage, timetables, MapIndex};
use anyhow::{ensure, Result};
use std::{mem::size_of, ops::Range, sync::Arc};
pub const MAX_ENTRANCES: usize = 4096;
pub const MAX_STATIONS: usize = 512;
pub const MAX_LINES: usize = 16;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
const MAX_BYTES:usize=PREPARATION_BYTES;
const MAX_JSON: usize = 1024 * 1024;
#[derive(Debug)]
pub struct Stop {
    pub name: String,
    pub at: [f64; 2],
}
#[derive(Debug)]
pub struct Line {
    pub reference: String,
    pub colour: String,
    pub stops: Vec<Stop>,
}
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub line: usize,
    pub stop: usize,
}
#[derive(Debug)]
pub struct Station {
    pub name: String,
    pub routes: Vec<Route>,
    pub entrances: Range<usize>,
    pub on_map: bool,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Entrance {
    pub station: usize,
    pub point: [f64; 2],
}
pub struct Catalogue {
    index: Arc<MapIndex>,
    coverage: Coverage,
    lines: Vec<Line>,
    stations: Vec<Station>,
    entrances: Vec<Entrance>,
    source_hash: [u8; 32],
    print_hash: [u8; 32],
    retained_bytes: usize,
}
fn name(value: &serde_json::Value) -> Result<String> {
    let s = value
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("metro text"))?;
    ensure!(
        s.len() <= 256 && !s.chars().any(char::is_control),
        "metro text bound"
    );
    Ok(s.into())
}
fn point(value: &serde_json::Value) -> Result<[f64; 2]> {
    let p = value
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or_else(|| anyhow::anyhow!("metro point"))?;
    let p = [
        p[0].as_f64().unwrap_or(f64::NAN),
        p[1].as_f64().unwrap_or(f64::NAN),
    ];
    ensure!(
        p.iter().all(|v| v.is_finite() && v.abs() <= 1e7),
        "metro point bounds"
    );
    Ok(p)
}
fn text_bytes(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s.as_bytes());
}
impl Catalogue {
    /// Read bytes from the SAME data source as this index: metro.json has local
    /// coordinates but no embedded CRS. No coordinate conversion is inferred.
    pub fn decode(index: Arc<MapIndex>, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_JSON, "metro JSON bytes");
        ensure!(index.tiles.len() <= 65_536, "metro coverage bound");
        let doc = timetables::parse_metro(
            bytes,
            timetables::Limits {
                bytes: MAX_JSON,
                depth: 32,
                nodes: 100_000,
                lines: MAX_LINES,
            },
        )?;
        let coverage = Coverage::new(&index);
        let mut lines = Vec::new();
        let mut stations: Vec<Station> = Vec::new();
        let mut entrances = Vec::new();
        let mut semantic = Vec::with_capacity(bytes.len());
        semantic.extend(b"METROPRINT1");
        semantic.extend((doc.lines().len() as u32).to_le_bytes());
        let mut total_stops = 0usize;
        for raw in doc.lines() {
            let reference = name(&raw["ref"])?;
            let mut colour = name(&raw["colour"])?;
            if colour.is_empty() {
                colour = "#687a69".into();
            }
            ensure!(
                colour.len() == 7
                    && colour.starts_with('#')
                    && colour.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),
                "metro native colour profile"
            );
            let line = lines.len();
            let source = raw["stations"].as_array().unwrap();
            total_stops = total_stops
                .checked_add(source.len())
                .ok_or_else(|| anyhow::anyhow!("metro stations overflow"))?;
            ensure!(total_stops <= MAX_STATIONS, "metro station bound");
            text_bytes(&mut semantic, &reference);
            text_bytes(&mut semantic, &colour);
            semantic.extend((source.len() as u32).to_le_bytes());
            let mut stops = Vec::with_capacity(source.len());
            for (stop, s) in source.iter().enumerate() {
                let station_name = name(&s["name"])?;
                let at = point(&s["at"])?;
                text_bytes(&mut semantic, &station_name);
                // Source uses first name's entrance array and appends every line
                // occurrence. Equal coordinates/another line are not new stations.
                let station = if let Some(i) = stations.iter().position(|v| v.name == station_name)
                {
                    i
                } else {
                    ensure!(stations.len() < MAX_STATIONS, "metro station bound");
                    let start = entrances.len();
                    for p in s["entrances"].as_array().unwrap() {
                        ensure!(entrances.len() < MAX_ENTRANCES, "metro entrance bound");
                        entrances.push(Entrance {
                            station: stations.len(),
                            point: point(p)?,
                        });
                    }
                    let end = entrances.len();
                    let on_map = entrances[start..end]
                        .iter()
                        .any(|e| coverage.at(e.point).is_some());
                    stations.push(Station {
                        name: station_name.clone(),
                        routes: Vec::new(),
                        entrances: start..end,
                        on_map,
                    });
                    stations.len() - 1
                };
                stations[station].routes.push(Route { line, stop });
                stops.push(Stop {
                    name: station_name,
                    at,
                });
            }
            lines.push(Line {
                reference,
                colour,
                stops,
            });
        }
        // Coverage's BTree allocation is conservatively charged at64B/key,
        // separately from the already-owned shared MapIndex.
        let retained_bytes = size_of::<Self>()
            + index.tiles.len() * 64
            + lines.capacity() * size_of::<Line>()
            + stations.capacity() * size_of::<Station>()
            + entrances.capacity() * size_of::<Entrance>()
            + lines
                .iter()
                .map(|l| {
                    l.reference.capacity()
                        + l.colour.capacity()
                        + l.stops.capacity() * size_of::<Stop>()
                        + l.stops.iter().map(|s| s.name.capacity()).sum::<usize>()
                })
                .sum::<usize>()
            + stations
                .iter()
                .map(|s| s.name.capacity() + s.routes.capacity() * size_of::<Route>())
                .sum::<usize>();
        ensure!(
            retained_bytes + bytes.len() * 16 + semantic.capacity() <= MAX_BYTES,
            "metro simultaneous preparation bytes"
        );
        Ok(Self {
            index,
            coverage,
            lines,
            stations,
            entrances,
            source_hash: sha256(bytes),
            print_hash: sha256(&semantic),
            retained_bytes,
        })
    }
    pub fn index(&self) -> &Arc<MapIndex> {
        &self.index
    }
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
    pub fn stations(&self) -> &[Station] {
        &self.stations
    }
    pub fn entrances(&self) -> &[Entrance] {
        &self.entrances
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.source_hash
    }
    pub fn print_hash(&self) -> [u8; 32] {
        self.print_hash
    }
    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }
    pub fn available(&self, p: [f64; 2]) -> bool {
        self.coverage.at(p).is_some()
    }
    pub fn in_map_entrances(&self) -> usize {
        self.entrances
            .iter()
            .filter(|e| self.available(e.point))
            .count()
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Placement {
    pub point: [f64; 2],
    pub facing: f64,
    pub placed: bool,
    pub gone: bool,
    pub shown: bool,
    pub detail: bool,
    pub height: Option<f64>,
}
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f64; 2],
    pub radius: f64,
    pub street: bool,
    pub few_reach: f64,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub placed: usize,
    pub gone: usize,
    pub shown: usize,
    pub detailed: usize,
    pub pending_support: usize,
    pub work: usize,
}
pub struct Placements {
    source: Arc<Catalogue>,
    rows: Vec<Placement>,
    status: Status,
}
impl Placements {
    pub fn new(source: Arc<Catalogue>) -> Self {
        let rows = source
            .entrances
            .iter()
            .map(|e| Placement {
                point: e.point,
                ..Default::default()
            })
            .collect();
        Self {
            source,
            rows,
            status: Status::default(),
        }
    }
    pub fn reset(&mut self) {
        for (row, e) in self.rows.iter_mut().zip(&self.source.entrances) {
            *row = Placement {
                point: e.point,
                ..Default::default()
            };
        }
        self.status = Status::default();
    }
    pub fn source(&self) -> &Arc<Catalogue> {
        &self.source
    }
    pub fn rows(&self) -> &[Placement] {
        &self.rows
    }
    pub fn status(&self) -> Status {
        self.status
    }
    /// None means unavailable, Some(255) positively blocked/outside source map.
    /// No height fallback is permitted. Cold placement reuses Source's exact
    /// nearestWalkable(30); unchanged frames only scan the retained entrance list.
    pub fn sync(
        &mut self,
        view: View,
        mut cell: impl FnMut(f64, f64) -> Option<u8>,
        mut height: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<()> {
        ensure!(
            view.eye.iter().all(|v| v.is_finite() && v.abs() <= 1e7)
                && view.radius.is_finite()
                && (0. ..=4096.).contains(&view.radius)
                && view.few_reach.is_finite()
                && (0. ..=2.4).contains(&view.few_reach),
            "metro view bounds"
        );
        let mut status = Status::default();
        for i in 0..self.rows.len() {
            status.work += 1;
            let old = self.rows[i].point;
            let near = (old[0] - view.eye[0]).abs() < view.radius
                && (old[1] - view.eye[1]).abs() < view.radius;
            if near && !self.rows[i].placed {
                // A 32m bounding footprint contains Source's 30m search and all
                // +/-1m foot samples. This avoids allocating an error/retrying a
                // broad search every redraw while any needed tile is missing.
                let mut ready = true;
                for x in [-32., 0., 32.] {
                    for y in [-32., 0., 32.] {
                        status.work += 1;
                        ready &= cell(old[0] + x, old[1] + y).is_some();
                    }
                }
                if ready {
                    let mut unavailable = false;
                    let point = crate::placement::nearest_walkable(
                        |x, y| {
                            status.work += 1;
                            ensure!(status.work <= 1_000_000, "metro placement work");
                            match cell(x, y) {
                                Some(v) => Ok(v),
                                None => {
                                    unavailable = true;
                                    anyhow::bail!("metro placement unavailable")
                                }
                            }
                        },
                        old[0],
                        old[1],
                        30.,
                    );
                    if !unavailable {
                        let point = point?;
                        let st = &self.source.stations[self.source.entrances[i].station];
                        let first = st.routes[0];
                        let centre = self.source.lines[first.line].stops[first.stop].at;
                        let moved =
                            sop_core::interaction::distance(point[0] - old[0], point[1] - old[1])
                                > 0.3;
                        let from = if moved { old } else { centre };
                        status.work += st.entrances.len();
                        ensure!(status.work <= 1_000_000, "metro merge work");
                        let gone = st.entrances.clone().any(|j| {
                            let o = &self.rows[j];
                            j != i
                                && o.placed
                                && !o.gone
                                && sop_core::interaction::distance(
                                    o.point[0] - point[0],
                                    o.point[1] - point[1],
                                ) < 6.
                        });
                        self.rows[i].point = point;
                        self.rows[i].facing = (point[0] - from[0]).atan2(from[1] - point[1]);
                        self.rows[i].placed = true;
                        self.rows[i].gone = gone;
                    }
                }
            }
            let row = &mut self.rows[i];
            row.height = if near && !row.gone && row.placed {
                height(row.point[0], row.point[1]).filter(|v| v.is_finite())
            } else {
                None
            };
            row.shown = near && !row.gone && row.height.is_some();
            if row.shown && view.street {
                let d2 =
                    (row.point[0] - view.eye[0]).powi(2) + (row.point[1] - view.eye[1]).powi(2);
                let r = 55. * view.few_reach * if row.detail { 1.15 } else { 1. };
                row.detail = d2 < r * r;
            } else {
                row.detail = false;
            }
            status.placed += usize::from(row.placed);
            status.gone += usize::from(row.gone);
            status.shown += usize::from(row.shown);
            status.detailed += usize::from(row.detail);
            status.pending_support +=
                usize::from(near && !row.gone && (!row.placed || row.height.is_none()));
        }
        self.status = status;
        Ok(())
    }
}

#[cfg(test)]
#[path = "metro_markers/tests.rs"]
mod tests;
