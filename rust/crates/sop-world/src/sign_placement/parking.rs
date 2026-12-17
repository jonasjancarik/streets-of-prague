//! Source paid-parking signs and immutable effective tile inputs. Authoritative
//! owners are non-Clone; snapshots/candidates retain exact private identities.
use super::{Budget, Catalogue, DirectionSign, Error, Limits, Point, raw::Asset};
use sop_core::network::{DriveBatch, DriveGraph, Point as Point2};
use std::{mem::size_of, sync::Arc};
mod placement;
#[derive(Clone, Copy)]
pub struct ParkingLimits {
    pub shared: Limits,
    pub edges: usize,
    pub vertices: usize,
    pub sections: usize,
    pub polygons: usize,
    pub rings: usize,
    pub steps: usize,
    pub requests: usize,
}
impl Default for ParkingLimits {
    fn default() -> Self {
        Self {
            shared: Limits::default(),
            edges: 65536,
            vertices: 131072,
            sections: 16384,
            polygons: 4096,
            rings: 16384,
            steps: 4_000_000,
            requests: 131072,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParkingError {
    Data(Error),
    ForeignGraph,
}
impl From<Error> for ParkingError {
    fn from(e: Error) -> Self {
        Self::Data(e)
    }
}
type Result<T> = std::result::Result<T, ParkingError>;
#[derive(Debug, serde::Deserialize)]
pub struct Section {
    pub code: String,
    pub category: String,
    pub polys: Vec<Vec<Vec<Point2>>>,
    pub bays: Option<Vec<Vec<Vec<Point2>>>>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Flags {
    pub no_signs: bool,
    pub no_parking_signs: bool,
}
impl Flags {
    pub fn from_search(search: &str) -> Self {
        Self {
            no_signs: search.contains("nosigns"),
            no_parking_signs: search.contains("noparkingsigns"),
        }
    }
}
struct CatalogueVersion {
    owner: Arc<()>,
    asset: Arc<Asset>,
    catalogue: Catalogue,
    revision: u64,
}
#[derive(Clone)]
pub struct CatalogueSnapshot(Arc<CatalogueVersion>);
impl CatalogueSnapshot {
    pub fn catalogue(&self) -> &Catalogue {
        &self.0.catalogue
    }
    pub fn revision(&self) -> u64 {
        self.0.revision
    }
    pub(super) fn shares_owner(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.owner, &other.0.owner) && Arc::ptr_eq(&self.0.asset, &other.0.asset)
    }
    pub(super) fn same_version(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
pub struct CatalogueOwner {
    owner: Arc<()>,
    current: CatalogueSnapshot,
}
struct InputsVersion {
    owner: Arc<()>,
    batch: Arc<DriveBatch>,
    sections: Vec<Section>,
    crossings: Vec<Vec<Point2>>,
    box_: [f64; 4],
    revision: u64,
    retained: usize,
    counts: InputCounts,
}
struct InputCounts {
    edges: usize,
    vertices: usize,
    sections: usize,
    polygons: usize,
    rings: usize,
    text: usize,
}
impl InputCounts {
    fn check(&self, l: ParkingLimits) -> Result<()> {
        if self.edges > l.edges
            || self.vertices > l.vertices
            || self.sections > l.sections
            || self.polygons > l.polygons
            || self.rings > l.rings
            || self.text > l.shared.text
        {
            Err(Error::Limit.into())
        } else {
            Ok(())
        }
    }
}
#[derive(Clone)]
pub struct InputSnapshot(Arc<InputsVersion>);
impl InputSnapshot {
    pub(super) fn same_version(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn revision(&self) -> u64 {
        self.0.revision
    }
    pub fn batch(&self) -> &Arc<DriveBatch> {
        &self.0.batch
    }
    pub fn box_(&self) -> [f64; 4] {
        self.0.box_
    }
}
#[must_use = "Retire input owners explicitly; release the retrieved batch through its owning graph"]
pub struct TileInputs {
    owner: Arc<()>,
    current: InputSnapshot,
}
#[derive(Debug)]
pub struct IndexRequest {
    pub name: String,
    pub index: Option<u32>,
}
pub struct TileOutput {
    points: Option<Vec<Point>>,
    directions: Option<Vec<DirectionSign>>,
    requests: Vec<IndexRequest>,
    pub work: u64,
    pub charged_bytes: usize,
    pub steps: usize,
}
impl TileOutput {
    pub fn points(&self) -> Option<&[Point]> {
        self.points.as_deref()
    }
    pub fn directions(&self) -> Option<&[DirectionSign]> {
        self.directions.as_deref()
    }
    pub fn requests(&self) -> &[IndexRequest] {
        &self.requests
    }
}
pub struct Candidate {
    base: CatalogueSnapshot,
    inputs: InputSnapshot,
    next: CatalogueSnapshot,
    output: TileOutput,
}
impl Candidate {
    pub fn catalogue(&self) -> &Catalogue {
        self.next.catalogue()
    }
    pub fn output(&self) -> &TileOutput {
        &self.output
    }
}
pub struct Committed {
    catalogue: CatalogueSnapshot,
    inputs: InputSnapshot,
    output: TileOutput,
}
impl Committed {
    pub fn catalogue(&self) -> &CatalogueSnapshot {
        &self.catalogue
    }
    pub fn inputs(&self) -> &InputSnapshot {
        &self.inputs
    }
    pub fn output(&self) -> &TileOutput {
        &self.output
    }
    pub(super) fn retained_bytes_bound(&self) -> usize {
        self.output.charged_bytes
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    ForeignCatalogue,
    ForeignAsset,
    ForeignInput,
    StaleCatalogue,
    StaleInput,
}
pub struct CommitRefusal {
    pub kind: RefusalKind,
    pub candidate: Candidate,
}
impl std::fmt::Debug for CommitRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommitRefusal")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}
fn budget(l: ParkingLimits) -> Result<Budget<'static>> {
    let m = ParkingLimits::default();
    if l.edges > m.edges
        || l.vertices > m.vertices
        || l.sections > m.sections
        || l.polygons > m.polygons
        || l.rings > m.rings
        || l.steps > m.steps
        || l.requests > m.requests
    {
        return Err(Error::Limit.into());
    }
    Ok(Budget::new(l.shared)?)
}
fn arc_bytes<T>() -> usize {
    size_of::<T>() + 2 * size_of::<usize>()
}
fn copy_text(s: &str, b: &mut Budget) -> Result<String> {
    b.take(s.len() + 1)?;
    if !super::text_valid(s) {
        return Err(Error::Invalid.into());
    }
    b.bytes(s.len())?;
    b.text = b.text.checked_add(s.len()).ok_or(Error::Limit)?;
    if b.text > b.limits.text {
        return Err(Error::Limit.into());
    }
    let mut out = String::new();
    out.try_reserve_exact(s.len())
        .map_err(|_| Error::Allocation)?;
    out.push_str(s);
    Ok(out)
}
fn copy_catalogue(c: &Catalogue, b: &mut Budget) -> Result<Catalogue> {
    if c.names().len() > b.limits.names {
        return Err(Error::Limit.into());
    }
    b.take(c.names().len())?;
    let mut names = b.reserve(c.names().len())?;
    for name in c.names() {
        names.push(copy_text(name, b)?);
    }
    Ok(Catalogue {
        names,
        cols: c.cols(),
        limits: b.limits,
    })
}
impl CatalogueOwner {
    pub(crate) fn retained_capacity_bytes(names:usize,text:usize)->usize{size_of::<CatalogueVersion>()+2*size_of::<usize>()+names*size_of::<String>()+text+size_of::<()> ()+2*size_of::<usize>()}

    pub fn new(asset: Arc<Asset>, limits: ParkingLimits) -> Result<Self> {
        let mut b = budget(limits)?;
        b.bytes(
            asset.retained_bytes_bound() + arc_bytes::<()>() + arc_bytes::<CatalogueVersion>(),
        )?;
        let catalogue = copy_catalogue(asset.catalogue(), &mut b)?;
        let owner = Arc::new(());
        let current = CatalogueSnapshot(Arc::new(CatalogueVersion {
            owner: owner.clone(),
            asset,
            catalogue,
            revision: 0,
        }));
        Ok(Self { owner, current })
    }
    pub fn snapshot(&self) -> CatalogueSnapshot {
        self.current.clone()
    }
    // Preserve the complete candidate/leases on refusal without allocating in
    // this cold serial commit operation.
    #[allow(clippy::result_large_err)]
    pub fn commit(
        &mut self,
        inputs: &TileInputs,
        candidate: Candidate,
    ) -> std::result::Result<Committed, CommitRefusal> {
        let kind = if !Arc::ptr_eq(&self.owner, &candidate.base.0.owner) {
            Some(RefusalKind::ForeignCatalogue)
        } else if !Arc::ptr_eq(&self.current.0.asset, &candidate.base.0.asset) {
            Some(RefusalKind::ForeignAsset)
        } else if !Arc::ptr_eq(&inputs.owner, &candidate.inputs.0.owner) {
            Some(RefusalKind::ForeignInput)
        } else if !Arc::ptr_eq(&self.current.0, &candidate.base.0) {
            Some(RefusalKind::StaleCatalogue)
        } else if !Arc::ptr_eq(&inputs.current.0, &candidate.inputs.0) {
            Some(RefusalKind::StaleInput)
        } else {
            None
        };
        if let Some(kind) = kind {
            return Err(CommitRefusal { kind, candidate });
        }
        self.current = candidate.next;
        Ok(Committed {
            catalogue: self.current.clone(),
            inputs: candidate.inputs,
            output: candidate.output,
        })
    }
}
fn valid(n: f64) -> bool {
    n.is_finite() && n.abs() <= 1e6
}
fn inspect_inputs(
    g: &DriveGraph,
    batch: &Arc<DriveBatch>,
    sections: &Vec<Section>,
    crossings: &Vec<Vec<Point2>>,
    box_: [f64; 4],
    limits: ParkingLimits,
    b: &mut Budget,
) -> Result<(usize, InputCounts)> {
    if !g.owns_batch(batch) {
        return Err(ParkingError::ForeignGraph);
    }
    if batch.edges().len() > limits.edges || sections.len() > limits.sections {
        return Err(Error::Limit.into());
    }
    if !box_.into_iter().all(valid) || box_[2] <= box_[0] || box_[3] <= box_[1] {
        return Err(Error::Invalid.into());
    }
    let before = b.bytes;
    b.take(batch.edges().len())?;
    b.bytes(1024 + batch.retained_bytes_bound().map_err(|_| Error::Limit)?)?;
    let mut vertices = 0usize;
    let mut text = 0usize;
    for e in batch.edges() {
        text = text.checked_add(e.raw().hw.len()).ok_or(Error::Limit)?;
        if text > limits.shared.text {
            return Err(Error::Limit.into());
        }
        b.take(1 + e.raw().pts.len())?;
        if e.raw().pts.iter().flatten().any(|n| !valid(*n)) || !valid(e.raw().width) {
            return Err(Error::Invalid.into());
        }
        vertices = vertices
            .checked_add(e.raw().pts.len() + e.path().pts().len())
            .ok_or(Error::Limit)?;
        if vertices > limits.vertices {
            return Err(Error::Limit.into());
        }
    }
    b.bytes(
        sections.capacity() * size_of::<Section>()
            + crossings.capacity() * size_of::<Vec<Point2>>(),
    )?;
    let (mut polys, mut rings) = (0usize, 0usize);
    for section in sections {
        text = text
            .checked_add(section.code.len())
            .and_then(|n| n.checked_add(section.category.len()))
            .ok_or(Error::Limit)?;
        if text > limits.shared.text {
            return Err(Error::Limit.into());
        }
        b.take(1 + section.code.len() + section.category.len())?;
        if !super::text_valid(&section.code) || !super::text_valid(&section.category) {
            return Err(Error::Invalid.into());
        }
        b.bytes(
            section.code.capacity()
                + section.category.capacity()
                + (section.polys.capacity()+section.bays.as_ref().map_or(0,Vec::capacity)) * size_of::<Vec<Vec<Point2>>>(),
        )?;
        polys = polys.checked_add(section.polys.len()+section.bays.as_ref().map_or(0,Vec::len)).ok_or(Error::Limit)?;
        if polys > limits.polygons {
            return Err(Error::Limit.into());
        }
        for poly in section.polys.iter().chain(section.bays.iter().flatten()) {
            b.take(1)?;
            if poly.is_empty() {
                return Err(Error::Invalid.into());
            }
            rings = rings.checked_add(poly.len()).ok_or(Error::Limit)?;
            if rings > limits.rings {
                return Err(Error::Limit.into());
            }
            b.bytes(poly.capacity() * size_of::<Vec<Point2>>())?;
            for ring in poly {
                vertices = vertices.checked_add(ring.len()).ok_or(Error::Limit)?;
                if vertices > limits.vertices {
                    return Err(Error::Limit.into());
                }
                b.bytes(ring.capacity() * size_of::<Point2>())?;
                b.take(ring.len())?;
                if ring.iter().flatten().any(|n| !valid(*n)) {
                    return Err(Error::Invalid.into());
                }
            }
        }
    }
    for line in crossings {
        b.take(1 + line.len())?;
        vertices = vertices.checked_add(line.len()).ok_or(Error::Limit)?;
        if vertices > limits.vertices {
            return Err(Error::Limit.into());
        }
        b.bytes(line.capacity() * size_of::<Point2>())?;
        if line.iter().flatten().any(|n| !valid(*n)) {
            return Err(Error::Invalid.into());
        }
    }
    Ok((
        b.bytes - before,
        InputCounts {
            edges: batch.edges().len(),
            vertices,
            sections: sections.len(),
            polygons: polys,
            rings,
            text,
        },
    ))
}
fn inputs_version(
    (owner, revision): (Arc<()>, u64),
    g: &DriveGraph,
    batch: &Arc<DriveBatch>,
    sections: Vec<Section>,
    crossings: Vec<Vec<Point2>>,
    box_: [f64; 4],
    limits: ParkingLimits,
) -> Result<InputSnapshot> {
    let mut b = budget(limits)?;
    b.bytes(arc_bytes::<InputsVersion>() + arc_bytes::<()>())?;
    let (visible, counts) = inspect_inputs(g, batch, &sections, &crossings, box_, limits, &mut b)?;
    Ok(InputSnapshot(Arc::new(InputsVersion {
        owner,
        batch: batch.clone(),
        sections,
        crossings,
        box_,
        revision,
        retained: visible + arc_bytes::<InputsVersion>() + arc_bytes::<()>(),
        counts,
    })))
}
impl TileInputs {
    /// Borrow the registry's Arc: failed admission never consumes its only batch
    /// receipt. The registry retains responsibility for graph.release.
    pub fn new(
        g: &DriveGraph,
        batch: &Arc<DriveBatch>,
        sections: Vec<Section>,
        crossings: Vec<Vec<Point2>>,
        box_: [f64; 4],
        limits: ParkingLimits,
    ) -> Result<Self> {
        let mut preflight = budget(limits)?;
        preflight.bytes(arc_bytes::<()>())?;
        let owner = Arc::new(());
        let current = inputs_version(
            (owner.clone(), 0),
            g,
            batch,
            sections,
            crossings,
            box_,
            limits,
        )?;
        Ok(Self { owner, current })
    }
    pub fn snapshot(&self) -> InputSnapshot {
        self.current.clone()
    }
    /// Return the old batch even while old snapshots/candidates retain it.
    #[must_use = "Retain/release the old graph batch after outstanding snapshots are cancelled"]
    pub fn replace(
        &mut self,
        g: &DriveGraph,
        batch: &Arc<DriveBatch>,
        sections: Vec<Section>,
        crossings: Vec<Vec<Point2>>,
        box_: [f64; 4],
        limits: ParkingLimits,
    ) -> Result<Arc<DriveBatch>> {
        let next = self.current.0.revision.checked_add(1).ok_or(Error::Limit)?;
        let current = inputs_version(
            (self.owner.clone(), next),
            g,
            batch,
            sections,
            crossings,
            box_,
            limits,
        )?;
        let old = self.current.0.batch.clone();
        self.current = current;
        Ok(old)
    }
    /// Cancel/drop snapshots and candidates, then try_unwrap this Arc and call
    /// the owning DriveGraph::release. Drop alone does not release source refs.
    #[must_use = "Release the batch through its graph after all snapshot Arcs are dropped"]
    pub fn retire(self) -> Arc<DriveBatch> {
        self.current.0.batch.clone()
    }
}
pub fn prepare_tile(
    catalogue: &CatalogueSnapshot,
    inputs: &InputSnapshot,
    flags: Flags,
    limits: ParkingLimits,
) -> Result<Candidate> {
    prepare_with_islands(catalogue,inputs,flags,limits,&[])
}
pub(crate) fn prepare_with_islands(catalogue:&CatalogueSnapshot,inputs:&InputSnapshot,flags:Flags,limits:ParkingLimits,islands:&[[f64;3]])->Result<Candidate>{
    let mut b = budget(limits)?;
    inputs.0.counts.check(limits)?;
    b.text = inputs.0.counts.text;
    b.bytes(
        catalogue.0.asset.retained_bytes_bound()
            + catalogue.catalogue().retained_bytes()
            + inputs.0.retained
            + 2 * arc_bytes::<CatalogueVersion>()
            + arc_bytes::<()>()
            + size_of::<Candidate>(),
    )?;
    let revision = catalogue.0.revision.checked_add(1).ok_or(Error::Limit)?;
    let mut next = copy_catalogue(catalogue.catalogue(), &mut b)?;
    let (output, steps) = placement::prepare(
        &catalogue.0.asset,
        &inputs.0,
        &mut next,
        islands,
        flags,
        limits,
        &mut b,
    )?;
    let next = CatalogueSnapshot(Arc::new(CatalogueVersion {
        owner: catalogue.0.owner.clone(),
        asset: catalogue.0.asset.clone(),
        catalogue: next,
        revision,
    }));
    let output = TileOutput {
        points: output.0,
        directions: output.1,
        requests: output.2,
        work: b.work,
        charged_bytes: b.bytes,
        steps,
    };
    Ok(Candidate {
        base: catalogue.clone(),
        inputs: inputs.clone(),
        next,
        output,
    })
}
