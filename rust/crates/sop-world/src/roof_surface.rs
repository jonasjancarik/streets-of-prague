//! Source roofSurface.ts lookup over the same Float32 world positions as rendering.
//! Prepared off-thread; queries allocate nothing and own no resident tile references.
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
const CELL: f64 = 12.;
const MAX_REFERENCES: usize = 256 * 1024;
#[derive(Default)]
pub struct RoofSurface {
    triangles: Vec<[[f32; 3]; 3]>,
    bins: BTreeMap<i64, Vec<u32>>,
}
fn cell(x: f64) -> i64 {
    (x / CELL).floor() as i64
}
fn key(u: i64, v: i64) -> i64 {
    // Retain source numeric-key semantics, including its deliberate aliasing.
    u * 65536 + v
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,serde::Serialize)]
#[serde(rename_all="snake_case")]
pub enum SourceRoofReadiness{Ready,MissingInputs,MissingOsm,MissingIpr,MissingLandmark,MissingShelter}
impl SourceRoofReadiness{pub const fn is_ready(self)->bool{matches!(self,Self::Ready)}}
impl RoofSurface {
    /// Full original triangles, temporary Float32 expansion and conservative
    /// bounded bin ownership for one immutable authored landmark primitive.
    pub(crate) fn landmark_preparation_bound(triangles:usize)->Result<usize>{
        triangles.checked_mul(36).and_then(|n|triangles.max(4).checked_mul(72).and_then(|t|n.checked_add(t))).and_then(|n|n.checked_add(MAX_REFERENCES*132+1024)).context("landmark roof preparation overflow")
    }
    /// Old roof lookup, new lookup and its position staging coexist until the
    /// verified replacement is complete. The caller charges this before work.
    pub(crate) fn passage_preparation_bound(p:&crate::passages::Prepared)->Result<usize>{
        let triangles=p.ipr_triangles.checked_sub(p.edits.len()).and_then(|n|n.checked_add(p.edits.iter().map(|e|e.vertices.len()/3).sum())).context("passage roof triangle overflow")?;
        triangles.checked_mul(72).and_then(|n|n.checked_add(MAX_REFERENCES*132)).context("passage roof preparation overflow")
    }
    /// Same validated f64 original-parent cuts as render and rigid capture.
    /// Do not keep raw, now-hidden roof faces as standing-volume obstacles.
    pub(crate) fn ipr_passages(bytes:&[u8],p:&crate::passages::Prepared)->Result<Self>{
        Self::ipr_passages_filtered(bytes,p,&[])
    }
    pub(crate) fn ipr_passages_filtered(bytes:&[u8],p:&crate::passages::Prepared,excluded:&[u32])->Result<Self>{
        let n=p.ipr_triangles;let colors=(8+n*18+3)&!3;let legacy=colors+n*3;
        ensure!(bytes.len()==legacy||bytes.len()==legacy+n,"actual passage roof IPR payload");
        let material=(bytes.len()>legacy).then(||&bytes[legacy..]);
        let count=n-p.edits.len()+p.edits.iter().map(|e|e.vertices.len()/3).sum::<usize>();
        ensure!(count.checked_mul(36).is_some_and(|b|b<=crate::MAX_ASSET_BYTES),"passage roof position budget");
        let mut positions=Vec::new();positions.try_reserve_exact(count*3)?;
        for parent in 0..n{
            if excluded.binary_search(&(parent as u32)).is_ok(){continue;}
            if material.is_some_and(|m|matches!(m[parent]&15,10|11)){continue;}
            let points=std::array::from_fn(|v|{let at=8+parent*18+v*6;let word=|i|f64::from(i16::from_le_bytes([bytes[at+i],bytes[at+i+1]]))/100.;[p.r#box[0]+word(0),p.r#box[1]+word(4),word(2)]});
            p.cut(parent as u32,points,|tri|{positions.extend(tri.map(|v|[v[0]as f32,v[2]as f32,-v[1]as f32]));Ok(())})?;
        }
        Self::new(&positions)
    }
    /// The source excludes material 10 roof windows and 11 chimneys from support.
    /// This covers raw IPR faces; generated facade/roof details and landmarks are
    /// added by their future builders, rather than treating earth as a roof.
    pub fn ipr(mesh: &crate::Mesh, bytes: &[u8]) -> Result<Self> {
        Self::ipr_filtered(mesh,bytes,&[])
    }
    pub fn ipr_filtered(mesh:&crate::Mesh,bytes:&[u8],excluded:&[u32])->Result<Self>{
        let triangles = mesh.vertices.len() / 3;
        ensure!(
            mesh.vertices.len().is_multiple_of(3)
                && mesh.vertices.len() <= crate::MAX_ASSET_BYTES / 12,
            "roof position budget exceeded"
        );
        let colors = (8 + triangles * 18 + 3) & !3;
        let legacy = colors + triangles * 3;
        ensure!(
            bytes.len() == legacy || bytes.len() == legacy + triangles,
            "invalid IPR support payload"
        );
        let material = (bytes.len() > legacy).then(|| &bytes[legacy..]);
        let positions: Vec<_> = mesh
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| excluded.binary_search(&(*i as u32)).is_err()&&material.is_none_or(|m| !matches!(m[*i] & 15, 10 | 11)))
            .flat_map(|(_, tri)| tri.iter().map(|v| v.position))
            .collect();
        Self::new(&positions)
    }
    pub(crate) fn append_osm(&self,source:&crate::osm_buildings::Prepared,available:usize)->Result<Self>{
        self.append_vertices(&source.vertices,available)
    }
    pub(crate) fn append_vertices(&self,vertices:&[crate::Vertex],available:usize)->Result<Self>{
        let n=self.triangles.len().checked_mul(3).and_then(|n|n.checked_add(vertices.len())).context("OSM roof output count")?;
        let bound=Self::landmark_preparation_bound(n/3)?;
        ensure!(bound<=available,"OSM old/new roof table prepayment");
        let mut positions=Vec::new();positions.try_reserve_exact(n)?;
        positions.extend(self.triangles.iter().flatten().copied());
        // Source OSM arrays have no parts.extras cutoff: their actual roof equipment
        // and skylights participate in roofLookup as well as the primary roof.
        positions.extend(vertices.iter().map(|v|v.position));
        Self::new(&positions)
    }
    pub fn new(positions: &[[f32; 3]]) -> Result<Self> {
        ensure!(
            positions.len().is_multiple_of(3),
            "incomplete roof triangles"
        );
        ensure!(
            std::mem::size_of_val(positions) <= crate::MAX_ASSET_BYTES,
            "roof position budget exceeded"
        );
        ensure!(
            positions
                .iter()
                .flatten()
                .all(|p| p.is_finite() && p.abs() <= 1e9),
            "invalid roof world position"
        );
        let mut this = Self::default();
        let mut references = 0usize;
        for tri in positions.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|p| [p[0] as f64, -(p[2] as f64)]);
            if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) <= 1e-7 {
                continue;
            }
            let lo = [
                cell(a[0].min(b[0]).min(c[0])),
                cell(a[1].min(b[1]).min(c[1])),
            ];
            let hi = [
                cell(a[0].max(b[0]).max(c[0])),
                cell(a[1].max(b[1]).max(c[1])),
            ];
            let n = ((hi[0] - lo[0] + 1) as usize).checked_mul((hi[1] - lo[1] + 1) as usize);
            references = references.saturating_add(n.unwrap_or(usize::MAX));
            ensure!(
                references <= MAX_REFERENCES,
                "roof bin reference budget exceeded"
            );
            let id = this.triangles.len() as u32;
            this.triangles.push(*tri);
            for u in lo[0]..=hi[0] {
                for v in lo[1]..=hi[1] {
                    this.bins.entry(key(u, v)).or_default().push(id);
                }
            }
        }
        Ok(this)
    }
    /// Lossless owning copy for a consuming ready roof projection. The caller
    /// reserves the full overlap before this allocation; no geometry is rebuilt.
    pub(crate) fn projection_copy_bound(&self)->Result<usize>{self.retained_bytes().checked_mul(2).and_then(|n|n.checked_add(1024)).context("roof projection copy bound")}
    pub(crate) fn projection_copy(&self,available:usize)->Result<Self>{
        ensure!(self.projection_copy_bound()?<=available,"roof projection copy overlap");
        let mut triangles=Vec::new();triangles.try_reserve_exact(self.triangles.len())?;triangles.extend_from_slice(&self.triangles);
        let mut bins=BTreeMap::new();for(k,v)in &self.bins{let mut rows=Vec::new();rows.try_reserve_exact(v.len())?;rows.extend_from_slice(v);bins.insert(*k,rows);}
        let out=Self{triangles,bins};ensure!(out.retained_bytes()<=available,"roof projection actual copy bytes");Ok(out)
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        if !x.is_finite() || !y.is_finite() || x.abs() > 1e9 || y.abs() > 1e9 {
            return f64::NEG_INFINITY;
        }
        let Some(bin) = self.bins.get(&key(cell(x), cell(y))) else {
            return f64::NEG_INFINITY;
        };
        let mut h = f64::NEG_INFINITY;
        for &i in bin {
            let p = self.triangles[i as usize].map(|v| v.map(f64::from));
            let dx = x - p[0][0];
            let dy = y + p[0][2];
            let ux = p[1][0] - p[0][0];
            let uy = p[0][2] - p[1][2];
            let vx = p[2][0] - p[0][0];
            let vy = p[0][2] - p[2][2];
            let det = ux * vy - uy * vx;
            if det.abs() < 1e-7 {
                continue;
            }
            let u = (dx * vy - dy * vx) / det;
            let v = (ux * dy - uy * dx) / det;
            if u >= 0. && v >= 0. && u + v <= 1. {
                h = h.max(p[0][1] + u * (p[1][1] - p[0][1]) + v * (p[2][1] - p[0][1]));
            }
        }
        h
    }
    /// Conservative tree-node allowance plus actual retained vector capacities.
    pub fn retained_bytes(&self) -> usize {
        self.triangles.capacity() * std::mem::size_of::<[[f32; 3]; 3]>()
            + self.bins.len() * 128
            + self.bins.values().map(|v| v.capacity() * 4).sum::<usize>()
    }
}
