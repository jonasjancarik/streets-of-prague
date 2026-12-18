//! Source fitTerrain coefficients are inferred once during map assembly.
//! Evaluate at the requested side and position for both support and display.
use crate::{
    TileMetadata,
    bounded::{Polygon, in_polygon},
    levels::{self, Ramp},
    source_math::hypot2,
    tin::Tin,
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::collections::BTreeMap;
mod approach;
mod banks;
mod grade;
mod sections;
mod surfaces;

#[derive(Clone, Copy)]
struct Query {
    x: f64,
    y: f64,
    side: Option<u8>,
    reference: f64,
    bounds: [f64; 4],
}
impl Query {
    fn labelled(self) -> bool {
        self.side.unwrap_or_default() != 0
    }
    fn edge(self) -> f64 {
        let [a, b, c, d] = self.bounds;
        (self.x - a).min(self.y - b).min(c - self.x).min(d - self.y)
    }
}
fn ease(v: f64) -> f64 {
    if v <= 0. {
        0.
    } else if v >= 1. {
        1.
    } else {
        v * v * (3. - 2. * v)
    }
}
fn fade(v: f64) -> f64 {
    1. - ease(v)
}
// Retained allocation, including spare capacity.
#[allow(clippy::ptr_arg)]
fn heap<T>(v: &Vec<T>) -> usize {
    v.capacity() * size_of::<T>()
}
#[allow(clippy::ptr_arg)]
fn polys(v: &Vec<Polygon>) -> usize {
    heap(v)
        + v.iter()
            .map(|p| heap(p) + p.iter().map(heap).sum::<usize>())
            .sum::<usize>()
}
#[derive(Default, Debug)]
struct Cells {
    map: BTreeMap<(i32, i32), Vec<usize>>,
    count: usize,
}
impl Cells {
    fn add(&mut self, [x, y]: [f64; 2], r: f64, size: f64, i: usize) -> Result<()> {
        self.rect([x - r, y - r, x + r, y + r], size, i)
    }
    fn rect(&mut self, b: [f64; 4], size: f64, i: usize) -> Result<()> {
        ensure!(b.iter().all(|v| v.abs() < 1e6), "terrain fit coordinate");
        let [x, y, u, v] = b.map(|p| (p / size).floor() as i32);
        ensure!(u >= x && v >= y, "terrain fit range");
        self.count = self
            .count
            .saturating_add(((u - x + 1) as usize).saturating_mul((v - y + 1) as usize));
        ensure!(self.count <= 1_048_576, "terrain fit cell allocation");
        for a in x..=u {
            for b in y..=v {
                self.map.entry((a, b)).or_default().push(i)
            }
        }
        Ok(())
    }
    fn at(&self, x: f64, y: f64, size: f64) -> &[usize] {
        self.map
            .get(&((x / size).floor() as i32, (y / size).floor() as i32))
            .map_or(&[], Vec::as_slice)
    }
    fn bytes(&self) -> usize {
        self.map.values().map(|v| heap(v) + 128).sum()
    }
}
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Fit {
    #[serde(rename = "box")]
    bounds: [f64; 4],
    runs: Vec<(usize, usize, u8)>,
    points: Vec<[f64; 2]>,
    abutments: Vec<[f64; 4]>,
    #[serde(skip)]
    steep: Vec<u8>,
    #[serde(skip)]
    cols: usize,
    grade: grade::Grade,
    banks: Option<banks::Banks>,
    #[serde(flatten)]
    approaches: approach::Approaches,
    sections: Vec<sections::Section>,
    rail_bed: Vec<surfaces::Post>,
    rail_ends: Vec<surfaces::Post>,
    deck_joints: Vec<surfaces::Joint>,
    tram_joints: Vec<surfaces::Tip>,
    slab_caps: Vec<Ramp>,
    floors: Vec<Ramp>,
    stairs: Vec<surfaces::Stair>,
    road_grades: Option<Vec<levels::Grade>>,
    #[serde(skip)]
    section_cells: Cells,
    #[serde(skip)]
    rail_cells: Cells,
    #[serde(skip)]
    caps: Option<levels::Ramps>,
    #[serde(skip)]
    floor_index: Option<levels::Ramps>,
    #[serde(skip)]
    street: Option<levels::Grades>,
    #[serde(skip)]
    trees: Vec<(usize, f64, f64)>,
    #[serde(skip)]
    pub(crate) footprint: Vec<Polygon>,
}
impl Fit {
    pub(crate) fn lamp_mount(&self,x:f64,y:f64,reference:f64)->Option<[f64;4]> {
        self.banks.as_ref()?.mount(x,y,reference)
    }
    pub(crate) fn portal_axes(&self)->impl ExactSizeIterator<Item=[f64;6]>+'_{self.approaches.portal_axes()}
    pub(crate) fn in_box_pass(&self,x:f64,y:f64,level:i32)->bool {
        self.approaches.in_box_pass(x,y,level)
    }
    pub(crate) fn formation(&self)->bool{!self.rail_bed.is_empty()||self.approaches.formation()}
    pub(crate) fn approach_lift(&self,level:i32,x:f64,y:f64)->f64{self.approaches.lift(level,x,y)}
    pub(crate) fn extend_span(&self,level:i32,pts:&mut [[f64;2]]){self.approaches.extend(level,pts)}
    pub(crate) fn retained_bytes(&self) -> usize {
        let profiles =
            |v: &Vec<Ramp>| heap(v) + v.iter().map(|r| heap(&r.pts)).sum::<usize>() + v.len() * 40;
        size_of::<Self>()
            + heap(&self.runs)
            + heap(&self.points)
            + heap(&self.abutments)
            + heap(&self.steep)
            + self.grade.bytes()
            + self.banks.as_ref().map_or(0, banks::Banks::bytes)
            + self.approaches.bytes()
            + heap(&self.sections)
            + heap(&self.rail_bed)
            + heap(&self.rail_ends)
            + heap(&self.deck_joints)
            + heap(&self.tram_joints)
            + heap(&self.stairs)
            + profiles(&self.slab_caps)
            + profiles(&self.floors)
            + self.road_grades.as_ref().map_or(0, heap)
            + self.section_cells.bytes()
            + self.rail_cells.bytes()
            + self
                .street
                .as_ref()
                .map_or(0, levels::Grades::retained_bytes)
            + heap(&self.trees)
            + polys(&self.footprint)
    }
    pub(crate) fn detail(&self, x: f64, y: f64) -> Option<(bool, bool, u8)> {
        if self.steep.is_empty() && self.points.is_empty() && self.abutments.is_empty() {
            return None;
        }
        let near = self
            .points
            .iter()
            .any(|[a, b]| (x - a).powi(2) + (y - b).powi(2) < 12.25);
        let join = self
            .abutments
            .iter()
            .any(|&[a, b, c, d]| x >= a && x <= c && y >= b && y <= d);
        let i = ((x - self.bounds[0]) / 2.).floor();
        let j = ((y - self.bounds[1]) / 2.).floor();
        let steep = if i >= 0.
            && j >= 0.
            && i < (self.cols as f64)
            && j < (self.steep.len() / self.cols) as f64
        {
            self.steep[j as usize * self.cols + i as usize]
        } else {
            0
        };
        Some((near, join, steep))
    }
    pub(crate) fn terrace(&self) -> Option<&crate::terrain::Terrace> {
        self.banks.as_ref().map(|b| &b.terrace)
    }
    pub(crate) fn label(&self, x: f64, y: f64) -> u8 {
        self.terrace()
            .filter(|t| t.polys.iter().any(|p| in_polygon(p, x, y)))
            .map_or(0, |t| t.label)
    }
    pub(crate) fn trim(&self, trees: &mut [Vec<f64>]) -> Result<()> {
        for &(i, x, y) in &self.trees {
            let p = trees.get_mut(i).context("lawn tree index")?;
            ensure!(p.len() >= 2, "lawn tree coordinates");
            p[0] = x;
            p[1] = y
        }
        Ok(())
    }
    pub(crate) fn at(&self, tin: &Tin, x: f64, y: f64, side: Option<u8>, reference: f64, h: f64) -> f64 {
        self.surface_at::<false>(tin, x, y, side, reference, h)
    }
    pub(crate) fn surface_at<const UPPER: bool>(
        &self,
        tin: &Tin,
        x: f64,
        y: f64,
        side: Option<u8>,
        reference: f64,
        h: f64,
    ) -> f64 {
        let q = Query {
            x,
            y,
            side,
            reference,
            bounds: self.bounds,
        };
        let raw = |p: Query| {
            if x == p.x && y == p.y && side == p.side {
                h
            } else {
                tin.raw_sample(p.x, p.y, p.side, reference)
                    .unwrap_or(f64::NAN)
            }
        };
        let grade = |p| self.grade.at(p, raw(p), &raw);
        let local = |p: Query| {
            let h = match &self.banks {
                Some(b) => b.at(p, false, &grade),
                None => grade(p),
            };
            let h = self
                .approaches
                .at(p, h, self.terrace().map(|t| t.label), &raw);
            self.joined(p, self.sections_at::<UPPER>(p, h))
        };
        let road = |p: Query| match (&self.street, &self.road_grades) {
            (Some(g), Some(rows)) => g.sample(rows, || local(p), [p.x, p.y], 0, p.side, reference),
            _ => local(p),
        };
        let h = match &self.banks {
            Some(b) if b.graded && self.street.is_some() => b.at(q, true, &road),
            _ => road(q),
        };
        self.stair(q, h)
    }
}
#[derive(Deserialize)]
pub(crate) struct Survey {
    flights: Vec<(usize, crate::surveyed_stairs::Flight)>,
    repairs: Vec<(usize, f64)>,
    grids: Vec<(usize, usize, Option<f64>)>,
    decks: Vec<(usize, Vec<Ramp>)>,
    trees: Vec<(usize, f64, f64)>,
    roads: Vec<Polygon>,
    footprint: Vec<Polygon>,
    fit: Box<Fit>,
}
impl Survey {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Option<Self>> {
        #[derive(Deserialize)]
        struct Envelope<'a> {
            #[serde(borrow, rename = "nativeTerrain")]
            fit: Option<&'a serde_json::value::RawValue>,
        }
        let row: Envelope = serde_json::from_slice(bytes)?;
        row.fit
            .map(|v| serde_json::from_str(v.get()).context("native terrain fit"))
            .transpose()
    }
    pub(crate) fn apply(
        self,
        tin: &mut Tin,
        tile: &mut TileMetadata,
        grids: &mut [levels::Grid],
    ) -> Result<usize> {
        let mut fit = self.fit;
        ensure!(fit.bounds == tile.r#box, "terrain fit bounds");
        let mut heights = tin.file.h.iter_mut().flatten().enumerate();
        for (i, h) in self.repairs {
            let (_, p) = heights
                .find(|(k, _)| *k == i)
                .context("TIN repair order or index")?;
            p.1 = h;
        }
        for (i, j, z) in self.grids {
            *grids
                .get_mut(i)
                .and_then(|g| g.heights.get_mut(j))
                .context("terrain deck grid index")? = z.unwrap_or(f64::NAN);
        }
        let mut extra = polys(&self.roads);
        for (i, f) in self.flights {
            extra += heap(&f.t) + heap(&f.n) + f.t.iter().chain(&f.n).map(heap).sum::<usize>();
            *tile.flights.get_mut(i).context("terrain stair index")? = f;
        }
        let [a, b, c, d] = fit.bounds;
        fit.cols = ((c - a) / 2.).ceil() as usize;
        let rows = ((d - b) / 2.).ceil() as usize;
        ensure!(
            (1..=2048).contains(&fit.cols) && (1..=2048).contains(&rows),
            "terrain detail dimensions"
        );
        if !fit.runs.is_empty() {
            fit.steep.resize(fit.cols * rows, 0);
            let mut last = 0;
            for (start, end, value) in std::mem::take(&mut fit.runs) {
                ensure!(
                    start >= last && matches!(value, 1 | 2),
                    "terrain detail order"
                );
                fit.steep
                    .get_mut(start..end)
                    .context("terrain detail extent")?
                    .fill(value);
                last = end;
            }
        }
        if !self.roads.is_empty() {
            tile.roads
                .entry("road".into())
                .or_default()
                .extend(self.roads)
        }
        for (i, ramps) in self.decks {
            extra += heap(&ramps) + ramps.iter().map(|r| heap(&r.pts)).sum::<usize>();
            tile.structures
                .get_mut(i)
                .context("terrain ramp index")?
                .ramps = ramps;
        }
        fit.footprint = self.footprint;
        fit.trees = self.trees;
        fit.grade.index()?;
        if let Some(b) = &mut fit.banks {
            b.index()?
        }
        fit.approaches.validate()?;
        fit.index_sections()?;
        fit.index_rail()?;
        if !fit.slab_caps.is_empty() {
            fit.caps = Some(levels::Ramps::new(&fit.slab_caps)?)
        }
        if !fit.floors.is_empty() {
            fit.floor_index = Some(levels::Ramps::new(&fit.floors)?)
        }
        if let Some(v) = &fit.road_grades {
            fit.street = Some(levels::Grades::new(v)?)
        }
        ensure!(
            fit.retained_bytes() <= crate::MAX_ASSET_BYTES,
            "terrain fit allocation"
        );
        tin.fit = Some(fit);
        Ok(extra)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Opt in with an isolated --stage output and selected i_j keys. Keep
    // generated city pages out of the crate and ordinary unit tests.
    #[test]
    #[ignore = "requires SOP_SURVEY_DIR and SOP_SURVEY_KEYS"]
    fn staged_city_consumers_agree() -> Result<()> {
        use crate::{MapIndex, passages::Prepared, streaming::TileId};
        use std::{fs, path::PathBuf, sync::Arc};
        let root = PathBuf::from(std::env::var("SOP_SURVEY_DIR")?);
        let index = Arc::new(MapIndex::decode(&fs::read(root.join("index.json"))?)?);
        let keys = std::env::var("SOP_SURVEY_KEYS")?;
        for key in keys.split(',') {
            let (i, j) = key.split_once('_').context("expected i_j")?;
            let id = TileId(i.parse()?, j.parse()?);
            let dir = root.join("tiles");
            let check = || -> Result<()> {
                let bytes = fs::read(dir.join(format!("{key}.json")))?;
                let tile = TileMetadata::decode_original(&bytes, &index, id.0, id.1)?;
                ensure!(tile.native_paint.is_some(), "missing street survey");
                if let Some(survey) = Survey::decode(&bytes)? {
                    ensure!(survey.fit.bounds == tile.r#box, "terrain survey bounds");
                }
                let parking = tile.prepare_parking_inputs(index.clone(), &bytes)?;
                if tile.sections.iter().any(|s| s.bays.is_some()) {
                    let sound = crate::sound_surface::SoundTile::decode(&bytes)?;
                    ensure!(sound.areas.get("parking") == tile.areas.get("parking"), "parking footing mismatch");
                    let lots = parking.inputs().effective_lots().map(|lot| lot.rings);
                    ensure!(lots.eq(tile.areas["parking"].iter()), "technical parking mismatch");
                }
                if parking.inputs().passages.as_ref().is_some_and(|p| !p.is_empty()) {
                    let bank = fs::read(dir.join(format!("{key}.passages.json.gz")))?;
                    Prepared::decode(&bank, &index, id)?;
                }
                Ok(())
            };
            check().with_context(|| format!("survey tile {key}"))?;
        }
        Ok(())
    }

    #[test]
    fn cut_and_landing_retain_distinct_sides() -> Result<()> {
        let fit: Fit = serde_json::from_str(
            r#"{
            "box":[0,0,50,50],
            "boxes":[{"x":10,"y":12,"dx":1,"dy":0,"half":3,"length":20,
            "profile":[185,187],"top":193,"before":4,"after":4,"level":-1}],
            "landings":[{"x":20,"y":26,"dx":1,"dy":0,"half":4,"z":188,"length":10,"grade":0.1}],
            "abutments":[[12,12,30,30]]
        }"#,
        )?;
        let q = Query {
            x: 20.,
            y: 12.,
            reference: 180.,
            bounds: fit.bounds,
            side: None,
        };
        assert!(fit.in_box_pass(10.,9.,-1));
        assert!(fit.in_box_pass(30.,15.,-1));
        assert!(!fit.in_box_pass(30.01,12.,-1));
        assert!(!fit.in_box_pass(20.,12.,-2));
        let at = |q| fit.approaches.at(q, 5., Some(4), &|_| 5.);
        assert_eq!(at(q), 6.);
        assert_eq!(at(Query { side: Some(4), ..q }), 13.);
        assert_eq!(at(Query { side: Some(1), ..q }), 5.);
        assert_eq!(at(Query { y: 26., ..q }), 8.);
        Ok(())
    }
}
