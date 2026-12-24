//! Local opt-in only. A capture creates immutable files for explicitly
//! selected tiles. Playback requires externally pinned receipt digests.
use super::{Budget, Prepared, Stats, WORK, record};
use crate::{asset_hash::sha256, bounded::World, chunks::Chunk, streaming::TileId};
use ring::digest::{Context, SHA256};
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    sync::Arc,
};

const SCRATCH: usize = 128 * 1024;
#[derive(serde::Serialize, serde::Deserialize)]
struct Receipt {
    input: [u8; 32],
    output: [u8; 32],
    len: usize,
    stats: Stats,
}

pub(crate) struct Trial {
    dir: PathBuf,
    id: TileId,
    input: [u8; 32],
    capture: bool,
}

impl Trial {
    pub(super) fn path(&self, ext: &str) -> PathBuf {
        self.dir
            .join(format!("{}_{}.{}", self.id.0, self.id.1, ext))
    }

    pub(crate) fn new(
        id: TileId,
        digest: [u8; 32],
        world: &World,
        chunks: &[Chunk],
        profile: crate::ground_work::Profile,
        budget: Budget,
        physics: bool,
        cancel: &dyn Fn() -> bool,
    ) -> Option<Self> {
        if cancel()
            || world.tiles.len() != 1
            || !world.source_ground
            || budget.preparation_bytes < SCRATCH
        {
            return None;
        }
        let dir = PathBuf::from(std::env::var_os("SOP_LAND_BANK")?);
        let scope = std::env::var("SOP_LAND_SCOPE").ok()?;
        if !dir.is_absolute()
            || dir.as_os_str().len() > 1024
            || scope.len() != 64
            || !scope.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return None;
        }
        let capture =
            std::env::var_os("SOP_LAND_CAPTURE").as_deref() == Some(std::ffi::OsStr::new("1"));
        let mut trial = Self {
            dir,
            id,
            input: [0; 32],
            capture,
        };
        if !trial
            .path(if capture { "allow" } else { "receipt" })
            .is_file()
        {
            return None;
        }
        // Bind the exact survey/build scope, local files including passages,
        // effective ground profile and ordered cooked inputs. Donors, mandatory capture
        // jobs, dynamic country and speculative upgrades are excluded upstream.
        let mut hash = Context::new(&SHA256);
        hash.update(b"land-worker-3");
        hash.update(&[u8::from(physics)]);
        hash.update(scope.as_bytes());
        hash.update(&digest);
        hash.update(&id.0.to_le_bytes());
        hash.update(&id.1.to_le_bytes());
        hash.update(&budget.prior_work.to_le_bytes());
        hash.update(
            format!(
                "{profile:?} {:?} {:?}",
                world.index.origin, world.index.tile
            )
            .as_bytes(),
        );
        for c in chunks {
            if cancel() {
                return None;
            }
            hash.update(
                format!(
                    "{:?}/{:?}/{:?}/{}",
                    c.role, c.material, c.visibility, c.double_sided
                )
                .as_bytes(),
            );
            for bytes in [
                bytemuck::cast_slice::<_, u8>(&c.vertices),
                bytemuck::cast_slice(&c.indices),
            ] {
                hash.update(&bytes.len().to_le_bytes());
                hash.update(bytes);
            }
        }
        trial.input.copy_from_slice(hash.finish().as_ref());
        Some(trial)
    }

    pub(crate) fn load(
        &self,
        world: &Arc<World>,
        digest: [u8; 32],
        budget: Budget,
        cancel: &dyn Fn() -> bool,
    ) -> Option<Prepared> {
        if self.capture || cancel() {
            return None;
        }
        let start = std::time::Instant::now();
        let mut header = [0u8; 2048];
        let mut file = File::open(self.path("receipt")).ok()?;
        let n = usize::try_from(file.metadata().ok()?.len()).ok()?;
        let bytes = header.get_mut(..n)?;
        file.read_exact(bytes).ok()?;
        if file.read(&mut [0]).ok()? != 0 {
            return None;
        }
        let pin = std::env::var(format!("SOP_LAND_PIN_{}_{}", self.id.0, self.id.1)).ok()?;
        if pin.len() != 64
            || !sha256(bytes).iter().enumerate().all(|(i, b)| {
                pin.get(2 * i..2 * i + 2)
                    .and_then(|s| u8::from_str_radix(s, 16).ok())
                    == Some(*b)
            })
        {
            return None;
        }
        let r: Receipt = serde_json::from_slice(bytes).ok()?;
        let detail = world.paved.as_ref().map_or(0, |p| p.stats.detail_work);
        if r.input != self.input
            || r.stats.prior_work != budget.prior_work
            || budget.prior_work < detail
            || budget.prior_work.checked_add(r.stats.work)? > WORK.checked_add(detail)?
            || r.stats.preparation_peak > budget.preparation_bytes
            || r.stats.bytes > budget.retained_bytes
            || !(record::HEADER..=record::LIMIT).contains(&r.len)
        {
            return None;
        }
        let peak = SCRATCH.checked_add(r.len)?.checked_add(r.stats.bytes)?;
        if peak > budget.preparation_bytes || cancel() {
            return None;
        }
        let mut file = File::open(self.path("sopland")).ok()?;
        if file.metadata().ok()?.len() != r.len as u64 {
            return None;
        }
        let mut packet = Vec::new();
        packet.try_reserve_exact(r.len).ok()?;
        if packet.capacity() != r.len {
            return None;
        }
        packet.resize(r.len, 0);
        for block in packet.chunks_mut(256 * 1024) {
            if cancel() {
                return None;
            }
            file.read_exact(block).ok()?;
        }
        if file.read(&mut [0]).ok()? != 0 {
            return None;
        }
        let parts = record::decode(&packet, self.id, digest, r.output, r.stats.bytes, cancel)?;
        let mut p = Prepared {
            world: Arc::downgrade(world),
            tile: self.id,
            source_digest: digest,
            parts,
            stats: r.stats,
        };
        if p.heap_bytes() > r.stats.bytes
            || p.parts.len() != r.stats.parts
            || p.parts
                .iter()
                .map(|part| part.indices.len() / 3)
                .sum::<usize>()
                != r.stats.triangles
            || cancel()
        {
            return None;
        }
        p.stats.bytes = p.heap_bytes();
        p.stats.preparation_limit = budget.preparation_bytes;
        p.stats.preparation_peak = peak.max(p.stats.preparation_peak);
        eprintln!(
            "land_trial hit {}_{} {} {}",
            self.id.0,
            self.id.1,
            r.len,
            start.elapsed().as_micros()
        );
        Some(p)
    }

    pub(crate) fn save(
        &self,
        p: &Prepared,
        budget: Budget,
        cancel: &dyn Fn() -> bool,
    ) -> Option<()> {
        if !self.capture || cancel() || self.path("receipt").exists() {
            return None;
        }
        let len = record::HEADER + p.parts.len() * 35 + p.gpu_bytes();
        if SCRATCH.checked_add(len)?.checked_add(p.heap_bytes())? > budget.preparation_bytes {
            return None;
        }
        let data = record::encode(p).ok()?;
        let receipt = serde_json::to_vec(&Receipt {
            input: self.input,
            output: sha256(&data),
            len: data.len(),
            stats: p.stats,
        })
        .ok()?;
        if receipt.len() > 2048 || cancel() {
            return None;
        }
        File::create_new(self.path("sopland"))
            .ok()?
            .write_all(&data)
            .ok()?;
        if cancel() {
            return None;
        }
        File::create_new(self.path("receipt"))
            .ok()?
            .write_all(&receipt)
            .ok()?;
        eprintln!(
            "land_trial saved {}_{} {}",
            self.id.0,
            self.id.1,
            data.len()
        );
        Some(())
    }
}
