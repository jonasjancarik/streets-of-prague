//! Bounded native dry-ground records. Identity and ownership stay with the caller.
use crate::{
    Visibility,
    asset_hash::sha256,
    land_use::{Part, Prepared, Vertex},
};
use anyhow::{Result, ensure};
use std::mem::size_of;

const MAGIC: &[u8; 8] = b"SOPLAND1";
const MAX_PARTS: usize = 2048;
pub const LIMIT: usize = 32 << 20;
pub const HEADER: usize = 8 + 8 + 32 + 4;

pub fn encode(src: &Prepared) -> Result<Vec<u8>> {
    ensure!(cfg!(target_endian = "little") && src.parts.len() <= MAX_PARTS);
    let len = HEADER + src.parts.len() * 35 + src.gpu_bytes();
    ensure!(len <= LIMIT);
    let mut out = Vec::new();
    out.try_reserve_exact(len)?;
    ensure!(out.capacity() == len);
    out.extend(MAGIC);
    out.extend(src.tile.0.to_le_bytes());
    out.extend(src.tile.1.to_le_bytes());
    out.extend(src.source_digest);
    out.extend((src.parts.len() as u32).to_le_bytes());
    for part in &src.parts {
        let v = part.visibility;
        out.extend(part.layer.to_le_bytes());
        out.push(v.earth_bore as u8 | (v.above_only as u8) << 1 | (v.street_only as u8) << 2);
        out.extend_from_slice(bytemuck::bytes_of(&part.bounds));
        out.extend((part.vertices.len() as u32).to_le_bytes());
        out.extend((part.indices.len() as u32).to_le_bytes());
        out.extend_from_slice(bytemuck::cast_slice(&part.vertices));
        out.extend_from_slice(bytemuck::cast_slice(&part.indices));
    }
    ensure!(out.len() == len);
    Ok(out)
}

pub fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*head)
}

fn array<T: bytemuck::Pod>(bytes: &mut &[u8], n: usize, room: &mut usize) -> Option<Vec<T>> {
    let count = n.checked_mul(size_of::<T>())?;
    *room = room.checked_sub(count)?;
    let raw = bytes.split_off(..count)?;
    let mut values = Vec::new();
    values.try_reserve_exact(n).ok()?;
    if values.capacity() != n {
        return None;
    }
    values.resize(n, T::zeroed());
    bytemuck::cast_slice_mut(&mut values).copy_from_slice(raw);
    Some(values)
}

pub fn decode(
    mut bytes: &[u8],
    tile: crate::streaming::TileId,
    source_digest: [u8; 32],
    expected: [u8; 32],
    budget: usize,
    cancelled: impl Fn() -> bool,
) -> Option<Vec<Part>> {
    if !cfg!(target_endian = "little")
        || bytes.len() > LIMIT
        || cancelled()
        || sha256(bytes) != expected
        || &take::<8>(&mut bytes)? != MAGIC
        || i32::from_le_bytes(take(&mut bytes)?) != tile.0
        || i32::from_le_bytes(take(&mut bytes)?) != tile.1
        || take::<32>(&mut bytes)? != source_digest
    {
        return None;
    }
    let n = u32::from_le_bytes(take(&mut bytes)?) as usize;
    if n > MAX_PARTS || n * 35 > bytes.len() {
        return None;
    }
    let mut room = budget.checked_sub(n * size_of::<Part>())?;
    let mut parts = Vec::new();
    parts.try_reserve_exact(n).ok()?;
    if parts.capacity() != n {
        return None;
    }
    for _ in 0..n {
        if cancelled() {
            return None;
        }
        let layer = u16::from_le_bytes(take(&mut bytes)?);
        let [flags] = take(&mut bytes)?;
        let bounds: [[f32; 3]; 2] = bytemuck::pod_read_unaligned(&take::<24>(&mut bytes)?);
        let nv = u32::from_le_bytes(take(&mut bytes)?) as usize;
        let ni = u32::from_le_bytes(take(&mut bytes)?) as usize;
        if flags > 7
            || nv == 0
            || ni == 0
            || ni % 3 != 0
            || bounds.iter().flatten().any(|v| !v.is_finite())
            || (0..3).any(|axis| bounds[0][axis] > bounds[1][axis])
        {
            return None;
        }
        let vertices = array::<Vertex>(&mut bytes, nv, &mut room)?;
        let indices = array::<u32>(&mut bytes, ni, &mut room)?;
        if indices.iter().any(|&i| i as usize >= nv)
            || vertices.iter().any(|v| {
                !v.lay.is_finite()
                    || (0..3).any(|i| !(bounds[0][i]..=bounds[1][i]).contains(&v.position[i]))
            })
        {
            return None;
        }
        parts.push(Part {
            layer,
            bounds,
            vertices,
            indices,
            visibility: Visibility {
                earth_bore: flags & 1 != 0,
                above_only: flags & 2 != 0,
                street_only: flags & 4 != 0,
            },
        });
    }
    (bytes.is_empty() && !cancelled()).then_some(parts)
}
