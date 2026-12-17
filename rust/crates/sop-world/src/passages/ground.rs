use super::*;
impl Prepared{
    pub(super) fn ground_check(&self,world:&World,coverage:&[crate::native_wires::Coverage])->Result<(Vec<TileId>,Vec<TileId>)>{
        ensure!(world.tiles.len()==1&&[world.tiles[0].metadata.i,world.tiles[0].metadata.j]==self.tile&&coverage.len()<=8,"passage support world/coverage owner");
        if let Some(p)=&self.packed{p.support(world)?;}
        let mut missing=Vec::new();
        let mut required=Vec::new();
        for &[x,y,h]in &self.ground_samples{
            // The upstream worker receives only tile.source.ground, including
            // for extended strips. Keep the prior banks' neighbor contract.
            if matches!(self.format.as_str(),"source_passages_v4"|"source_passages_v5") {
                let actual=world.capture_height(x,y);
                ensure!((actual-h).abs()<0.001,"passage worker ground differs at [{x},{y}]: actual={actual} prepared={h} kerb_drop={}", world.tram_depth(x, y, false));
                continue;
            }
            // Same floor-selected home tile as Source groundAt, including exact
            // shared edges. A clamped home sampler is never neighbor readiness.
            let i=((x+world.index.origin[0])/world.index.tile).floor();let j=((y+world.index.origin[1])/world.index.tile).floor();
            ensure!(i>=f64::from(i32::MIN)&&j>=f64::from(i32::MIN)&&i<=f64::from(i32::MAX)&&j<=f64::from(i32::MAX),"passage signed ground coordinate");
            let id=TileId(i as i32,j as i32);ensure!(world.index.contains_tile(id),"passage ground outside actual map");
            ensure!(id.0.abs_diff(self.tile[0])<=1&&id.1.abs_diff(self.tile[1])<=1,"passage ground outside actual3x3 bound");
            if id!=TileId(self.tile[0],self.tile[1])&&!required.contains(&id){ensure!(required.len()<8,"passage neighbor count");required.try_reserve_exact(1)?;required.push(id);}
            let owner=if id==TileId(self.tile[0],self.tile[1]){Some(world)}else{
                coverage.iter().find(|c|c.provenance().ticket.tile==id).map(|c|{
                    ensure!(Arc::ptr_eq(&world.index,&c.world().index)&&c.world().source_ground,"passage actual neighboring Source ground owner/profile");
                    let meta=c.world().tiles.first().context("passage neighboring tile missing")?;
                    ensure!([meta.metadata.i,meta.metadata.j]==[id.0,id.1],"passage neighboring ticket/tile mismatch");Ok::<_,anyhow::Error>(&**c.world())
                }).transpose()?
            };
            if let Some(owner)=owner{
                let actual=owner.ground(x,y);ensure!((actual-h).abs()<0.001,"effective passage ground/profile differs at [{x},{y}]: actual={actual} prepared={h}");
            }else if !missing.contains(&id){ensure!(missing.len()<8,"passage missing neighbor count");missing.try_reserve_exact(1)?;missing.push(id);}
        }
        required.sort_unstable();missing.sort_unstable();Ok((required,missing))
    }
}
