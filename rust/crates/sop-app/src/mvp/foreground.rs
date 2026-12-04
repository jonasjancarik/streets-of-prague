//! One explicit preparation contract and existing Source character catalogue.
use anyhow::{Context, Result};
use sop_world::{
    AssetSource,
    models::avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundRequest {
    PortableCanonical,
    Detailed { character: u8 },
}
/// Body selection only. Stored custom looks/outfits remain separately required;
/// this helper neither rewrites preferences nor discards opaque Source fields.
pub async fn prepare_character<A: AssetSource>(
    assets: &A,
    character: u8,
) -> Result<PreparedAvatar> {
    let choice = AvatarChoice::new(character)?;
    PreparedAvatar::prepare(
        choice,
        &assets
            .read(&format!("rocketbox/{}.glb", choice.id()))
            .await?,
        &assets.read("rocketbox/clips.bin").await?,
        &assets.read("rocketbox/actions.bin").await?,
        AvatarAppearance {
            look: None,
            outfit: 0,
        },
    )
    .context("Source detailed foreground avatar")
}
