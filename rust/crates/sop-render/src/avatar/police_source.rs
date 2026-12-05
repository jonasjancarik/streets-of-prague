//! Cold admission only. Source uniform bytes authenticate each actual donor;
//! the already sealed ModelIdentity serves all later frame/owner checks.
use anyhow::{Result,ensure};
use sop_world::models::avatar::AvatarSource;
const HASHES:[[u8;32];2]=[
    [0x5b,0x16,0x1f,0x33,0x18,0x10,0x63,0x68,0xa2,0x3a,0x17,0x8f,0xf1,0x83,0x48,0x0b,0xb7,0xd6,0x5b,0xf0,0x75,0x04,0x57,0x58,0x57,0x10,0x14,0x55,0xa7,0x13,0x61,0x22],
    [0xaf,0x53,0xb8,0x1d,0x09,0xa6,0x73,0xa6,0x08,0xd0,0x94,0x31,0x38,0xa2,0x4c,0x61,0x04,0xa0,0xf9,0x1a,0x35,0x95,0x0b,0x78,0xb8,0x27,0x19,0xc6,0xa1,0xf9,0x5f,0x71],
];
pub(super) fn member(source:&AvatarSource)->Result<usize>{
    let (member,name)=match source.choice.index(){
        10=>(0,"police-male-adult-10"),
        2=>(1,"uniform-female-adult-05"),
        _=>anyhow::bail!("actual Source police donor required"),
    };
    let image=source.images.iter().position(|im|im.name==name)
        .ok_or_else(||anyhow::anyhow!("actual Source police uniform required"))?;
    let im=&source.images[image];
    ensure!(sop_world::asset_hash::sha256(&im.encoded)==HASHES[member],"Source police uniform input changed");
    ensure!(source.materials.iter().filter(|m|m.name.ends_with("_body")&&m.color_image==image).count()==1,"Source police uniform body material");
    Ok(member)
}
