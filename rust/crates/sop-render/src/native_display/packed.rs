//! Static BC3 uploads in art-sheet order, then layer and mip order.
//! No file-controlled offsets or dimensions. Live lettering stays separate.
use super::{fronts, layers};
use anyhow::{Result, ensure};
use sop_world::asset_hash::sha256;

pub struct ShopTextures(Vec<u8>);

impl ShopTextures {
    pub const FILE: &str = "shop-textures-v1.bc3";
    pub const BYTES: usize = fronts::PACKED_BYTES + layers::GPU_BYTES as usize;

    // Pin both embedded originals and their exact upload bytes. Changing a
    // sheet invalidates an old package even before a new one is published.
    const PIN: [u8; 32] = [
        139, 122, 159, 25, 225, 117, 78, 184, 232, 13, 209, 49, 204, 162, 208, 201, 48, 144, 123,
        32, 129, 45, 118, 246, 14, 198, 251, 13, 7, 168, 146, 189,
    ];

    fn fingerprint(bytes: &[u8]) -> [u8; 32] {
        sha256(&[sha256(fronts::SHEET), sha256(layers::SHEET), sha256(bytes)].concat())
    }

    pub fn decode(bytes: Vec<u8>) -> Result<Self> {
        ensure!(bytes.len() == Self::BYTES, "shop texture length");
        ensure!(
            Self::fingerprint(&bytes) == Self::PIN,
            "shop texture revision"
        );
        Ok(Self(bytes))
    }

    pub(super) fn fronts(&self) -> &[u8] {
        &self.0[..fronts::PACKED_BYTES]
    }

    pub(super) fn layers(&self) -> &[u8] {
        &self.0[fronts::PACKED_BYTES..]
    }

    /// Run the production packing path offline, without a device or map.
    pub fn bake() -> Result<Vec<u8>> {
        let mut bytes = Vec::with_capacity(Self::BYTES);
        fronts::mips(true, None, |_, _, _, data| bytes.extend_from_slice(data));
        layers::mips(true, None, |_, _, _, data| bytes.extend_from_slice(data));
        ensure!(bytes.len() == Self::BYTES, "shop texture layout");
        let hash = Self::fingerprint(&bytes);
        ensure!(
            hash == Self::PIN,
            "shop texture fingerprint changed to {hash:?}"
        );
        Ok(bytes)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn replay_matches_every_live_bc3_upload() -> Result<()> {
        let packed = ShopTextures::decode(ShopTextures::bake()?)?;
        let uploads = |source: Option<&ShopTextures>| {
            let mut rows = Vec::new();
            fronts::mips(
                true,
                source.map(ShopTextures::fronts),
                |level, w, h, data| {
                    rows.push((None, level, w, h, sha256(data)));
                },
            );
            layers::mips(
                true,
                source.map(ShopTextures::layers),
                |layer, level, side, data| {
                    rows.push((Some(layer), level, side, side, sha256(data)));
                },
            );
            rows
        };
        let replay = uploads(Some(&packed));
        assert_eq!(replay.len(), 5 + 25 * 9);
        assert_eq!(replay, uploads(None));
        let mut bytes = packed.0;
        bytes[fronts::PACKED_BYTES] ^= 1;
        assert!(ShopTextures::decode(bytes).is_err());
        assert!(ShopTextures::decode(Vec::new()).is_err());
        Ok(())
    }
}
