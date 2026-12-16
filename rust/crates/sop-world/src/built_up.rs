//! Source TileWorld.builtUp scalar, before visual/ground filtering. Only the
//! owned outer ring counts: raised parts and holes are intentionally unchanged.
use crate::{MapIndex,TileMetadata,streaming::TileId};
use anyhow::{Context,Result,ensure};
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Receipt{tile:TileId,fraction:f64}
impl Receipt{
    fn eligible(index:&MapIndex,id:TileId)->bool{
        let original=index.tiles.iter().any(|t|t.first().copied().map(i64::from)==Some(i64::from(id.0))&&t.get(1).copied().map(i64::from)==Some(i64::from(id.1)));
        !original||index.countryside.as_ref().is_some_and(|c|c.tile_bounds(id).is_some())
    }
    /// Routing-only workers see the same Source JSON before full geometry.
    /// Borrow row slices and decode one building at a time; fund the complete
    /// bounded phase before any pointer-rich geometry is allocated.
    pub fn decode_metadata(index:&MapIndex,id:TileId,bytes:&[u8],available:usize)->Result<Option<Self>>{
        Self::decode_cancellable(index,id,bytes,available,&||false)
    }
    pub fn decode_cancellable(index:&MapIndex,id:TileId,bytes:&[u8],available:usize,cancel:&impl Fn()->bool)->Result<Option<Self>>{
        if !Self::eligible(index,id){return Ok(None);}
        ensure!(bytes.len()<=crate::navigation::METADATA_BYTES&&bytes.len()+65536<=available,"built-up metadata phase budget");
        #[derive(serde::Deserialize)]struct Header<'a>{i:i32,j:i32,r#box:[f64;4],#[serde(borrow)]buildings:&'a serde_json::value::RawValue}
        let header:Header<'_>=serde_json::from_slice(bytes)?;
        ensure!(TileId(header.i,header.j)==id,"built-up metadata tile identity");
        let bounds=index.tile_bounds(id).context("built-up authenticated tile bounds")?;
        ensure!(header.r#box.into_iter().zip(bounds).all(|(a,b)|a.is_finite()&&(a-b).abs()<0.02),"built-up metadata bounds");
        let mut area = 0.;
        crate::navigation::for_rows(header.buildings, |row| {
            ensure!(!cancel(), "built-up sampling cancelled");
            ensure!(row.get().len()*32 + bytes.len() + 65536 <= available,
                "built-up building scratch budget");
            let building: crate::bounded::Building = serde_json::from_str(row.get())?;
            if building.own { area += Self::area(&building)?; }
            Ok(())
        })?;
        Self::from_area(index,id,area).map(Some)
    }
    fn area(building:&crate::bounded::Building)->Result<f64>{
        let ring=building.rings.first().context("owned building outer ring absent")?;let mut sum=0.;
        for(i,p)in ring.iter().enumerate(){let q=ring[(i+1)%ring.len()];ensure!(p.iter().chain(q.iter()).all(|v|v.is_finite()),"built-up nonfinite ring");sum+=p[0]*q[1]-q[0]*p[1];}Ok(sum.abs()/2.)
    }
    fn from_area(index:&MapIndex,id:TileId,area:f64)->Result<Self>{
        ensure!(index.tile.is_finite()&&index.tile>0.,"built-up Source tile size");
        let fraction=area/(index.tile*index.tile);ensure!(fraction.is_finite()&&fraction>=0.,"built-up Source fraction");Ok(Self{tile:id,fraction})
    }
    pub fn prepare(index:&MapIndex,tile:&TileMetadata)->Result<Option<Self>>{
        let id=TileId(tile.i,tile.j);if !Self::eligible(index,id){return Ok(None);}
        let mut area=0.;for building in tile.buildings.iter().filter(|b|b.own){area+=Self::area(building)?;}
        Self::from_area(index,id,area).map(Some)
    }
    pub fn tile(self)->TileId{self.tile}
    pub fn fraction(self)->f64{self.fraction}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn source_owned_outer_area_keeps_holes_raised_parts_and_overlap()->Result<()>{
        let index:MapIndex=serde_json::from_value(serde_json::json!({"format":2,"area":"fixture","built":"real","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0]],"terrain":{"n":2,"step":10}}))?;
        let raw=serde_json::json!({"i":-1,"j":0,"box":[-10,0,0,10],"areas":{},"roads":{},"buildings":[{"own":true,"part":true,"minh":10,"rings":[[[-10,0],[0,0],[0,10],[-10,10]], [[-8,2],[-2,2],[-2,8],[-8,8]]]},{"own":true,"rings":[[[-10,0],[0,0],[0,10],[-10,10]]]},{"rings":[[[-10,0],[0,0],[0,10],[-10,10]]]}],"rails":[]});
        // Metadata decoding's normal membership guard is tested by actual data;
        // this fixture only exercises Source's scalar rule.
        let tile:TileMetadata=serde_json::from_value(raw)?;
        let r=Receipt::prepare(&index,&tile)?.unwrap();assert_eq!(r.fraction(),2.);assert_eq!(r.tile(),TileId(-1,0));Ok(())
    }
}
