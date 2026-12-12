//! Native clipping inputs after the ordinary, complete CPU coverage proof.
//! This representation is not a GPU qualification: certified cast-seam pieces
//! keep the exact existing mesh, and all other pieces retain their actual
//! Source triangle, subdivision instructions and ordered final receivers.
use super::{Error, GroundTriangle, Limits, Meter, Prepared, ProjectionMetrics, Result, Source};
use std::mem::size_of;

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub source: u32,
    /// Low 24 bits hold three bits per split (edge * 2 + child); high byte is depth.
    pub path: u32,
    pub first: u32,
    pub count: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Receiver {
    pub points: [[f32; 3]; 3],
    pub order: u32,
}
pub struct RasterProjection {
    pub(super) sources: Vec<[[f32; 4]; 3]>,
    pub(super) pieces: Vec<Piece>,
    pub(super) receivers: Vec<Receiver>,
    // Dense receiver IDs only. Each receiver consumes three stored vertices,
    // so the 131072-vertex limit permits at most 43690 such IDs. Source
    // order, piece offsets and GPU words retain their full widths.
    pub(super) references: Vec<u16>,
    pub patches: Prepared,
}
impl RasterProjection {
    pub fn sources(&self) -> &[[[f32; 4]; 3]] {
        &self.sources
    }
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }
    pub fn receivers(&self) -> &[Receiver] {
        &self.receivers
    }
    pub fn references(&self) -> &[u16] {
        &self.references
    }
    pub fn metrics(&self) -> ProjectionMetrics {
        ProjectionMetrics::from(&self.patches)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.sources.capacity() * size_of::<[[f32; 4]; 3]>()
            + self.pieces.capacity() * size_of::<Piece>()
            + self.receivers.capacity() * size_of::<Receiver>()
            + self.references.capacity() * size_of::<u16>()
            + self.patches.retained_bytes()
            - size_of::<Prepared>()
    }
    pub fn stored_vertices(&self) -> usize {
        3 * (self.sources.len() + self.receivers.len()) + self.patches.vertices().len()
    }
    pub fn draw_indices(&self) -> usize {
        3 * self.references.len() + self.patches.indices().len()
    }
    pub fn source_piece(&self, piece: &Piece) -> Result<[[f64; 4]; 3]> {
        let mut t = self
            .sources
            .get(piece.source as usize)
            .ok_or(Error::Invalid)?
            .map(|p| p.map(f64::from));
        let depth = piece.path >> 24;
        if depth > 8 || piece.path & 0x00ff_ffff >= 1u32 << (3 * depth) {
            return Err(Error::Invalid);
        }
        for level in 0..depth {
            let step = (piece.path >> (3 * level)) & 7;
            if step >= 6 {
                return Err(Error::Invalid);
            }
            let i = (step / 2) as usize;
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let mid = std::array::from_fn(|n| (t[i][n] + t[j][n]) * 0.5);
            t = if step & 1 == 0 {
                [t[i], mid, t[k]]
            } else {
                [mid, t[j], t[k]]
            };
        }
        Ok(t)
    }
}

pub(super) struct Builder {
    pub(super) sources: Vec<[[f32; 4]; 3]>,
    pieces: Vec<Piece>,
    receivers: Vec<Receiver>,
    references: Vec<u16>,
    slots: Vec<u32>,
}
fn room<T: Copy>(
    v: &mut Vec<T>,
    needed: usize,
    cap: usize,
    meter: &mut Meter<'_>,
    peak: &mut usize,
) -> Result<()> {
    if needed > cap {
        return Err(Error::Limit);
    }
    if needed <= v.capacity() {
        return Ok(());
    }
    let capacity = v.capacity().saturating_mul(2).max(needed).max(16).min(cap);
    let mut next = Vec::new();
    meter.reserve(&mut next, capacity)?;
    *peak = (*peak).max(meter.bytes);
    meter.tick(v.len() as u64)?;
    next.extend_from_slice(v);
    let old = std::mem::replace(v, next);
    let bytes = old.capacity() * size_of::<T>();
    drop(old);
    meter.bytes = meter.bytes.checked_sub(bytes).ok_or(Error::Invalid)?;
    Ok(())
}
fn exact<T: Copy>(v: &mut Vec<T>, meter: &mut Meter<'_>, peak: &mut usize) -> Result<()> {
    if v.capacity() == v.len() {
        return Ok(());
    }
    let mut next = Vec::new();
    meter.reserve(&mut next, v.len())?;
    *peak = (*peak).max(meter.bytes);
    meter.tick(v.len() as u64)?;
    next.extend_from_slice(v);
    let old = std::mem::replace(v, next);
    let bytes = old.capacity() * size_of::<T>();
    drop(old);
    meter.bytes = meter.bytes.checked_sub(bytes).ok_or(Error::Invalid)?;
    Ok(())
}
impl Builder {
    pub(super) fn check_output(
        &self,
        patches_vertices: usize,
        patches_indices: usize,
        limits: Limits,
    ) -> Result<()> {
        if 3 * (self.sources.len() + self.receivers.len()) + patches_vertices
            > limits.output_vertices
            || 3 * self.references.len() + patches_indices > limits.output_vertices * 3
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
    pub(super) fn new(source: &Source, meter: &mut Meter<'_>, peak: &mut usize) -> Result<Self> {
        Self::for_bank(source,usize::MAX,meter,peak)
    }
    pub(super) fn for_bank(source: &Source, bank: usize, meter: &mut Meter<'_>, peak: &mut usize) -> Result<Self> {
        let mut sources = Vec::new();
        meter.reserve(&mut sources, source.triangles.len())?;
        for &t in &source.triangles {
            meter.tick(12)?;
            sources.push(t);
        }
        let capacity = (meter.limits.output_vertices / 3)
            .min(bank)
            .checked_mul(2)
            .and_then(usize::checked_next_power_of_two)
            .ok_or(Error::Limit)?
            .max(1);
        let mut slots = Vec::new();
        meter.reserve(&mut slots, capacity)?;
        meter.tick(capacity as u64)?;
        slots.resize(capacity, 0);
        *peak = (*peak).max(meter.bytes);
        Ok(Self {
            sources,
            pieces: Vec::new(),
            receivers: Vec::new(),
            references: Vec::new(),
            slots,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        source: u32,
        path: u32,
        actual: [[f64; 4]; 3],
        candidates: &[GroundTriangle],
        visible: u32,
        meter: &mut Meter<'_>,
        peak: &mut usize,
    ) -> Result<()> {
        // Authenticate the stored split instruction against the exact piece
        // already proved by the unchanged CPU path, including every alpha word.
        meter.tick(1)?;
        if candidates.len() > 32 || visible == 0 || u64::from(visible) >= (1u64 << candidates.len())
        {
            return Err(Error::Invalid);
        }
        let count = visible.count_ones();
        let piece = Piece {
            source,
            path,
            first: self.references.len().try_into().map_err(|_| Error::Limit)?,
            count,
        };
        meter.tick(12 + 12 * u64::from(path >> 24))?;
        let mut t = self
            .sources
            .get(source as usize)
            .ok_or(Error::Invalid)?
            .map(|p| p.map(f64::from));
        for level in 0..(path >> 24) {
            let step = (path >> (3 * level)) & 7;
            if step >= 6 {
                return Err(Error::Invalid);
            }
            let i = (step / 2) as usize;
            let j = (i + 1) % 3;
            let k = (i + 2) % 3;
            let mid = std::array::from_fn(|n| (t[i][n] + t[j][n]) * 0.5);
            t = if step & 1 == 0 {
                [t[i], mid, t[k]]
            } else {
                [mid, t[j], t[k]]
            };
        }
        if t.map(|p| p.map(f64::to_bits)) != actual.map(|p| p.map(f64::to_bits)) {
            return Err(Error::Foreign);
        }
        let needed = self.references.len() + count as usize;
        room(
            &mut self.references,
            needed,
            meter.limits.output_vertices,
            meter,
            peak,
        )?;
        for (index, candidate) in candidates.iter().enumerate() {
            meter.tick(1)?;
            if visible & (1u32 << index) == 0 {
                continue;
            }
            meter.tick(2)?;
            let mut slot =
                candidate.order.wrapping_mul(0x9e3779b9) as usize & (self.slots.len() - 1);
            let id = loop {
                meter.tick(1)?;
                let old = self.slots[slot];
                if old == 0 {
                    let needed = self.receivers.len() + 1;
                    if (self.sources.len() + needed) * 3 > meter.limits.output_vertices {
                        return Err(Error::Limit);
                    }
                    room(
                        &mut self.receivers,
                        needed,
                        meter.limits.output_vertices / 3,
                        meter,
                        peak,
                    )?;
                    meter.tick(9)?;
                    let points = candidate.points.map(|p| p.map(|x| x as f32));
                    if points.map(|p| p.map(|x| f64::from(x).to_bits()))
                        != candidate.points.map(|p| p.map(f64::to_bits))
                    {
                        return Err(Error::Invalid);
                    }
                    let id = self.receivers.len() as u32;
                    self.receivers.push(Receiver {
                        points,
                        order: candidate.order,
                    });
                    self.slots[slot] = id + 1;
                    break id;
                }
                let row = &self.receivers[(old - 1) as usize];
                if row.order == candidate.order {
                    meter.tick(9)?;
                    if row.points.map(|p| p.map(|x| f64::from(x).to_bits()))
                        != candidate.points.map(|p| p.map(f64::to_bits))
                    {
                        return Err(Error::Foreign);
                    }
                    break old - 1;
                }
                slot = (slot + 1) & (self.slots.len() - 1);
            };
            self.references.push(u16::try_from(id).map_err(|_| Error::Limit)?);
        }
        let needed = self.pieces.len() + 1;
        room(&mut self.pieces, needed, 32768, meter, peak)?;
        meter.tick(1)?;
        self.pieces.push(piece);
        Ok(())
    }
    pub(super) fn finish(
        mut self,
        patches: Prepared,
        limits: Limits,
        external_bytes: usize,
        retained_limit: usize,
        cancelled: &dyn super::slices::Control,
    ) -> Result<RasterProjection> {
        let builder_bytes = size_of::<Self>()
            + self.sources.capacity() * size_of::<[[f32; 4]; 3]>()
            + self.pieces.capacity() * size_of::<Piece>()
            + self.receivers.capacity() * size_of::<Receiver>()
            + self.references.capacity() * size_of::<u16>()
            + self.slots.capacity() * 4;
        let patches = patches.compact_controlled(
            limits,
            external_bytes
                .checked_add(builder_bytes)
                .ok_or(Error::Limit)?,
            cancelled,
        )?;
        // GroundIndex and all other scratch have already been destroyed. This
        // final copy still pays both real capacities before refunding either.
        let mut meter = Meter {
            limits,
            work: patches.work,
            bytes: 64 * 1024
                + external_bytes
                + size_of::<RasterProjection>()
                + self.sources.capacity() * size_of::<[[f32; 4]; 3]>()
                + self.pieces.capacity() * size_of::<Piece>()
                + self.receivers.capacity() * size_of::<Receiver>()
                + self.references.capacity() * size_of::<u16>()
                + self.slots.capacity() * 4
                + patches.retained_bytes(),
            cancelled,
        };
        let mut peak = patches.preparation_bytes.max(meter.bytes);
        meter.tick(0)?;
        if meter.bytes > limits.bytes {
            return Err(Error::Limit);
        }
        exact(&mut self.pieces, &mut meter, &mut peak)?;
        exact(&mut self.receivers, &mut meter, &mut peak)?;
        exact(&mut self.references, &mut meter, &mut peak)?;
        let slots = std::mem::take(&mut self.slots);
        let bytes = slots.capacity() * 4;
        drop(slots);
        meter.bytes -= bytes;
        let mut result = RasterProjection {
            sources: self.sources,
            pieces: self.pieces,
            receivers: self.receivers,
            references: self.references,
            patches,
        };
        result.patches.work = meter.work;
        result.patches.preparation_bytes = peak;
        if result.stored_vertices() > limits.output_vertices
            || result.draw_indices() > limits.output_vertices * 3
            || result.retained_bytes() > retained_limit
        {
            return Err(Error::ProjectionLimit {
                stage: "raster retained projection",
                work: meter.work,
                bytes: result.retained_bytes(),
                face: result.patches.source_triangles,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        static_tram::Kind,
        streaming::{Ticket, TileId},
    };
    use std::sync::Weak;
    fn source() -> Source {
        Source {
            triangles: vec![[[0., 0., 0., 0.], [4., 2., 0., 1.], [0., 0., 4., 0.5]]],
            needed: Vec::new(),
            index: Weak::new(),
            facade: Weak::new(),
            close: None,
            tram: Some(Kind::Rail),
            world: Weak::new(),
            ticket: Ticket {
                tile: TileId(0, 0),
                generation: 1,
            },
            source_digest: [0; 32],
            work: 0,
        }
    }
    fn receiver() -> GroundTriangle {
        GroundTriangle {
            points: [[0., 0., 0.], [4., 0., 0.], [0., 0., 4.]],
            order: 7,
            source_code: 0,
        }
    }
    #[test]
    fn split_instructions_preserve_source_words_and_ordered_actual_receivers() {
        let source = source();
        let mut meter = Meter {
            limits: Limits::default(),
            work: 0,
            bytes: source.retained_bytes(),
            cancelled: &|| false,
        };
        let mut peak = 0;
        let mut builder = Builder::new(&source, &mut meter, &mut peak).unwrap();
        let actual = [[0., 0., 2., 0.25], [0., 0., 1., 0.125], [4., 2., 0., 1.]];
        let path = (2 << 24) | 5;
        builder
            .record(0, path, actual, &[receiver()], 1, &mut meter, &mut peak)
            .unwrap();
        builder
            .record(
                0,
                0,
                source.triangles[0].map(|p| p.map(f64::from)),
                &[receiver()],
                1,
                &mut meter,
                &mut peak,
            )
            .unwrap();
        let mut upper = receiver();
        upper.order = 8;
        for p in &mut upper.points {
            p[1] = 1.;
        }
        builder
            .record(
                0,
                0,
                source.triangles[0].map(|p| p.map(f64::from)),
                &[receiver(), upper],
                2,
                &mut meter,
                &mut peak,
            )
            .unwrap();
        assert_eq!(builder.receivers.len(), 2);
        assert_eq!(builder.references, [0, 0, 1]);
        assert_eq!(builder.receivers[1].order, 8);
        let mut patches = Prepared::default();
        patches.work = meter.work;
        patches.preparation_bytes = peak;
        let result = builder
            .finish(
                patches,
                Limits::default(),
                source.retained_bytes(),
                1024 * 1024 - 16,
                &|| false,
            )
            .unwrap();
        assert_eq!(result.source_piece(&result.pieces[0]).unwrap(), actual);
        assert_eq!(result.sources, source.triangles);
        assert_eq!(result.stored_vertices(), 9);
        assert_eq!(result.draw_indices(), 9);
        assert!(u16::try_from(Limits::default().output_vertices / 3).is_ok());
        assert_eq!(size_of_val(result.references()), 6);
        assert_eq!(result.references().iter().copied().map(u32::from).collect::<Vec<_>>(), [0,0,1]);
        assert_eq!(
            result
                .pieces
                .iter()
                .map(|p| (p.first, p.count))
                .collect::<Vec<_>>(),
            [(0, 1), (1, 1), (2, 1)]
        );
        let mut invalid = result.pieces[0];
        invalid.path = (9 << 24) | 6;
        assert_eq!(result.source_piece(&invalid), Err(Error::Invalid));
    }
    #[test]
    fn raster_input_identity_and_all_resource_refusals_remain_real() {
        let source = source();
        let mut meter = Meter {
            limits: Limits::default(),
            work: 0,
            bytes: source.retained_bytes(),
            cancelled: &|| false,
        };
        let mut peak = 0;
        let mut builder = Builder::new(&source, &mut meter, &mut peak).unwrap();
        let actual = source.triangles[0].map(|p| p.map(f64::from));
        builder
            .record(0, 0, actual, &[receiver()], 1, &mut meter, &mut peak)
            .unwrap();
        let mut foreign = receiver();
        foreign.points[0][0] = -0.;
        assert_eq!(
            builder.record(0, 0, actual, &[foreign], 1, &mut meter, &mut peak),
            Err(Error::Foreign)
        );
        let mut altered = actual;
        altered[0][3] = 0.25;
        assert_eq!(
            builder.record(0, 0, altered, &[receiver()], 1, &mut meter, &mut peak),
            Err(Error::Foreign)
        );
        meter.cancelled = &|| true;
        assert_eq!(
            builder.record(0, 0, actual, &[receiver()], 1, &mut meter, &mut peak),
            Err(Error::Cancelled)
        );
        meter.cancelled = &|| false;
        meter.limits.work = meter.work;
        assert_eq!(
            builder.record(0, 0, actual, &[receiver()], 1, &mut meter, &mut peak),
            Err(Error::Limit)
        );
        assert_eq!(
            builder.check_output(Limits::default().output_vertices, 0, Limits::default()),
            Err(Error::Limit)
        );
        let patches = Prepared::default();
        assert!(
            builder
                .finish(
                    patches,
                    Limits::default(),
                    source.retained_bytes(),
                    1,
                    &|| false
                )
                .is_err()
        );
    }
}
