//! Offline only. The caller supplies the expected digest from the fresh
//! producer. A persisted bank still needs a versioned dependency manifest.
use anyhow::{Result, ensure};
use sop_world::{
    Visibility,
    asset_hash::sha256,
    land_use::{Part, Prepared, Vertex},
};
use std::{mem::size_of, time::Instant};

const MAGIC: &[u8; 8] = b"SOPLAND1";
const MAX_PARTS: usize = 2048;
const LIMIT: usize = 32 << 20;
const HEADER: usize = 8 + 8 + 32 + 4;

fn encode(src: &Prepared) -> Result<Vec<u8>> {
    ensure!(cfg!(target_endian = "little") && src.parts.len() <= MAX_PARTS);
    let len = HEADER + src.parts.len() * 35 + src.gpu_bytes();
    ensure!(len <= LIMIT);
    let mut out = Vec::new();
    out.try_reserve_exact(len)?;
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

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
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

fn decode(
    mut bytes: &[u8],
    tile: sop_world::streaming::TileId,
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

pub(super) fn check(src: &Prepared, disk: Option<&(std::path::PathBuf, bool)>) -> Result<()> {
    use std::io::{Read, Write};
    let start = Instant::now();
    let mut bytes = encode(src)?;
    let expected = sha256(&bytes);
    let build = start.elapsed();
    let room = src.parts.len() * size_of::<Part>() + src.gpu_bytes();
    ensure!(room + bytes.len() <= sop_world::land_use::PREPARATION_BYTES);
    let load_start = Instant::now();
    if let Some((dir, write)) = disk {
        let path = dir.join(format!("{}_{}.sopland", src.tile.0, src.tile.1));
        if *write {
            std::fs::File::create_new(path)?.write_all(&bytes)?;
        } else {
            // The producer digest and size are supplied by the independent
            // reference for this replay. Never size a buffer from a file.
            let expected_len = bytes.len();
            drop(bytes);
            let mut file = std::fs::File::open(path)?;
            ensure!(file.metadata()?.len() == expected_len as u64);
            bytes = Vec::new();
            bytes.try_reserve_exact(expected_len)?;
            bytes.resize(expected_len, 0);
            file.read_exact(&mut bytes)?;
            ensure!(file.read(&mut [0u8; 1])? == 0);
        }
    }
    let io = load_start.elapsed();
    let start = Instant::now();
    let decoded = decode(&bytes, src.tile, src.source_digest, expected, room, || {
        false
    })
    .ok_or_else(|| anyhow::anyhow!("land replay {:?}", src.tile))?;
    let elapsed = start.elapsed();
    ensure!(decoded.len() == src.parts.len());
    for (a, b) in decoded.iter().zip(&src.parts) {
        ensure!(a.layer == b.layer && a.visibility == b.visibility && a.indices == b.indices);
        ensure!(bytemuck::bytes_of(&a.bounds) == bytemuck::bytes_of(&b.bounds));
        ensure!(
            bytemuck::cast_slice::<_, u8>(&a.vertices)
                == bytemuck::cast_slice::<_, u8>(&b.vertices)
        );
    }
    drop(decoded);
    ensure!(decode(&bytes, src.tile, src.source_digest, expected, room, || true).is_none());
    if room > 0 {
        ensure!(
            decode(
                &bytes,
                src.tile,
                src.source_digest,
                expected,
                room - 1,
                || false
            )
            .is_none()
        );
    }
    let short = &bytes[..bytes.len() - 1];
    ensure!(
        decode(
            short,
            src.tile,
            src.source_digest,
            sha256(short),
            room,
            || false
        )
        .is_none()
    );
    bytes[16] ^= 1;
    ensure!(
        decode(&bytes, src.tile, src.source_digest, expected, room, || {
            false
        })
        .is_none()
    );
    ensure!(
        decode(
            &bytes,
            src.tile,
            src.source_digest,
            sha256(&bytes),
            room,
            || false
        )
        .is_none()
    );
    eprintln!(
        "record {}_{} {} {} {} {} {}",
        src.tile.0,
        src.tile.1,
        bytes.len(),
        room,
        build.as_micros(),
        elapsed.as_micros(),
        io.as_micros()
    );
    Ok(())
}
// Trusted same-build benchmark only. Include ordered ground and model output
// as well as local inputs. No cache authority across survey or recipe changes.
fn key(a: &sop_world::tile_job::PreparedTile) -> [u8; 32] {
    use std::fmt::Write;
    let mut stamp = format!("bench1 {:?}", a.source_digest);
    for chunk in a.chunks.iter() {
        write!(
            stamp,
            "{:?}{:?}{:?}{:?}{:?}{:?}",
            chunk.role,
            chunk.material,
            chunk.visibility,
            chunk.double_sided,
            sha256(bytemuck::cast_slice(&chunk.vertices)),
            sha256(bytemuck::cast_slice(&chunk.indices))
        )
        .unwrap();
    }
    sha256(stamp.as_bytes())
}

pub(super) fn index(
    dir: &std::path::Path,
    a: &sop_world::tile_job::PreparedTile,
    p: &Prepared,
) -> Result<()> {
    use std::io::Write;
    let mut out = std::fs::File::create_new(dir.join(format!("{}_{}.idx", p.tile.0, p.tile.1)))?;
    let bytes = encode(p)?;
    out.write_all(&key(a))?;
    out.write_all(&sha256(&bytes))?;
    for v in [
        bytes.len() as u64,
        p.stats.authored_polygons as u64,
        p.stats.work,
    ] {
        out.write_all(&v.to_le_bytes())?;
    }
    Ok(())
}

pub(super) struct Replay {
    pub parts: Vec<Part>,
    pub authored: u64,
    pub work: u64,
    pub heap: usize,
}

pub(super) fn replay(
    dir: &std::path::Path,
    id: sop_world::streaming::TileId,
    a: &sop_world::tile_job::PreparedTile,
) -> Option<Replay> {
    use std::io::Read;
    a.deferred_land.as_ref()?;
    let stem = dir.join(format!("{}_{}", id.0, id.1));
    let mut file = std::fs::File::open(stem.with_extension("idx")).ok()?;
    let mut header = [0; 88];
    file.read_exact(&mut header).ok()?;
    if file.read(&mut [0]).ok()? != 0 {
        return None;
    }
    let mut h = header.as_slice();
    if take::<32>(&mut h)? != key(a) {
        return None;
    }
    let digest = take(&mut h)?;
    let len = usize::try_from(u64::from_le_bytes(take(&mut h)?)).ok()?;
    let authored = u64::from_le_bytes(take(&mut h)?);
    let work = u64::from_le_bytes(take(&mut h)?);
    if !(HEADER..=LIMIT).contains(&len) || work > sop_world::land_use::WORK {
        return None;
    }
    let mut file = std::fs::File::open(stem.with_extension("sopland")).ok()?;
    if file.metadata().ok()?.len() != len as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len).ok()?;
    bytes.resize(len, 0);
    file.read_exact(&mut bytes).ok()?;
    if file.read(&mut [0]).ok()? != 0 {
        return None;
    }
    let parts = decode(&bytes, id, a.source_digest, digest, LIMIT, || false)?;
    let heap = parts.capacity() * size_of::<Part>()
        + parts.iter().map(Part::retained_bytes).sum::<usize>();
    Some(Replay {
        parts,
        authored,
        work,
        heap,
    })
}
