//! PMTiles v3 range/directory rules from the actual installed pmtiles 4.5.0.
//! Parsing never grants source identity: the host authenticates each returned range.
use anyhow::{Context, Result, ensure};
use std::io::Read;
pub const RANGE_LIMIT: usize = 4 * 1024 * 1024;
pub const DECODE_LIMIT: usize = 16 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub bytes: u64,
    pub root: [u64; 2],
    pub metadata: [u64; 2],
    pub leaves: [u64; 2],
    pub data: [u64; 2],
    pub zoom: [u8; 2],
    pub bbox: [f64; 4],
}
impl Header {
    pub fn decode(b: &[u8], bytes: u64) -> Result<Self> {
        ensure!(
            b.len() == 127
                && b.starts_with(b"PMTiles\x03")
                && b[97] == 2
                && b[98] == 2
                && b[99] == 1,
            "Source PMTiles v3 gzip/MVT header"
        );
        let u = |n| u64::from_le_bytes(b[n..n + 8].try_into().unwrap());
        let bbox = std::array::from_fn(|a| {
            f64::from(i32::from_le_bytes(
                b[102 + 4 * a..106 + 4 * a].try_into().unwrap(),
            )) / 1e7
        });
        let h = Self {
            bytes,
            root: [u(8), u(16)],
            metadata: [u(24), u(32)],
            leaves: [u(40), u(48)],
            data: [u(56), u(64)],
            zoom: [b[100], b[101]],
            bbox,
        };
        ensure!(
            h.zoom[0] <= h.zoom[1] && h.zoom[1] <= 26 && bbox[0] < bbox[2] && bbox[1] < bbox[3],
            "Source PMTiles geographic/zoom domain"
        );
        for [start, len] in [h.root, h.metadata, h.leaves, h.data] {
            ensure!(
                start >= 127 && start.checked_add(len).is_some_and(|n| n <= bytes),
                "Source PMTiles section bounds"
            );
        }
        ensure!(
            h.root[1] > 0 && h.root[1] <= RANGE_LIMIT as u64 && h.metadata[1] <= RANGE_LIMIT as u64,
            "Source PMTiles initial range bounds"
        );
        Ok(h)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub id: u64,
    pub offset: u64,
    pub length: u64,
    pub run: u64,
}
pub fn varint(b: &[u8], pos: &mut usize) -> Result<u64> {
    let mut n = 0u64;
    for shift in (0..70).step_by(7) {
        let v = *b.get(*pos).context("truncated PMTiles/PBF varint")?;
        *pos += 1;
        ensure!(shift < 63 || v < 2, "PMTiles/PBF varint overflow");
        n |= u64::from(v & 127) << shift;
        if v < 128 {
            return Ok(n);
        }
    }
    anyhow::bail!("PMTiles/PBF varint overflow")
}
pub fn gunzip(b: &[u8]) -> Result<Vec<u8>> {
    gunzip_limited(b, DECODE_LIMIT)
}
pub fn gunzip_limited(b: &[u8], available: usize) -> Result<Vec<u8>> {
    ensure!(
        (18..=RANGE_LIMIT).contains(&b.len()),
        "country compressed input bound"
    );
    let declared = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap()) as usize;
    ensure!(
        declared <= DECODE_LIMIT
            && declared
                .checked_add(256 * 1024)
                .is_some_and(|n| n <= available),
        "country gzip phase before allocation"
    );
    let mut out = vec![0; declared];
    let mut decoder = flate2::read::GzDecoder::new(b);
    decoder.read_exact(&mut out)?;
    let mut end = [0; 1];
    ensure!(
        decoder.read(&mut end)? == 0,
        "country gzip declared complete output"
    );
    Ok(out)
}
pub fn directory(encoded: &[u8]) -> Result<Vec<Entry>> {
    directory_limited(encoded, super::memory::WORKING_BYTES)
}
pub fn directory_limited(encoded: &[u8], available: usize) -> Result<Vec<Entry>> {
    let b = gunzip_limited(encoded, available)?;
    let mut pos = 0;
    let count = usize::try_from(varint(&b, &mut pos)?)?;
    ensure!(count <= 131072, "country directory entry bound");
    ensure!(
        b.capacity()
            .checked_add(count * std::mem::size_of::<Entry>())
            .and_then(|n| n.checked_add(256 * 1024))
            .is_some_and(|n| n <= available),
        "country directory phase before allocation"
    );
    let mut out = Vec::with_capacity(count);
    let mut id = 0u64;
    for _ in 0..count {
        id = id
            .checked_add(varint(&b, &mut pos)?)
            .context("country directory tile overflow")?;
        out.push(Entry {
            id,
            offset: 0,
            length: 0,
            run: 1,
        });
    }
    for e in &mut out {
        e.run = varint(&b, &mut pos)?;
    }
    for e in &mut out {
        e.length = varint(&b, &mut pos)?;
        ensure!(
            e.length > 0 && e.length <= RANGE_LIMIT as u64,
            "country directory payload bound"
        );
    }
    for i in 0..count {
        let v = varint(&b, &mut pos)?;
        out[i].offset = if v == 0 && i > 0 {
            out[i - 1]
                .offset
                .checked_add(out[i - 1].length)
                .context("country directory offset overflow")?
        } else {
            v.checked_sub(1).context("country directory first offset")?
        };
    }
    ensure!(
        pos == b.len() && out.windows(2).all(|p| p[0].id < p[1].id),
        "country directory ordering/trailing data"
    );
    Ok(out)
}
pub fn entry(entries: &[Entry], id: u64) -> Option<Entry> {
    let at = entries.partition_point(|e| e.id <= id).checked_sub(1)?;
    let e = entries[at];
    (e.run == 0 || id - e.id < e.run).then_some(e)
}
pub fn tile_id(z: u8, x: u32, y: u32) -> Result<u64> {
    ensure!(
        z <= 26 && x < (1u32 << z) && y < (1u32 << z),
        "Source PMTiles z/x/y"
    );
    let mut result = ((1u64 << (2 * z)) - 1) / 3;
    let (mut tx, mut ty) = (i64::from(x), i64::from(y));
    for a in (0..z).rev() {
        let s = 1i64 << a;
        let rx = tx & s;
        let ry = ty & s;
        result += (((3 * rx) ^ ry) as u64) << a;
        if ry == 0 {
            if rx != 0 {
                (tx, ty) = (s - 1 - ty, s - 1 - tx);
            } else {
                std::mem::swap(&mut tx, &mut ty);
            }
        }
    }
    Ok(result)
}

/// Exact actual archive content; no unsealed future tile range is accepted.
pub struct Identity {
    pub bytes: u64,
    pub chunk_bytes: usize,
    pub digest: [u8; 32],
    pub header_digest: [u8; 32],
    pub metadata_digest: [u8; 32],
    chunks: Vec<[u8; 32]>,
}
impl Identity {
    pub fn embedded() -> Result<Self> {
        #[derive(serde::Deserialize)]
        struct Encoded {
            version: u32,
            bytes: u64,
            chunk_bytes: usize,
            sha256: String,
            header_sha256: String,
            metadata_sha256: String,
            chunks: Vec<String>,
        }
        fn digest(s: &str) -> Result<[u8; 32]> {
            ensure!(s.len() == 64 && s.is_ascii(), "country archive digest");
            let mut out = [0; 32];
            for (i, b) in out.iter_mut().enumerate() {
                *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)?;
            }
            Ok(out)
        }
        let e: Encoded = serde_json::from_slice(include_bytes!(
            "../../../../assets/countryside-archive-v1.json"
        ))?;
        ensure!(
            e.version == 1
                && e.chunk_bytes == 1024 * 1024
                && e.bytes >= 127
                && e.chunks.len() == e.bytes.div_ceil(e.chunk_bytes as u64) as usize
                && e.chunks.len() <= 1024,
            "country immutable archive chunk domain"
        );
        Ok(Self {
            bytes: e.bytes,
            chunk_bytes: e.chunk_bytes,
            digest: digest(&e.sha256)?,
            header_digest: digest(&e.header_sha256)?,
            metadata_digest: digest(&e.metadata_sha256)?,
            chunks: e.chunks.iter().map(|s| digest(s)).collect::<Result<_>>()?,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.chunks.capacity() * 32
    }
}
pub mod daily;
pub use daily::Daily;
mod shared;
pub use shared::SharedChunks;
pub trait Source {
    fn daily(&self) -> Option<&std::sync::Arc<Daily>> { None }
    fn shared_chunks(&self) -> Option<&SharedChunks> { None }
    fn range(
        &self,
        offset: u64,
        length: usize,
    ) -> impl std::future::Future<Output = Result<Vec<u8>>>;
    fn cancelled(&self) -> bool;
}
/// Four local chunks per generation job. An optional separately paid cache
/// retains verified bytes across readers of the same immutable archive.
pub struct Reader<S> {
    pub header: Header,
    pub identity: Identity,
    source: S,
    chunks: std::collections::VecDeque<(usize, Vec<u8>)>,
    root: Vec<Entry>,
}
impl<S: Source> Reader<S> {
    pub async fn open(source: S) -> Result<Self> {
        Self::open_limited(source, super::memory::WORKING_BYTES).await
    }
    pub async fn open_limited(source: S, available: usize) -> Result<Self> {
        ensure!(
            available >= 4 * 1024 * 1024,
            "country authenticated archive cold phase allowance"
        );
        if let Some(daily) = source.daily().cloned() {
            return daily.reader(source, available);
        }
        let identity = Identity::embedded()?;
        let mut chunks = std::collections::VecDeque::with_capacity(4);
        let h = Self::read(&source, &identity, &mut chunks, 0, 127).await?;
        ensure!(
            crate::asset_hash::sha256(&h) == identity.header_digest,
            "actual archive header changed"
        );
        let header = Header::decode(&h, identity.bytes)?;
        let m = Self::read(
            &source,
            &identity,
            &mut chunks,
            header.metadata[0],
            header.metadata[1] as usize,
        )
        .await?;
        let live = identity.retained_bytes()
            + chunks.iter().map(|(_, b)| b.capacity()).sum::<usize>()
            + m.capacity()
            + 8192;
        let metadata = gunzip_limited(&m, available.saturating_sub(live))?;
        ensure!(
            crate::asset_hash::sha256(&metadata) == identity.metadata_digest,
            "actual archive Source attribution/version changed"
        );
        drop(metadata);
        drop(m);
        let b = Self::read(
            &source,
            &identity,
            &mut chunks,
            header.root[0],
            header.root[1] as usize,
        )
        .await?;
        let live = identity.retained_bytes()
            + chunks.iter().map(|(_, b)| b.capacity()).sum::<usize>()
            + b.capacity()
            + 8192;
        let root = directory_limited(&b, available.saturating_sub(live))?;
        Ok(Self {
            header,
            identity,
            source,
            chunks,
            root,
        })
    }
    async fn read(
        source: &S,
        identity: &Identity,
        chunks: &mut std::collections::VecDeque<(usize, Vec<u8>)>,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>> {
        ensure!(!source.cancelled(), "country range cancelled");
        ensure!(
            length > 0
                && length <= RANGE_LIMIT
                && offset
                    .checked_add(length as u64)
                    .is_some_and(|end| end <= identity.bytes),
            "authenticated country range bounds"
        );
        if let Some(daily) = source.daily() {
            ensure!(daily.digest() == identity.digest && identity.chunk_bytes == 0,
                "daily country range identity changed");
            let bytes = source.range(offset, length).await?;
            ensure!(!source.cancelled() && bytes.len() == length, "daily range length or cancellation");
            return Ok(bytes);
        }
        ensure!(identity.chunk_bytes > 0, "missing immutable country archive identity");
        let mut out = Vec::with_capacity(length);
        let mut at = offset;
        while out.len() < length {
            ensure!(!source.cancelled(), "country range cancelled");
            let key = (at / identity.chunk_bytes as u64) as usize;
            if let Some(old) = chunks.iter().position(|(id, _)| *id == key) {
                let c = chunks.remove(old).unwrap();
                chunks.push_back(c);
            } else {
                // Evict before allocation: no old+next fifth chunk escapes this owner.
                if chunks.len() == 4 {
                    chunks.pop_front();
                }
                let start = key as u64 * identity.chunk_bytes as u64;
                let n = (identity.bytes - start).min(identity.chunk_bytes as u64) as usize;
                let digest = identity.chunks[key];
                let b = if let Some(hit) = source.shared_chunks().and_then(|c| c.get(digest,n)) {
                    hit
                } else {
                    let b = source.range(start, n).await?;
                    ensure!(
                        !source.cancelled()
                            && b.len() == n
                            && crate::asset_hash::sha256(&b) == digest,
                        "actual country archive chunk changed/cancelled"
                    );
                    if let Some(c) = source.shared_chunks() { c.remember(digest,&b); }
                    b
                };
                ensure!(!source.cancelled(), "country range cancelled");
                chunks.push_back((key, b));
            }
            let b = &chunks.back().unwrap().1;
            let begin = (at % identity.chunk_bytes as u64) as usize;
            let n = (length - out.len()).min(b.len() - begin);
            out.extend_from_slice(&b[begin..begin + n]);
            at += n as u64;
        }
        Ok(out)
    }
    pub async fn vector(&mut self, z: u8, x: u32, y: u32) -> Result<Option<Vec<u8>>> {
        self.vector_limited(z, x, y, super::memory::WORKING_BYTES)
            .await
    }
    pub async fn vector_limited(
        &mut self,
        z: u8,
        x: u32,
        y: u32,
        available: usize,
    ) -> Result<Option<Vec<u8>>> {
        if z < self.header.zoom[0] || z > self.header.zoom[1] {
            return Ok(None);
        }
        let id = tile_id(z, x, y)?;
        let mut found = entry(&self.root, id);
        for _ in 0..4 {
            let Some(e) = found else {
                return Ok(None);
            };
            let section = if e.run == 0 {
                self.header.leaves
            } else {
                self.header.data
            };
            ensure!(
                e.offset
                    .checked_add(e.length)
                    .is_some_and(|end| end <= section[1]),
                "country directory section escape"
            );
            ensure!(
                self.retained_bytes()
                    .checked_add(e.length as usize)
                    .and_then(|n| n.checked_add(1024 * 1024))
                    .is_some_and(|n| n <= available),
                "country archive range before allocation"
            );
            let b = Self::read(
                &self.source,
                &self.identity,
                &mut self.chunks,
                section[0] + e.offset,
                e.length as usize,
            )
            .await?;
            if e.run != 0 {
                return Ok(Some(gunzip_limited(
                    &b,
                    available.saturating_sub(self.retained_bytes() + b.capacity()),
                )?));
            }
            found = entry(
                &directory_limited(
                    &b,
                    available.saturating_sub(self.retained_bytes() + b.capacity()),
                )?,
                id,
            );
        }
        anyhow::bail!("country PMTiles directory depth")
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.identity.retained_bytes()
            - std::mem::size_of::<Identity>()
            + self.root.capacity() * std::mem::size_of::<Entry>()
            + self.chunks.capacity() * std::mem::size_of::<(usize, Vec<u8>)>()
            + self.chunks.iter().map(|(_, b)| b.capacity()).sum::<usize>()
    }
}

impl<S: Source> Source for std::sync::Arc<S> {
    fn daily(&self) -> Option<&std::sync::Arc<Daily>> { (**self).daily() }
    fn shared_chunks(&self) -> Option<&SharedChunks> { (**self).shared_chunks() }
    async fn range(&self, offset: u64, length: usize) -> Result<Vec<u8>> {
        (**self).range(offset, length).await
    }
    fn cancelled(&self) -> bool {
        (**self).cancelled()
    }
}

/// Issued only after the actual immutable archive header, metadata and root ranges
/// have been authenticated. A country extent cannot be forged from loose bounds.
#[derive(Clone, Debug)]
pub struct Opened {
    pub(super) daily: Option<std::sync::Arc<Daily>>,
    header: Header,
    digest: [u8; 32],
}
impl Opened {
    pub fn header(&self) -> &Header {
        &self.header
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
}
impl<S: Source> Reader<S> {
    pub fn opened(&self) -> Opened {
        Opened {
            daily: self.source.daily().cloned(),
            header: self.header.clone(),
            digest: self.identity.digest,
        }
    }
}
