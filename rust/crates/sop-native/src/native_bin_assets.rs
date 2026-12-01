//! Cold source geometry and atlas retained through device recreation.
use anyhow::Result;
use sop_render::furniture_bins::CanonicalBinAtlas;
use sop_world::{AssetSource, models::furniture_bins::PreparedBins};

pub struct Prepared {
    pub model: PreparedBins,
    pub atlas: CanonicalBinAtlas,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        self.model.retained_bytes() + self.atlas.retained_bytes() + std::mem::size_of::<Self>()
    }
}
pub async fn prepare(assets: &impl AssetSource) -> Result<Prepared> {
    let encoded = assets.read("furniture-surfaces.webp").await?;
    Ok(Prepared {
        model: PreparedBins::prepare()?,
        atlas: CanonicalBinAtlas::decode(&encoded)?,
    })
}
