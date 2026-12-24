//! One cold Source withPatches result shared by sound, ground, land and trees.
//! No retained World state or alternate geometry/clock authority.
use super::{SoundTile, Polygon};
use crate::{TileMetadata, bounded::World, streaming::{TileId, checked_bytes}};
use anyhow::{Result, ensure};
use std::{collections::BTreeMap,mem::size_of,sync::{Arc,Weak}};
const KEYS:[&str;5]=["square","worn","pool","plot_dry","plot_lush"];
pub(crate) fn group_bytes(polys:&Vec<Polygon>)->Result<usize>{
    checked_bytes([polys.capacity()*size_of::<Polygon>(),polys.iter().map(|p|p.capacity()*size_of::<Vec<[f64;2]>>()+p.iter().map(|r|r.capacity()*16).sum::<usize>()).sum()])
}
pub(crate) fn areas_bytes(areas:&BTreeMap<String,Vec<Polygon>>)->Result<usize>{
    checked_bytes(areas.iter().map(|(key,p)|group_bytes(p).and_then(|n|checked_bytes([n,key.capacity(),96]))).collect::<Result<Vec<_>>>()?)
}
pub(crate) struct Receipt {
    tile:TileId,
    index:Weak<crate::MapIndex>,
    bounds:[f64;4],
    digest:[u8;32],
    pub(crate) added_bytes:usize,
    pub(crate) preparation_peak:usize,
}
impl Receipt {
    pub(crate) fn apply(sound:&mut SoundTile,tile:&mut TileMetadata,index:&Arc<crate::MapIndex>,raw:&[u8],budget:usize,sources:&crate::tile_sources::TileSources)->Result<Self>{
        ensure!(sound.r#box==tile.r#box,"effective patches Source box differs");
        sound.validate()?;
        let memorial=crate::tile_sources::memorial::apply(sources.memorial_center(TileId(tile.i,tile.j)),sources.manifest_digest(),sound,tile,index,raw,budget)?;
        // tiles.ts adds strips before withPatches. Keep the same square group
        // for drawn paving, walking sounds, and the vegetation exclusion.
        // Steps sound on a petrol station's yard as on any asphalt (fuel_canopies.rs).
        if !tile.canopies.is_empty()&&let Some(yards)=tile.areas.get("square_asphalt"){sound.areas.insert("square_asphalt".into(),yards.clone());}
        let solid_bytes=if tile.ipr.is_some(){group_bytes(&tile.solid)?}else{0};
        ensure!(memorial.peak+solid_bytes<=budget,"frontage solid preparation");
        if solid_bytes>0{sound.solid=tile.solid.clone();sound.validate()?;}
        let (strips,street_index)=super::footing::frontage(sound,budget-memorial.peak-solid_bytes)?;
        let paved=!strips.is_empty();
        if paved{sound.areas.entry("square".into()).or_default().extend(strips);}
        let groups=checked_bytes(KEYS.iter().filter_map(|key|sound.areas.get(*key)).map(group_bytes).collect::<Result<Vec<_>>>()?)?;
        let patches=checked_bytes([sound.patches.paving.as_ref(),sound.patches.bed.as_ref(),sound.patches.pool.as_ref()].into_iter().flatten().map(group_bytes).collect::<Result<Vec<_>>>()?)?;
        // Preflight Vec growth, plot-ring copies, all possible authored patios,
        // and the existing Source building-id lookup BEFORE generating them.
        let plots=checked_bytes([sound.plots.iter().map(|p|p.ring.capacity()*16).sum(),sound.plots.len()*512])?;
        let peak=checked_bytes([memorial.peak,solid_bytes,street_index,checked_bytes([groups,patches,plots,512])?.checked_mul(4).ok_or_else(||anyhow::anyhow!("effective patches growth overflow"))?,sound.buildings.len()*96,size_of::<Self>()])?;
        ensure!(peak<=budget,"effective patches actual remaining input phase");
        let mut changed=sound.apply_patches()?;
        changed[0]|=paved;
        let mut added_bytes=checked_bytes([size_of::<Self>(),memorial.retained])?;
        for (i,key) in KEYS.iter().enumerate(){
            if !changed[i]{continue;}
            let polys=sound.areas.get(*key).expect("Source changed group exists");
            added_bytes=checked_bytes([added_bytes,group_bytes(polys)?,key.len(),96])?;
            ensure!(added_bytes<=peak,"effective patches retained metadata exceeds admitted cold envelope");
            tile.areas.insert((*key).into(),polys.clone());
        }
        Ok(Self{tile:TileId(tile.i,tile.j),index:Arc::downgrade(index),bounds:tile.r#box,digest:crate::asset_hash::sha256(raw),added_bytes,preparation_peak:peak})
    }
    pub(crate) fn check(&self,world:&World,raw:&[u8])->Result<()>{
        ensure!(self.index.as_ptr()==Arc::as_ptr(&world.index)&&world.tiles.len()==1&&self.tile==TileId(world.tiles[0].metadata.i,world.tiles[0].metadata.j)&&self.bounds==world.bounds&&self.digest==crate::asset_hash::sha256(raw),"effective patches actual Source/world identity differs");
        Ok(())
    }
}
