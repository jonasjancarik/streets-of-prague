//! Development-only Protomaps daily build. The host checks a strong ETag,
//! the object length and the dated name on every HTTPS range. These bytes
//! never enter the shipped Central Bohemia content-addressed chunk cache.
use super::{Entry, Header, Opened, RANGE_LIMIT, directory_limited, gunzip_limited};
use anyhow::{Result, ensure};
use crate::asset_hash::sha256;
use std::sync::Arc;

#[derive(Debug)]
pub struct Daily {
    key: String,
    etag: String,
    header: Header,
    root: Vec<Entry>,
    digest: [u8; 32],
    header_digest: [u8; 32],
    metadata_digest: [u8; 32],
    attribution: String,
}

pub fn dated_key(key: &str) -> bool {
    key.strip_suffix(".pmtiles").is_some_and(|s| s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()))
}

pub fn strong_tag(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    (3..=256).contains(&bytes.len()) && bytes[0] == b'"' && bytes[bytes.len()-1] == b'"'
        && bytes[1..bytes.len()-1].iter().all(|&b| b.is_ascii_graphic() && b != b'"')
}

impl Daily {
    pub(super) fn digest(&self) -> [u8; 32] {self.digest}
    pub fn key(&self) -> &str { &self.key }
    pub fn etag(&self) -> &str { &self.etag }
    pub fn attribution(&self) -> &str { &self.attribution }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + 2 * size_of::<usize>() + self.key.capacity() + self.etag.capacity()
            + self.attribution.capacity() + self.root.capacity() * size_of::<Entry>()
    }

    /// The caller obtains all three ranges from the same object. Include
    /// attribution and root bytes in the map identity across device rebinds.
    pub fn open(key: &str, tag: &str, bytes: u64, raw: &[u8], metadata: &[u8], directory: &[u8]) -> Result<Opened> {
        ensure!(dated_key(key) && strong_tag(tag), "daily archive key or strong ETag");
        let header = Header::decode(raw, bytes)?;
        ensure!(header.metadata[1] == metadata.len() as u64 && header.root[1] == directory.len() as u64,
            "daily archive metadata or directory length changed");
        #[derive(serde::Deserialize)]
        struct Metadata { attribution: Option<String> }
        let decoded = gunzip_limited(metadata, RANGE_LIMIT)?;
        let metadata_digest = sha256(&decoded);
        let info: Metadata = serde_json::from_slice(&decoded)?;
        drop(decoded);
        let attribution = info.attribution.filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Protomaps / © OpenStreetMap contributors".to_owned());
        ensure!(attribution.len() <= 8192, "daily archive attribution bound");
        let root = directory_limited(directory, 6 * 1024 * 1024)?;
        ensure!(!root.is_empty(), "empty daily archive root");
        let header_digest = sha256(raw);
        let digest = sha256(&[
            b"Protomaps daily v1\0".as_slice(), key.as_bytes(), tag.as_bytes(),
            &bytes.to_le_bytes(), &header_digest, &metadata_digest, &sha256(directory),
        ].concat());
        let daily = Self {key:key.to_owned(), etag:tag.to_owned(), header:header.clone(), root, digest,
            header_digest, metadata_digest, attribution};
        Ok(Opened {header, digest, daily:Some(Arc::new(daily))})
    }

    pub(super) fn reader<S: super::Source>(&self, source:S, available:usize) -> Result<super::Reader<S>> {
        ensure!(!source.cancelled() && self.root.len() * size_of::<Entry>() + 8192 <= available,
            "daily root admission or cancellation");
        Ok(super::Reader {
            header: self.header.clone(),
            identity: super::Identity {bytes:self.header.bytes, chunk_bytes:0, digest:self.digest,
                header_digest:self.header_digest, metadata_digest:self.metadata_digest, chunks:Vec::new()},
            source, root:self.root.clone(), chunks:std::collections::VecDeque::with_capacity(4),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_dated_keys_and_single_strong_validators() {
        assert!(dated_key("20261216.pmtiles"));
        for bad in ["../20261216.pmtiles","2026121.pmtiles","20261216.pmtiles?x","20261216Xpmtiles"] {
            assert!(!dated_key(bad));
        }
        assert!(strong_tag("\"af41-89\""));
        for bad in ["", "W/\"abc\"", "\"\"", "*", "\"a\",\"b\"", "\"a\nb\""] {
            assert!(!strong_tag(bad));
        }
    }
}
