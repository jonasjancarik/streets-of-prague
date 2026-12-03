//! Cold source geometry and atlas retained through device recreation.
use anyhow::Result;
use sop_render::furniture_bins::CanonicalBinAtlas;
use sop_world::{AssetSource, models::furniture_bins::PreparedBins};
use std::sync::Arc;

pub struct Prepared {
    pub model: Arc<PreparedBins>,
    pub benches:Arc<sop_world::models::furniture_benches::PreparedBenches>,
    pub atlas: CanonicalBinAtlas,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        self.benches.retained_bytes()+2*std::mem::size_of::<usize>()+self.model.retained_bytes()
            + 2 * std::mem::size_of::<usize>()
            + self.atlas.retained_bytes()
            + std::mem::size_of::<Self>()
    }
}
pub async fn prepare(assets: &impl AssetSource) -> Result<Prepared> {
    let encoded = assets.read("furniture-surfaces.webp").await?;
    Ok(Prepared {
        model: Arc::new(PreparedBins::prepare()?),
        benches:Arc::new(sop_world::models::furniture_benches::PreparedBenches::prepare()?),
        atlas: CanonicalBinAtlas::decode(&encoded)?,
    })
}
