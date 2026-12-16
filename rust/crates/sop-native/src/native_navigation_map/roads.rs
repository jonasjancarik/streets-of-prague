//! The offline street layer spans the entire learned city at low zoom.
//! Count unique segments, then fill stable width groups without sorting.
//! A revision change discards both cursors before borrowing another batch.
use super::{GraphMemory, Navigation, Result, Segment, ensure};
use crate::{native_minimap::Status, navigation::KnownRoads};
use sop_render::{minimap::Layer, navigation_map::MAX_ROAD_SEGMENTS};
use sop_world::streaming::TileId;
use std::mem::size_of;

const MAX_INPUTS: usize = 1 << 21;
const SLICE: usize = 131_072;

fn poster_group(highway: &str, tunnel: bool) -> Option<usize> {
    if tunnel {
        return None;
    }
    Some(match highway.strip_suffix("_link").unwrap_or(highway) {
        "motorway" | "trunk" => 2,
        "primary" | "secondary" | "tertiary" => 1,
        _ => 0,
    })
}

#[derive(Default)]
pub(super) struct Roads {
    segments: Vec<Segment>,
    ends: [u32; 3],
    pending: Option<Build>,
    pub status: Status,
    memory: Option<GraphMemory>,
    pub error: Option<String>,
    retry: Option<std::time::Instant>,
}
struct Build {
    tile: usize,
    edge: usize,
    visited: usize,
    table: Vec<u64>,
    slots: usize,
    filling: bool,
    cursor: [u32; 3],
    _memory: GraphMemory,
}
impl Build {
    fn slot(&mut self, serial: u64) -> Result<usize> {
        ensure!(serial != 0, "invalid street serial");
        let mut i =
            (serial.wrapping_mul(11400714819323198485) >> (64 - self.table.len().ilog2())) as usize;
        loop {
            self.visited += 1;
            ensure!(self.visited <= 64 * MAX_INPUTS, "street map hash work");
            if self.table[i] == 0 || self.table[i] == serial {
                return Ok(i);
            }
            i = (i + 1) & (self.table.len() - 1);
        }
    }
}
impl Roads {
    pub fn defer(&mut self, error: anyhow::Error) {
        self.clear();
        self.status.refusals = 1;
        self.error = Some(format!("{error:#}"));
        self.retry = Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
    }
    pub fn retry(&self) -> bool {
        self.retry.is_some_and(|t| std::time::Instant::now() >= t)
    }
    pub fn clear(&mut self) {
        let revision = self.status.revision;
        *self = Self::default();
        self.status.revision = revision;
    }
    pub fn start(
        &mut self,
        nav: &Navigation,
        tiles: &[TileId],
        coverage: KnownRoads,
    ) -> Result<()> {
        self.clear();
        let inputs = tiles.iter().try_fold(0usize, |sum, &t| {
            let n = nav.overview_batch(t)?.len();
            ensure!(n <= MAX_INPUTS - sum, "street map receipt bound");
            Ok::<_, anyhow::Error>(sum + n)
        })?;
        let slots = (2 * inputs.max(1)).next_power_of_two();
        let memory = nav
            .drive
            .budget()
            .reserve_memory(slots * size_of::<u64>())?;
        let mut table = Vec::new();
        table.try_reserve_exact(slots)?;

        self.status.known_tiles = coverage.known_tiles;
        self.status.missing_tiles = coverage.missing_tiles;
        self.status.learnt = nav.drive.count();
        self.pending = Some(Build {
            tile: 0,
            edge: 0,
            table,
            slots,
            visited: 0,
            filling: false,
            cursor: [0; 3],
            _memory: memory,
        });
        Ok(())
    }
    pub fn step(&mut self, nav: &Navigation, tiles: &[TileId], centre: [f64; 2]) -> Result<()> {
        let Some(b) = self.pending.as_mut() else {
            return Ok(());
        };
        let mut work = 0;
        while work < SLICE {
            // Initialise storage under the same per-update bound as the
            // actual geometry, including the duplicate table on both passes.
            if b.table.len() < b.slots {
                let n = (b.slots - b.table.len()).min(SLICE - work);
                b.table.resize(b.table.len() + n, 0);
                work += n;
                continue;
            }
            if b.filling && self.segments.len() < self.status.segments {
                let n = (self.status.segments - self.segments.len()).min(SLICE - work);
                self.segments.resize(
                    self.segments.len() + n,
                    Segment {
                        a: [0.; 2],
                        b: [0.; 2],
                    },
                );
                work += n;
                continue;
            }
            if b.tile == tiles.len() {
                if b.filling {
                    ensure!(b.cursor == self.ends, "street map group drift");
                    self.status.revision = self
                        .status
                        .revision
                        .checked_add(1)
                        .ok_or_else(|| anyhow::anyhow!("map revision"))?;
                    self.status.ready = true;
                    self.status.visible = true;
                    self.status.rebuilds += 1;
                    self.pending = None;
                    return Ok(());
                }
                let n = self.status.segments;
                if n > 0 {
                    self.memory = Some(
                        nav.drive
                            .budget()
                            .reserve_memory(n * size_of::<Segment>())?,
                    );
                    self.segments.try_reserve_exact(n)?;
                }
                self.ends[1] += self.ends[0];
                self.ends[2] += self.ends[1];
                b.cursor = [0, self.ends[0], self.ends[1]];
                b.table.clear();
                b.tile = 0;
                b.edge = 0;
                b.filling = true;
                continue;
            }
            let edges = nav.overview_batch(tiles[b.tile])?;
            while b.edge < edges.len() && work < SLICE {
                let edge = &edges[b.edge];
                b.edge += 1;
                work += 1;
                let raw = edge.raw();
                let Some(group) = poster_group(&raw.hw, raw.tunnel) else {
                    continue;
                };
                let id = edge.serial().0;
                let pos = b.slot(id)?;
                if b.table[pos] == id {
                    continue;
                }
                if let Some(twin) = edge.twin() {
                    let other = b.slot(twin.0)?;
                    if b.table[other] == twin.0 {
                        continue;
                    }
                }
                b.table[pos] = id;
                let n = raw.pts.len().saturating_sub(1);
                if !b.filling {
                    ensure!(
                        n <= MAX_ROAD_SEGMENTS - self.status.segments,
                        "street map segment bound"
                    );
                    self.status.roads += 1;
                    self.status.segments += n;
                    self.ends[group] += n as u32;
                    continue;
                }
                work += n;
                let local = |p: [f64; 2]| -> Result<[f32; 2]> {
                    let v = [(p[0] - centre[0]) as f32, (p[1] - centre[1]) as f32];
                    ensure!(
                        v.iter().all(|n| n.abs() <= 16_777_216.),
                        "street map coordinate"
                    );
                    Ok(v)
                };
                let begin = b.cursor[group] as usize;
                ensure!(
                    begin + n <= self.ends[group] as usize,
                    "street map changed during fill"
                );
                for (line, pair) in self.segments[begin..begin + n]
                    .iter_mut()
                    .zip(raw.pts.windows(2))
                {
                    *line = Segment {
                        a: local(pair[0])?,
                        b: local(pair[1])?,
                    };
                }
                b.cursor[group] += n as u32;
            }
            if b.edge == edges.len() {
                b.tile += 1;
                b.edge = 0;
            }
        }
        Ok(())
    }
    pub fn layer(&self) -> Layer<'_> {
        if self.status.ready {
            Layer {
                revision: self.status.revision,
                segments: &self.segments,
                ends: self.ends,
            }
        } else {
            Layer {
                revision: 0,
                segments: &[],
                ends: [0; 3],
            }
        }
    }
    pub fn bytes(&self) -> usize {
        self.segments.capacity() * size_of::<Segment>()
            + self
                .pending
                .as_ref()
                .map_or(0, |b| b.table.capacity() * size_of::<u64>())
    }
}
#[test]
fn poster_classifies_primary_as_main_and_omits_tunnels() {
    assert_eq!(poster_group("primary_link", false), Some(1));
    assert_eq!(poster_group("trunk_link", false), Some(2));
    assert_eq!(poster_group("service", false), Some(0));
    assert_eq!(poster_group("motorway", true), None);
}
