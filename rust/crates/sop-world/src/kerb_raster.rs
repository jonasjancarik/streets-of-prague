//! Exact kerbDrop.ts raster recipe over complete source inputs. Native effective
//! data selection, stream readiness and enabling the layer remain host-owned.
use crate::{
    bounded::Polygon,
    canvas_lines::{self, Draw, Paint},
    kerb_height::{self, Fade, Raster},
};
use std::mem::size_of;

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub box_: [f64; 4],
    pub low: &'a [Polygon],
    pub joins: &'a [Polygon],
}
/// Exact tiles.ts worker group order. areas_parking is the actual parking field
/// preserved by withPatches, never roads.parking. Borrowed structure slices keep
/// source order without copying or rebuilding polygon geometry.
pub struct Recipe<'a> {
    pub box_: [f64; 4],
    pub road: &'a [Polygon],
    pub sett: &'a [Polygon],
    pub areas_parking: &'a [Polygon],
    pub trambed: &'a [Polygon],
    pub structures: &'a [&'a [Polygon]],
    pub road_bridge: &'a [Polygon],
    pub area_bridge: &'a [Polygon],
}
#[derive(Clone, Copy)]
pub struct Limits {
    pub dimension: usize,
    pub cells: usize,
    pub polygons: usize,
    pub contours: usize,
    pub vertices: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            dimension: 4096,
            cells: 16 * 1024 * 1024,
            polygons: 4096,
            contours: 16384,
            vertices: 131072,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Unready,
    Canvas(canvas_lines::Error),
    Raster(kerb_height::PrepareError),
}
pub struct Prepared {
    pub raster: Raster,
    pub work: u64,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() - size_of::<Raster>() + self.raster.retained_bytes()
    }
}
struct Budget {
    limits: Limits,
    bytes: usize,
    work: u64,
}
impl Budget {
    fn new(limits: Limits) -> Result<Self, Error> {
        let m = Limits::default();
        if limits.dimension > m.dimension
            || limits.cells > m.cells
            || limits.polygons > m.polygons
            || limits.contours > m.contours
            || limits.vertices > m.vertices
            || limits.bytes > m.bytes
            || limits.work > m.work
        {
            return Err(Error::Limit);
        }
        let mut b = Self {
            limits,
            bytes: 0,
            work: 0,
        };
        // Fixed live view/frame/Vec metadata; nested capacities and image/kernel
        // allocations are charged separately, including earlier retained stages.
        b.add_bytes(
            size_of::<Prepared>()
                + size_of::<Input<'_>>()
                + size_of::<Recipe<'_>>()
                + 2 * size_of::<canvas_lines::Image>()
                + 8 * size_of::<Vec<u8>>(),
        )?;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<(), Error> {
        self.work = self.work.checked_add(n as u64).ok_or(Error::Limit)?;
        if self.work > self.limits.work {
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn add_bytes(&mut self, n: usize) -> Result<(), Error> {
        self.bytes = self.bytes.checked_add(n).ok_or(Error::Limit)?;
        if self.bytes > self.limits.bytes {
            return Err(Error::Limit);
        }
        Ok(())
    }
    fn release(&mut self, n: usize) {
        self.bytes -= n;
    }
    fn reserve<T>(&mut self, n: usize) -> Result<Vec<T>, Error> {
        self.add_bytes(n.checked_mul(size_of::<T>()).ok_or(Error::Limit)?)?;
        let mut v = Vec::new();
        v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        Ok(v)
    }
    fn zero<T: Default + Clone>(&mut self, n: usize) -> Result<Vec<T>, Error> {
        self.take(n)?;
        let mut v = self.reserve(n)?;
        v.resize(n, T::default());
        Ok(v)
    }
}
#[derive(Default, Clone, Copy)]
struct Count {
    polygons: usize,
    rings: usize,
    points: usize,
}
fn accumulate(n: &mut usize, v: usize, max: usize) -> Result<(), Error> {
    *n = n.checked_add(v).ok_or(Error::Limit)?;
    if *n > max {
        return Err(Error::Limit);
    }
    Ok(())
}
fn dim(box_: [f64; 4], res: f64, pad: f64, limits: Limits) -> Result<[usize; 2], Error> {
    let [x0, y0, x1, y1] = box_;
    let w = ((x1 - x0 + 2. * pad) * res).ceil() as usize;
    let h = ((y1 - y0 + 2. * pad) * res).ceil() as usize;
    if w < 2 || h < 2 {
        return Err(Error::Invalid);
    }
    if w > limits.dimension || h > limits.dimension {
        return Err(Error::Limit);
    }
    Ok([w, h])
}
fn transform(box_: [f64; 4], res: f64, pad: f64, [x, y]: [f64; 2]) -> [f32; 2] {
    [
        ((x - box_[0] + pad) * res) as f32,
        ((y - box_[1] + pad) * res) as f32,
    ]
}
fn inspect<'a>(
    polys: impl Iterator<Item = &'a Polygon>,
    box_: [f64; 4],
    res: f64,
    pad: f64,
    all: &mut Count,
    b: &mut Budget,
) -> Result<Count, Error> {
    let mut count = Count::default();
    for p in polys {
        b.take(1)?;
        accumulate(&mut count.polygons, 1, b.limits.polygons)?;
        accumulate(&mut all.polygons, 1, b.limits.polygons)?;
        b.add_bytes(
            size_of::<Polygon>()
                + p.capacity()
                    .checked_mul(size_of::<Vec<[f64; 2]>>())
                    .ok_or(Error::Limit)?,
        )?;
        for r in p {
            b.take(1)?;
            accumulate(&mut count.rings, 1, b.limits.contours)?;
            accumulate(&mut all.rings, 1, b.limits.contours)?;
            accumulate(&mut count.points, r.len(), b.limits.vertices)?;
            accumulate(&mut all.points, r.len(), b.limits.vertices)?;
            b.add_bytes(r.capacity().checked_mul(16).ok_or(Error::Limit)?)?;
            b.take(r.len())?;
            for &point in r {
                if point.into_iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
                    return Err(Error::Invalid);
                }
                if transform(box_, res, pad, point)
                    .into_iter()
                    .any(|v| !v.is_finite() || v.abs() > 8192.)
                {
                    return Err(Error::Limit);
                }
            }
        }
    }
    // Exact existing kernel clipping reservation; no higher shared edge cap.
    if count
        .points
        .checked_mul(3)
        .and_then(|v| v.checked_add(2))
        .ok_or(Error::Limit)?
        > canvas_lines::Limits::default().edges
    {
        return Err(Error::Limit);
    }
    Ok(count)
}
fn canvas_error(error: canvas_lines::Error) -> Error {
    match error {
        canvas_lines::Error::Limit => Error::Limit,
        canvas_lines::Error::Allocation => Error::Allocation,
        e => Error::Canvas(e),
    }
}
struct Picture {
    box_: [f64; 4],
    res: f64,
    pad: f64,
    pixel_pad: f64,
    dimensions: [usize; 2],
}
fn covered<'a>(
    polys: impl Iterator<Item = &'a Polygon>,
    count: Count,
    picture: Picture,
    b: &mut Budget,
) -> Result<Vec<u8>, Error> {
    let Picture {
        box_,
        res,
        pad,
        pixel_pad,
        dimensions: [w, h],
    } = picture;
    b.take(count.points)?;
    let mut device = b.reserve::<canvas_lines::Polygon>(count.polygons)?;
    for p in polys {
        let mut poly = b.reserve::<canvas_lines::Ring>(p.len())?;
        for r in p {
            let mut ring = b.reserve::<canvas_lines::Point>(r.len())?;
            for &point in r {
                ring.push(if pixel_pad == 0. {
                    transform(box_, res, pad, point)
                } else {
                    [
                        ((point[0] - box_[0]) * res + pixel_pad) as f32,
                        ((point[1] - box_[1]) * res + pixel_pad) as f32,
                    ]
                });
            }
            poly.push(ring);
        }
        device.push(poly);
    }
    let mut limits = canvas_lines::Limits {
        dimension: b.limits.dimension,
        cells: b.limits.cells,
        polygons: b.limits.polygons,
        contours: b.limits.contours,
        vertices: b.limits.vertices,
        scratch_bytes: b.limits.bytes - b.bytes,
        work: b.limits.work - b.work,
        ..Default::default()
    };
    // The existing kernel checks all caller caps before allocating its fresh
    // output. Its output and scratch share only this stage's remaining budget.
    limits.scratch_bytes = limits
        .scratch_bytes
        .min(canvas_lines::Limits::default().scratch_bytes);
    let image = canvas_lines::render_opaque(
        w,
        h,
        &[Draw::Fill {
            polygons: &device,
            paint: Paint::White,
        }],
        limits,
    )
    .map_err(canvas_error)?;
    b.take(usize::try_from(image.work).map_err(|_| Error::Limit)?)?;
    b.add_bytes(image.red.capacity())?;
    let bytes = device.capacity() * size_of::<canvas_lines::Polygon>()
        + device
            .iter()
            .map(|p| {
                p.capacity() * size_of::<canvas_lines::Ring>()
                    + p.iter()
                        .map(|r| r.capacity() * size_of::<canvas_lines::Point>())
                        .sum::<usize>()
            })
            .sum::<usize>();
    drop(device);
    b.release(bytes);
    let mut cells = image.red;
    b.take(cells.len())?;
    for v in &mut cells {
        *v = if *v > 127 { 255 } else { 0 };
    }
    Ok(cells)
}
pub(crate) struct EdgeMask {
    pub cells: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub work: u64,
}
impl EdgeMask {
    pub(crate) fn contains(&self, [x0, y0, ..]: [f64; 4], x: f64, y: f64) -> bool {
        let i = ((x - x0) * 2. + 1.).floor();
        let j = ((y - y0) * 2. + 1.).floor();
        i >= 0. && j >= 0. && i < self.width as f64 && j < self.height as f64
            && self.cells[j as usize * self.width + i as usize] > 127
    }
}
/// ground.ts kerbs(): same qualified opaque-white/transparent-alpha threshold,
/// but Source uses two cells/metre and adds ONE PIXEL after multiplication.
/// The existing kerbDrop picture arithmetic above remains unchanged.
pub(crate) fn edge_mask<'a>(
    box_: [f64; 4],
    polygons: impl Iterator<Item = &'a Polygon> + Clone,
    limits: Limits,
) -> Result<EdgeMask, Error> {
    let mut budget = Budget::new(limits)?;
    let [base_w, base_h] = dim(box_, 2., 0., limits)?;
    let width = base_w.checked_add(2).ok_or(Error::Limit)?;
    let height = base_h.checked_add(2).ok_or(Error::Limit)?;
    if width > limits.dimension
        || height > limits.dimension
        || width.checked_mul(height).is_none_or(|n| n > limits.cells)
    {
        return Err(Error::Limit);
    }
    let mut all = Count::default();
    let count = inspect(polygons.clone(), box_, 2., 0., &mut all, &mut budget)?;
    let cells = covered(
        polygons,
        count,
        Picture {
            box_,
            res: 2.,
            pad: 0.,
            pixel_pad: 1.,
            dimensions: [width, height],
        },
        &mut budget,
    )?;
    Ok(EdgeMask {
        cells,
        width,
        height,
        work: budget.work,
    })
}
fn white(cells: &[u8], b: &mut Budget) -> Result<bool, Error> {
    b.take(cells.len())?;
    Ok(cells.contains(&255))
}
fn source_round(value: f64) -> u8 {
    // Math.round ties toward +Infinity. Adding .5 first incorrectly raises the
    // representable value immediately below .5 to one.
    let lower = value.floor();
    (lower + f64::from(value - lower >= 0.5)) as u8
}
fn chamfer(
    cells: &mut [u8],
    dist: &mut [f32],
    w: usize,
    h: usize,
    b: &mut Budget,
) -> Result<(), Error> {
    b.take(dist.len())?;
    for (d, &c) in dist.iter_mut().zip(cells.iter()) {
        *d = if c != 0 { 0. } else { (kerb_height::JOIN_FAR + 2.) as f32 };
    }
    let diagonal = std::f64::consts::SQRT_2;
    b.take(dist.len())?;
    for j in 0..h {
        for i in 0..w {
            let k = j * w + i;
            let mut d = dist[k] as f64;
            if i != 0 {
                d = d.min(dist[k - 1] as f64 + 1.);
            }
            if j != 0 {
                d = d.min(dist[k - w] as f64 + 1.);
                if i != 0 {
                    d = d.min(dist[k - w - 1] as f64 + diagonal);
                }
                if i < w - 1 {
                    d = d.min(dist[k - w + 1] as f64 + diagonal);
                }
            }
            dist[k] = d as f32;
        }
    }
    b.take(dist.len())?;
    for j in (0..h).rev() {
        for i in (0..w).rev() {
            let k = j * w + i;
            let mut d = dist[k] as f64;
            if i < w - 1 {
                d = d.min(dist[k + 1] as f64 + 1.);
            }
            if j < h - 1 {
                d = d.min(dist[k + w] as f64 + 1.);
                if i != 0 {
                    d = d.min(dist[k + w - 1] as f64 + diagonal);
                }
                if i < w - 1 {
                    d = d.min(dist[k + w + 1] as f64 + diagonal);
                }
            }
            dist[k] = d as f32;
        }
    }
    b.take(dist.len())?;
    for (c, &d) in cells.iter_mut().zip(dist.iter()) {
        let t = ((d as f64 / 1. - 1.5) / (kerb_height::JOIN_FAR - 1.5)).clamp(0., 1.);
        *c = source_round(t * t * (3. - 2. * t) * 255.);
    }
    Ok(())
}
/// Direct actual kerbDrop function arguments. Every polygon group is complete;
/// source-empty/no-covered pixels is distinct from unavailable provider data.
pub fn prepare(input: Input<'_>, limits: Limits) -> Result<Option<Prepared>, Error> {
    prepare_inner(
        input.box_,
        input.low.iter(),
        input.joins.iter(),
        0,
        0,
        limits,
    )
}
pub fn prepare_recipe(input: Recipe<'_>, limits: Limits) -> Result<Option<Prepared>, Error> {
    with_tracks(input, &[], limits)
}
pub(crate) fn with_tracks(
    input: Recipe<'_>,
    tracks: &[Polygon],
    limits: Limits,
) -> Result<Option<Prepared>, Error> {
    if input.structures.len() > limits.polygons {
        return Err(Error::Limit);
    }
    let extra = input
        .structures
        .len()
        .checked_mul(size_of::<&[Polygon]>())
        .ok_or(Error::Limit)?;
    let low = input
        .road
        .iter()
        .chain(input.sett)
        .chain(input.areas_parking)
        .chain(input.trambed)
        .chain(tracks);
    let joins = input
        .structures
        .iter()
        .flat_map(|p| p.iter())
        .chain(input.road_bridge)
        .chain(input.area_bridge);
    prepare_inner(
        input.box_,
        low,
        joins,
        extra,
        input.structures.len(),
        limits,
    )
}
fn prepare_inner<'a>(
    box_: [f64; 4],
    low: impl Iterator<Item = &'a Polygon> + Clone,
    joins: impl Iterator<Item = &'a Polygon> + Clone,
    extra: usize,
    extra_work: usize,
    limits: Limits,
) -> Result<Option<Prepared>, Error> {
    let mut b = Budget::new(limits)?;
    b.add_bytes(extra)?;
    // flat_map still visits empty source structures. Charge their traversal
    // before touching it; empty groups cannot bypass a small caller work cap.
    b.take(extra_work)?;
    if box_.into_iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || box_[2] <= box_[0]
        || box_[3] <= box_[1]
    {
        return Err(Error::Invalid);
    }
    let low_dim = dim(box_, 4., 0., limits)?;
    let join_dim = dim(box_, 1., kerb_height::FADE_PAD, limits)?;
    let mut all = Count::default();
    let low_count = inspect(low.clone(), box_, 4., 0., &mut all, &mut b)?;
    let join_count = inspect(joins.clone(), box_, 1., kerb_height::FADE_PAD, &mut all, &mut b)?;
    let n = low_dim[0].checked_mul(low_dim[1]).ok_or(Error::Limit)?;
    let f = if join_count.polygons == 0 {
        0
    } else {
        join_dim[0].checked_mul(join_dim[1]).ok_or(Error::Limit)?
    };
    if n.checked_add(f).ok_or(Error::Limit)? > limits.cells {
        return Err(Error::Limit);
    }
    if low_count.polygons == 0 {
        return Ok(None);
    }
    let cells = covered(
        low,
        low_count,
        Picture {
            box_,
            res: 4.,
            pad: 0.,
            pixel_pad: 0.,
            dimensions: low_dim,
        },
        &mut b,
    )?;
    if !white(&cells, &mut b)? {
        return Ok(None);
    }
    let fade = if join_count.polygons == 0 {
        None
    } else {
        let mut cells = covered(
            joins,
            join_count,
            Picture {
                box_,
                res: 1.,
                pad: kerb_height::FADE_PAD,
                pixel_pad: 0.,
                dimensions: join_dim,
            },
            &mut b,
        )?;
        if !white(&cells, &mut b)? {
            b.release(cells.capacity());
            drop(cells);
            None
        } else {
            let mut dist = b.zero::<f32>(cells.len())?;
            chamfer(&mut cells, &mut dist, join_dim[0], join_dim[1], &mut b)?;
            let bytes = dist.capacity() * 4;
            drop(dist);
            b.release(bytes);
            Some(Fade {
                w: join_dim[0],
                h: join_dim[1],
                cells,
            })
        }
    };
    let [w, h] = low_dim;
    let mut row = b.zero::<u16>(n)?;
    b.take(n)?;
    for j in 0..h {
        for i in 0..w {
            let at = j * w + i;
            row[at] = cells[at - usize::from(i != 0)] as u16
                + 2 * cells[at] as u16
                + cells[at + usize::from(i < w - 1)] as u16;
        }
    }
    let bytes = cells.capacity();
    drop(cells);
    b.release(bytes);
    let mut drop = b.zero::<u8>(n)?;
    b.take(n)?;
    for j in 0..h {
        for i in 0..w {
            let at = j * w + i;
            let v = (row[at - if j != 0 { w } else { 0 }] as f64
                + 2. * row[at] as f64
                + row[at + if j < h - 1 { w } else { 0 }] as f64)
                / 16.;
            if v == 0. {
                continue;
            }
            let x = box_[0] + (i as f64 + 0.5) / 4.;
            let y = box_[1] + (j as f64 + 0.5) / 4.;
            drop[at] = source_round(
                (v * 2.).min(255.) * kerb_height::depth_from(box_, fade.as_ref(), x, y),
            );
        }
    }
    let raster = Raster::new(
        kerb_height::Input {
            box_,
            w,
            h,
            drop,
            fade,
        },
        kerb_height::Limits::default(),
    )
    .map_err(Error::Raster)?;
    Ok(Some(Prepared {
        raster,
        work: b.work,
    }))
}

#[cfg(test)]
mod source_float32 {
    use super::*;
    use serde::Deserialize;
    use std::io::Read;
    #[derive(Deserialize)]
    struct Picture {
        w: usize,
        h: usize,
        alpha: Vec<u8>,
    }
    #[derive(Deserialize)]
    struct Coverage {
        join: Picture,
    }
    #[derive(Deserialize)]
    struct Expected {
        fade: Option<Fade>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        coverage: Coverage,
        raster: Option<Expected>,
        distance_bits: Vec<Vec<u32>>,
    }
    #[derive(Deserialize)]
    struct Fixture {
        cases: Vec<Case>,
        rounds: Vec<Round>,
    }
    #[derive(Deserialize)]
    struct Round {
        value: f64,
        rounded: u8,
    }
    #[test]
    fn actual_source_final_float32_chamfer_distances_and_fade_bytes_match() {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(
            &include_bytes!("../../../tests/fixtures/kerb-raster.json.gz")[..],
        )
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
        assert!(bytes.len() <= 64 * 1024 * 1024);
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        for r in fixture.rounds {
            assert_eq!(source_round(r.value), r.rounded, "Math.round({})", r.value);
        }
        let mut count = 0;
        for c in fixture.cases {
            if c.distance_bits.is_empty() {
                continue;
            }
            assert_eq!(c.distance_bits.len(), 1);
            let pic = c.coverage.join;
            let mut cells: Vec<u8> = pic
                .alpha
                .into_iter()
                .map(|v| if v > 127 { 255 } else { 0 })
                .collect();
            let mut distances = vec![0.; cells.len()];
            chamfer(
                &mut cells,
                &mut distances,
                pic.w,
                pic.h,
                &mut Budget::new(Limits::default()).unwrap(),
            )
            .unwrap();
            assert_eq!(
                distances.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                c.distance_bits[0],
                "{} distances",
                c.name
            );
            assert_eq!(
                cells,
                c.raster.unwrap().fade.unwrap().cells,
                "{} fade",
                c.name
            );
            count += distances.len();
        }
        eprintln!("Exact source Float32 chamfer: {count} distance words");
        assert!(count > 0);
    }
}
