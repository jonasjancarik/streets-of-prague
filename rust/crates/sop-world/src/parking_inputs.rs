//! Cold source parking fields, not ready parking placements. Actual land/post/
//! bus-stop inputs and the complete parking recipe are still required.
use crate::{MapIndex, TileMetadata, asset_hash, bounded::Polygon, streaming::TileId};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::sync::{Arc, Weak};
pub mod context;
mod pristine;
pub mod clearance;
pub mod demand;
pub mod offers;
pub mod pavement;
pub mod placement;
pub mod random;
pub mod stops;
pub mod neighbors;
pub mod obstacles;
pub mod producer;

#[derive(Debug, Deserialize)]
pub struct Lot {
    pub o: Option<String>,
    pub rings: Polygon,
    pub i: Option<f64>,
}
#[derive(Debug, Deserialize)]
pub struct Section {
    pub code: String,
    pub category: String,
    pub spaces: f64,
    #[serde(rename = "occDay")]
    pub occ_day: Option<f64>,
    #[serde(rename = "occNight")]
    pub occ_night: Option<f64>,
    pub share: Option<f64>,
    pub polys: Vec<Polygon>,
    pub bays: Option<Vec<Polygon>>,
}
#[derive(Debug, Deserialize)]
pub struct Drive {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub g: Option<f64>,
}
#[derive(Debug, Deserialize)]
pub struct Rail {
    pub kind: Option<String>,
    pub pts: Vec<[f64; 2]>,
}
#[derive(Debug, Deserialize)]
pub struct Passage {
    pub w: f64,
    pub pts: Vec<[f64; 2]>,
}
/// Only the Source fallback consumed by parking; unrelated area families stay
/// with their existing World owner.
#[derive(Debug, Default, Deserialize)]
pub struct Areas {
    pub parking: Option<Vec<Polygon>>,
}
/// Original demand inputs, before landmark masks replace collision buildings.
#[derive(Debug, Deserialize)]
pub struct Building {
    pub id: Option<String>,
    pub rings: Polygon,
    pub kind: String,
    pub h: f64,
    #[serde(default)]
    pub minh: f64,
}
/// Borrowed Source lot, including the legacy areas.parking fallback. No copy,
/// synthetic orientation, or allocation is needed to choose the effective list.
#[derive(Clone, Copy, Debug)]
pub struct LotRecipe<'a> {
    pub orientation: Option<&'a str>,
    pub rings: &'a Polygon,
    pub inner: Option<f64>,
}
#[derive(Debug, Deserialize)]
pub struct Inputs {
    i: i32,
    j: i32,
    r#box: [f64; 4],
    /// None means source fallback to areas.parking; Some(empty) disables it.
    pub lots: Option<Vec<Lot>>,
    #[serde(rename="technicalLots")]
    technical_lots: Option<Vec<Lot>>,
    #[serde(default)]
    pub areas: Areas,
    #[serde(default)]
    pub buildings: Vec<Building>,
    pub sections: Option<Vec<Section>>,
    pub drives: Option<Vec<Drive>>,
    /// Source parkCarsSteps requires rails, even if the actual array is empty.
    pub rails: Vec<Rail>,
    pub passages: Option<Vec<Passage>>,
}
impl Inputs {
    pub fn detailed_at(&self,[x,y]:[f64;2])->bool{
        self.sections.iter().flatten().any(|s|s.bays.is_some() && s.polys.iter().any(|p|crate::bounded::in_polygon(p,x,y)))
    }
    pub fn surveyed(&self,[x,y]:[f64;2])->bool{
        self.sections.iter().flatten().flat_map(|s|s.bays.iter().flatten()).any(|p|crate::bounded::in_polygon(p,x,y))
    }
    pub fn allows(&self,point:[f64;2])->bool{
        !self.detailed_at(point) || self.surveyed(point)
    }
    /// Source parking.ts: lots ?? areas.parking.map(rings => ({rings, o:null})).
    /// An explicitly empty lots array therefore disables the fallback.
    pub fn effective_lots(&self) -> impl Iterator<Item = LotRecipe<'_>> {
        self.lots
            .iter()
            .flatten()
            .map(|lot| LotRecipe {
                orientation: lot.o.as_deref(),
                rings: &lot.rings,
                inner: lot.i,
            })
            .chain(
                self.areas
                    .parking
                    .iter()
                    .flatten()
                    .filter(|_| self.lots.is_none())
                    .map(|rings| LotRecipe {
                        orientation: None,
                        rings,
                        inner: None,
                    }),
            )
    }
    /// Source TileWorld.parkingBuildings excludes only structures raised >=3m.
    pub fn demand_buildings(&self) -> impl Iterator<Item = &Building> + Clone {
        self.buildings.iter().filter(|b| b.minh < 3.)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Land,
    Posts,
    NoParking,
    NeighborInputs,
    ShadeReceipt,
}
const MISSING: [Missing; 5] = [
    Missing::Land,
    Missing::Posts,
    Missing::NoParking,
    Missing::NeighborInputs,
    Missing::ShadeReceipt,
];
#[derive(Debug)]
struct Snapshot {
    index: Arc<MapIndex>,
    inputs: Inputs,
    json_sha256: [u8; 32],
    retained_bytes: usize,
}
/// Private immutable owner. No clone API lets payload storage silently outlive
/// the cache's accounted job result; future consumers must retain a charged host.
#[derive(Debug)]
pub struct Receipt(Arc<Snapshot>);
pub struct Lifetime(Weak<Snapshot>);
impl Lifetime {
    pub fn retired(&self) -> bool {
        self.0.strong_count() == 0
    }
}
impl Receipt {
    pub fn inputs(&self) -> &Inputs {
        &self.0.inputs
    }
    pub fn tile(&self) -> TileId {
        TileId(self.0.inputs.i, self.0.inputs.j)
    }
    pub fn bounds(&self) -> [f64; 4] {
        self.0.inputs.r#box
    }
    pub fn json_sha256(&self) -> [u8; 32] {
        self.0.json_sha256
    }
    pub fn same_owner(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn owns_index(&self, index: &Arc<MapIndex>) -> bool {
        Arc::ptr_eq(&self.0.index, index)
    }
    pub fn index(&self) -> &MapIndex {
        &self.0.index
    }
    pub fn lifetime(&self) -> Lifetime {
        Lifetime(Arc::downgrade(&self.0))
    }
    /// Index storage is shared/map-wide, as for the existing World owner.
    pub fn retained_bytes(&self) -> usize {
        self.0.retained_bytes
    }
    /// No API in this cold-input checkpoint can clear a placement gate.
    pub fn missing(&self) -> &'static [Missing] {
        &MISSING
    }
}

// Reuse existing SoundTile cold-JSON limits and GraphLimits record/point/text
// limits. The existing tile-job 16x metadata allowance covers parse staging;
// complete nested capacities are also counted before publishing the receipt.
fn preflight(raw: &[u8]) -> Result<()> {
    ensure!(raw.len() <= 16 * 1024 * 1024, "parking JSON byte limit");
    crate::streaming::checked_bytes([raw
        .len()
        .checked_mul(16)
        .ok_or_else(|| anyhow::anyhow!("parking staging overflow"))?])?;
    let (mut string, mut escape, mut depth, mut containers, mut text) =
        (false, false, 0usize, 0usize, 0usize);
    for &b in raw {
        if string {
            text += 1;
            ensure!(text <= 4096 * 6 + 1, "parking JSON text limit");
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                string = false;
            }
        } else if b == b'"' {
            string = true;
            text = 0;
        } else if b == b'[' || b == b'{' {
            depth += 1;
            containers += 1;
            ensure!(
                depth <= 64 && containers <= 262_144,
                "parking JSON container limit"
            );
        } else if b == b']' || b == b'}' {
            depth = depth.saturating_sub(1);
        }
    }
    Ok(())
}
struct Count {
    records: usize,
    points: usize,
    bytes: usize,
}
impl Count {
    fn add(&mut self, n: usize) -> Result<()> {
        self.bytes = self
            .bytes
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("parking size overflow"))?;
        crate::streaming::checked_bytes([self.bytes])?;
        Ok(())
    }
    fn vec<T>(&mut self, v: &Vec<T>) -> Result<()> {
        self.add(
            v.capacity()
                .checked_mul(std::mem::size_of::<T>())
                .ok_or_else(|| anyhow::anyhow!("parking capacity overflow"))?,
        )
    }
    fn text(&mut self, s: &String) -> Result<()> {
        ensure!(s.len() <= 4096, "parking field text limit");
        self.add(s.capacity())
    }
    fn line(&mut self, p: &Vec<[f64; 2]>) -> Result<()> {
        let limits = sop_core::network::GraphLimits::default();
        self.points = self
            .points
            .checked_add(p.len())
            .ok_or_else(|| anyhow::anyhow!("parking point overflow"))?;
        ensure!(
            p.len() <= limits.edge_points && self.points <= limits.points,
            "parking point limit"
        );
        ensure!(
            p.iter().flatten().all(|n| n.is_finite() && n.abs() <= 1e9),
            "invalid parking point"
        );
        self.vec(p)
    }
    fn poly(&mut self, p: &Polygon) -> Result<()> {
        ensure!(!p.is_empty() && p.len() <= 16384, "parking rings limit");
        self.vec(p)?;
        for r in p {
            self.line(r)?;
        }
        Ok(())
    }
    fn records<T>(&mut self, v: &Vec<T>) -> Result<()> {
        self.records = self
            .records
            .checked_add(v.len())
            .ok_or_else(|| anyhow::anyhow!("parking record overflow"))?;
        ensure!(
            self.records <= sop_core::network::GraphLimits::default().batch_edges,
            "parking record limit"
        );
        self.vec(v)
    }
}
fn validate(inputs: &Inputs) -> Result<usize> {
    let mut c = Count {
        records: 0,
        points: 0,
        bytes: std::mem::size_of::<Snapshot>() + 2 * std::mem::size_of::<usize>(),
    };
    if let Some(lots) = &inputs.lots {
        c.records(lots)?;
        for l in lots {
            if let Some(o) = &l.o {
                c.text(o)?;
            }
            ensure!(l.i.is_none_or(f64::is_finite), "invalid parking lot marker");
            c.poly(&l.rings)?;
        }
    }
    if let Some(parking) = &inputs.areas.parking {
        c.records(parking)?;
        for rings in parking {
            c.poly(rings)?;
        }
    }
    c.records(&inputs.buildings)?;
    for building in &inputs.buildings {
        if let Some(id) = &building.id {
            c.text(id)?;
        }
        c.text(&building.kind)?;
        ensure!(
            [building.h, building.minh].into_iter().all(f64::is_finite),
            "invalid parking demand building height"
        );
        c.poly(&building.rings)?;
    }
    if let Some(sections) = &inputs.sections {
        c.records(sections)?;
        for s in sections {
            c.text(&s.code)?;
            c.text(&s.category)?;
            ensure!(
                [Some(s.spaces), s.occ_day, s.occ_night, s.share]
                    .into_iter()
                    .flatten()
                    .all(f64::is_finite),
                "invalid parking section scalar"
            );
            if let Some(bays)=&s.bays {
                c.vec(bays)?;
                for p in bays { c.poly(p)?; }
            }
            c.vec(&s.polys)?;
            for p in &s.polys {
                c.poly(p)?;
            }
        }
    }
    if let Some(drives) = &inputs.drives {
        c.records(drives)?;
        for d in drives {
            ensure!(
                [Some(d.x), Some(d.y), Some(d.h), d.g]
                    .into_iter()
                    .flatten()
                    .all(f64::is_finite),
                "invalid parking drive"
            );
        }
    }
    c.records(&inputs.rails)?;
    for r in &inputs.rails {
        if let Some(k) = &r.kind {
            c.text(k)?;
        }
        c.line(&r.pts)?;
    }
    if let Some(passages) = &inputs.passages {
        c.records(passages)?;
        for p in passages {
            ensure!(p.w.is_finite(), "invalid parking passage width");
            c.line(&p.pts)?;
        }
    }
    Ok(c.bytes)
}
impl Receipt {
    /// Source parkingEdges/parkingBuildings load the ordered adjacent JSON,
    /// not its geometry or terrain. This authenticated immutable input owner
    /// is independent of whether that neighbor has a playable World yet.
    pub fn prepare_metadata(index: Arc<MapIndex>, tile: TileId, decoded_json: &[u8]) -> Result<Self> {
        preflight(decoded_json)?;
        let mut inputs: Inputs = serde_json::from_slice(decoded_json)?;
        if inputs.sections.iter().flatten().any(|s|s.bays.is_some()) {
            let lots=inputs.technical_lots.take().ok_or_else(||anyhow::anyhow!("surveyed parking needs technicalLots from layers.assemble"))?;
            inputs.lots=Some(lots);
            inputs.areas.parking=None;
        }
        ensure!(inputs.technical_lots.is_none(),"unexpected technical parking geometry");
        ensure!(TileId(inputs.i, inputs.j)==tile && index.contains_tile(tile), "parking metadata canonical tile");
        let bounds=index.tile_bounds(tile).ok_or_else(||anyhow::anyhow!("parking authenticated tile bounds"))?;
        ensure!(inputs.r#box.iter().zip(bounds).all(|(a,b)|a.is_finite()&&(*a-b).abs()<0.02), "parking map revision/bounds mismatch");
        let retained_bytes=validate(&inputs)?;
        crate::streaming::checked_bytes([decoded_json.len()*16,retained_bytes])?;
        Ok(Self(Arc::new(Snapshot{index,inputs,json_sha256:asset_hash::sha256(decoded_json),retained_bytes})))
    }
}
impl TileMetadata {
    /// Decode from this cold job's original validated JSON. Geometry APIs and
    /// legacy tiles remain unchanged; callers record a separate parking error.
    pub fn prepare_parking_inputs(&self,index:Arc<MapIndex>,decoded_json:&[u8])->Result<Receipt>{
        let receipt=Receipt::prepare_metadata(index,TileId(self.i,self.j),decoded_json)?;
        ensure!(receipt.bounds()==self.r#box,"parking tile identity mismatch");
        Ok(receipt)
    }
}
