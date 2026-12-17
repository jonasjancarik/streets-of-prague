//! Canonical source-version admission, distinct from generic CPU WebP probes.
//! Future GPU sky preparation must require this private qualified wrapper.
use crate::{
    canonical_hash::{digest, sha256},
    sky_textures::{BANK_BYTES, PreparedSkyTextures},
};
use anyhow::{Result, ensure};
pub const CANONICAL_PREPARATION_BUDGET: usize = 64 * 1024 * 1024;
pub struct CanonicalSkyVersion {
    id: &'static str,
    encoded_bytes: usize,
    original_sha256: [u8; 32],
    rgba_sha256: [u8; 32],
}
static SOURCE_VERSION: CanonicalSkyVersion = CanonicalSkyVersion {
    id: "three187-e0af0444-cloud-bank-v2",
    encoded_bytes: 1_457_216,
    original_sha256: digest(b"ca90c60929272f3d07e04244e7549f5febdba85f13fd6bdc9f9eb8cdd845635e"),
    rgba_sha256: digest(b"a0f0efd22b46f60cafb196acb39f5cd448756d6d64c38f7c7fcfab42030ce3df"),
};
impl CanonicalSkyVersion {
    pub fn id(&self) -> &'static str {
        self.id
    }
    pub fn encoded_bytes(&self) -> usize {
        self.encoded_bytes
    }
    pub fn original_sha256(&self) -> [u8; 32] {
        self.original_sha256
    }
    pub fn rgba_sha256(&self) -> [u8; 32] {
        self.rgba_sha256
    }
}
pub fn canonical_version() -> &'static CanonicalSkyVersion {
    &SOURCE_VERSION
}
/// Can only be built after encoded identity, structural/capability preflight and
/// pinned decoded RGBA identity all pass. No conversion from
/// unqualified PreparedSkyTextures, public fields, or caller-defined versions.
pub struct CanonicalSkyTextures {
    prepared: PreparedSkyTextures,
}
impl CanonicalSkyTextures {
    /// Allocation-free on success. Only the exact canonical byte payload may
    /// reach the decoder; header/length similarity cannot authorize replacements.
    pub fn validate_encoded(encoded: &[u8], max_texture_dimension_2d: u32) -> Result<()> {
        ensure!(
            encoded.len() == SOURCE_VERSION.encoded_bytes,
            "source cloud bank canonical encoded length differs"
        );
        PreparedSkyTextures::preflight(encoded, max_texture_dimension_2d)?;
        ensure!(
            sha256(encoded) == SOURCE_VERSION.original_sha256,
            "source cloud bank canonical encoded SHA256 differs"
        );
        Ok(())
    }
    pub fn decode(encoded: &[u8], max_texture_dimension_2d: u32) -> Result<Self> {
        Self::validate_encoded(encoded, max_texture_dimension_2d)?;
        let prepared = PreparedSkyTextures::decode(encoded, max_texture_dimension_2d)?;
        validate_output(prepared.bank_rgba(), &SOURCE_VERSION)?;
        Ok(Self { prepared })
    }
    pub fn version(&self) -> &'static CanonicalSkyVersion {
        &SOURCE_VERSION
    }
    pub fn bank_rgba(&self) -> &[u8] {
        self.prepared.bank_rgba()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        self.prepared.retained_cpu_bytes()
    }
    pub fn additional_texture_bytes(&self) -> usize {
        self.prepared.additional_texture_bytes()
    }
}
fn validate_output(rgba: &[u8], version: &CanonicalSkyVersion) -> Result<()> {
    ensure!(
        rgba.len() == BANK_BYTES,
        "canonical sky output byte length differs"
    );
    ensure!(
        sha256(rgba) == version.rgba_sha256,
        "canonical sky output differs from actual source GPU copy"
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_fingerprint_cannot_be_skipped_or_self_authorized() {
        assert!(validate_output(&[], &SOURCE_VERSION).is_err());
        let fake = vec![0; BANK_BYTES];
        assert!(validate_output(&fake, &SOURCE_VERSION).is_err());
    }
}
