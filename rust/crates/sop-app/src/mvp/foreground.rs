//! One explicit preparation contract and existing Source character catalogue.
use anyhow::{Context, Result};
use sop_world::{
    AssetSource,
    models::avatar::{
        AvatarAppearance, AvatarChoice, AvatarLook, AvatarWardrobe, PreparedAvatar, source_outfit,
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundRequest {
    PortableCanonical,
    Detailed { character: u8 },
}
/// The player's appearance for `character`, exactly as Source dresses it:
/// the Walker's own fixed Figures look (people.ts, `Look::SOURCE_SELF`) and
/// the close avatar's colourway avatarDyes.outfit(body, those colours)
/// (rocketbox.ts dress). Source keeps no appearance preference or save key;
/// nothing is read or written here and no RNG is drawn.
pub fn source_self_appearance(choice: AvatarChoice) -> Result<AvatarAppearance> {
    let walker = sop_core::crowd::Look::SOURCE_SELF;
    let look = AvatarLook::from_hex(walker.hex, walker.sleeves)?;
    let outfit = source_outfit(&AvatarWardrobe::prepare(choice)?.matching, look);
    Ok(AvatarAppearance {
        look: Some(look),
        outfit,
    })
}
/// The chosen Source body, dressed as Source dresses the player
/// ([`source_self_appearance`]).
pub async fn prepare_character<A: AssetSource>(
    assets: &A,
    character: u8,
) -> Result<PreparedAvatar> {
    let choice = AvatarChoice::new(character)?;
    let appearance = source_self_appearance(choice)?;
    PreparedAvatar::prepare(
        choice,
        &assets
            .read(&format!("rocketbox/{}.glb", choice.id()))
            .await?,
        &assets.read("rocketbox/clips.bin").await?,
        &assets.read("rocketbox/actions.bin").await?,
        appearance,
    )
    .context("Source detailed foreground avatar")
}
