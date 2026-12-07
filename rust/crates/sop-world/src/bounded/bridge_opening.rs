//! Source cellAt opening proof. No render geometry, actor or support owner changes.
use super::World;
impl World {
    /// Actual current World only. Missing masks/heights remain a solid contact;
    /// this never guesses ground0 or certifies a different page/generation.
    pub fn source_bridge_opening(&self,point:[f64;2],source_height:f64)->bool {
        if !point.into_iter().chain([source_height]).all(f64::is_finite)
            || point[0]<self.bounds[0] || point[0]>=self.bounds[2]
            || point[1]<self.bounds[1] || point[1]>=self.bounds[3]
            || self.levels.len()!=self.tiles[0].metadata.structures.len(){return false;}
        self.levels.iter().zip(&self.tiles[0].metadata.structures).any(|(l,s)|{
            if s.kind!=crate::levels::Kind::Bridge || s.level<=0 || !l.mask.at(point[0],point[1]){return false;}
            let h=self.unmasked_level_height(l,s,point[0],point[1]);
            h.is_finite()&&(h-source_height).abs()<sop_core::support::CLIMB
        })
    }
    /// Conservative full wheel-ray envelope proof. Checking only the chassis
    /// centre could miss Source's strict CLIMB boundary on a sloped deck.
    /// A finite lattice supplies interval extrema from its actual cell corners;
    /// unresolved grade/ramp wrappers and excessive/partial bounds stay solid.
    pub fn source_bridge_opening_rays(&self,b:[f64;4],z:f64)->bool {
        if !b.into_iter().chain([z]).all(f64::is_finite)||b[0]>b[2]||b[1]>b[3]
            ||self.levels.len()!=self.tiles[0].metadata.structures.len(){return false;}
        self.levels.iter().zip(&self.tiles[0].metadata.structures).any(|(l,s)|{
            if s.kind!=crate::levels::Kind::Bridge||s.level<=0||!s.ramps.is_empty()
                ||self.tiles[0].metadata.magistrala.iter().any(|g|g[0]==s.level as f64){return false;}
            let m=&l.mask;
            let lo=[((b[0]-m.bounds[0])*2.).floor(),((m.bounds[3]-b[3])*2.).floor()];
            let hi=[((b[2]-m.bounds[0])*2.).floor(),((m.bounds[3]-b[1])*2.).floor()];
            if lo[0]<0.||lo[1]<0.||hi[0]>=m.width as f64||hi[1]>=m.height as f64
                ||(hi[0]-lo[0]+1.)*(hi[1]-lo[1]+1.)>4096.{return false;}
            for y in lo[1] as usize..=hi[1] as usize{for x in lo[0] as usize..=hi[0] as usize{if m.cells[y*m.width+x]==0{return false;}}}
            let g=&l.grid;
            let a=[((b[0]-g.corner[0])/g.step).clamp(0.,g.n as f64-1.001).floor() as usize,((b[1]-g.corner[1])/g.step).clamp(0.,g.n as f64-1.001).floor() as usize];
            let q=[((b[2]-g.corner[0])/g.step).clamp(0.,g.n as f64-1.001).floor() as usize+1,((b[3]-g.corner[1])/g.step).clamp(0.,g.n as f64-1.001).floor() as usize+1];
            if (q[0]-a[0]+1)*(q[1]-a[1]+1)>64{return false;}
            for y in a[1]..=q[1]{for x in a[0]..=q[0]{let h=g.heights[y*g.n+x];if !h.is_finite()||(h-z).abs()>=sop_core::support::CLIMB{return false;}}}
            true
        })
    }
    /// Cold conservative WHOLE-mask proof for the real <=1m parapet face.
    /// Every intersected closed raster cell is checked, not just its vertices.
    /// Unknown/partial coverage stays ordinary Solid; the original f64 face is
    /// retained either way. Exact checks are charged by the existing Collector.
    pub(super) fn bridge_parapet_mask(&self,t:[[f64;3];3],work:&mut usize)->bool {
        *work+=1;
        if !t.iter().flatten().all(|v|v.is_finite()) || self.levels.len()!=self.tiles[0].metadata.structures.len(){return false;}
        let min=std::array::from_fn::<_,2,_>(|k|t.iter().map(|p|p[k]).fold(f64::INFINITY,f64::min));
        let max=std::array::from_fn::<_,2,_>(|k|t.iter().map(|p|p[k]).fold(f64::NEG_INFINITY,f64::max));
        for (l,s) in self.levels.iter().zip(&self.tiles[0].metadata.structures){
            *work+=1;
            if s.kind!=crate::levels::Kind::Bridge || s.level<=0{continue;}
            let m=&l.mask;
            let lo=[((min[0]-m.bounds[0])*2.).floor(),((m.bounds[3]-max[1])*2.).floor()];
            let hi=[((max[0]-m.bounds[0])*2.).floor(),((m.bounds[3]-min[1])*2.).floor()];
            if lo[0]<0.||lo[1]<0.||hi[0]>=m.width as f64||hi[1]>=m.height as f64{continue;}
            // Source step pieces are <=1m plus0.4m width. A larger face is not
            // this proof's domain; it remains a real ordinary solid collider.
            if (hi[0]-lo[0]+1.)*(hi[1]-lo[1]+1.)>16.{continue;}
            let mut covered=true;
            for y in lo[1] as usize..=hi[1] as usize {for x in lo[0] as usize..=hi[0] as usize{
                *work+=1;covered&=m.cells[y*m.width+x]>0;
            }}
            if covered{return true;}
        }
        false
    }
}
