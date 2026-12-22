//! Offline replay of the native dry-ground record codec.
use anyhow::{Result, ensure};
use sop_world::{
    asset_hash::sha256,
    land_use::{
        Part, Prepared,
        record::{HEADER, LIMIT, decode, encode, take},
    },
};
use std::{mem::size_of, time::Instant};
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
