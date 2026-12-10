//! Resumable construction of one canonical wood collider. The complete current
//! Source/body query and full shape payment still precede every advance.
use super::*;

pub(super) struct CookingWood {
    pub(super) candidate: Candidate,
    world: std::sync::Weak<World>,
    validated: usize,
    crown: f64,
    cursor: usize,
    triangle: Option<[u32;3]>,
    corner: usize,
    output: [u32;3],
    vertices: Vec<Vector>,
    triangles: Vec<[u32; 3]>,
    ids: Vec<u32>,
}
impl CookingWood {
    pub(super) fn matches(&self,c:&Candidate,chunks:&[Chunk])->bool{
        same_recipe(&self.candidate,&self.world,c,chunks)
    }
    pub(super) fn start(c:&Candidate,world:&Arc<World>,template:&Template)->Result<Self,Error>{
        Template::fitting(c.matrix,c.year)?;
        let mut vertices=Vec::new();vertices.try_reserve_exact(WOOD_COUNTS[c.kind].0).map_err(|_|Error::Limit)?;
        let mut triangles=Vec::new();triangles.try_reserve_exact(WOOD_COUNTS[c.kind].1).map_err(|_|Error::Limit)?;
        let mut ids=Vec::new();ids.try_reserve_exact(template.wood_vertices.len()).map_err(|_|Error::Limit)?;
        Ok(Self{candidate:*c,world:Arc::downgrade(world),validated:0,crown:f64::INFINITY,cursor:0,triangle:None,corner:0,output:[0;3],vertices,triangles,ids})
    }
    pub(super) fn advance(&mut self,source:&PreparedTrees,template:&Template,outline:[f32;8],work:&mut usize)->Result<Option<Collider>,Error>{
        let c=&self.candidate;
        let (m,fit_stem,fit_top)=Template::fitting(c.matrix,c.year)?;
        // Initial validation and ID-map filling are real bounded cook work too.
        // A complete query can leave just one unit; retain that progress under
        // the same full shape payment, before any backend publication.
        while self.validated<VERTICES {
            if *work>=65536{return Ok(None);}
            let v=template.vertices[self.validated];
            let y=(-fit_stem-0.01)*(1.-v.rise)+fit_top*v.rise;
            let p=m.transform_point3(DVec3::new(v.position[0],y,v.position[2]));
            if !p.is_finite(){return Err(Error::Invalid);}
            if v.rise==1.{self.crown=self.crown.min(p.y);}
            self.validated+=1;*work+=1;
        }
        if !self.crown.is_finite(){return Err(Error::Invalid);}
        while self.ids.len()<template.wood_vertices.len(){
            if *work>=65536{return Ok(None);}
            self.ids.push(u32::MAX);*work+=1;
        }
        let stem=(f64::from(c.year)/4.).floor()/128.;
        let top=((stem+0.52)*0.17).max(2.2/m.y_axis.y.max(0.1))-stem;
        let rise=(0.2-top)/1.5;
        let pivot=DVec3::new(f64::from(c.matrix[12]),0.,f64::from(c.matrix[14]));
        let part=&source.parts()[c.kind+4];
        let indices=source.indices().get(part.first as usize..(part.first+part.count) as usize).ok_or(Error::ForeignSource)?;
        let triangles=indices.as_chunks::<3>().0;
        while self.cursor<triangles.len(){
            // Read each original triangle and fit each unique vertex exactly
            // once, including a yield between corners of the same triangle.
            if self.triangle.is_none(){
                if *work>=65536{return Ok(None);}
                let tri=triangles[self.cursor];*work+=1;
                if !tri.iter().all(|&i|source.vertices()[i as usize].part[0]>0.5){self.cursor+=1;continue;}
                if self.triangles.len()==WOOD_COUNTS[c.kind].1{return Err(Error::ForeignSource);}
                self.triangle=Some(tri);
            }
            let tri=self.triangle.ok_or(Error::Backend)?;
            while self.corner<3{
                    let id=tri[self.corner];
                    let at=self.ids.get_mut(id.checked_sub(template.wood_vertices.start).ok_or(Error::ForeignSource)? as usize).ok_or(Error::ForeignSource)?;
                    if *at==u32::MAX{
                        if *work>=65536{return Ok(None);}
                        if self.vertices.len()==WOOD_COUNTS[c.kind].0{return Err(Error::ForeignSource);}
                        let p=wood_point(source.vertices()[id as usize],&m,stem,rise,&outline)-pivot;
                        if !p.is_finite(){return Err(Error::Invalid);}
                        *at=self.vertices.len() as u32;self.vertices.push(Vector::from_array(p.to_array()));*work+=1;
                    }
                    self.output[self.corner] = *at;self.corner+=1;
            }
            self.triangles.push(self.output);
            self.cursor+=1;self.triangle=None;self.corner=0;
        }
        if (self.vertices.len(),self.triangles.len())!=WOOD_COUNTS[c.kind]{return Err(Error::ForeignSource);}
        Ok(Some(ColliderBuilder::trimesh(std::mem::take(&mut self.vertices),std::mem::take(&mut self.triangles))
            .map_err(|_|Error::Invalid)?.translation(Vector::from_array(pivot.to_array())).friction(0.7).restitution(0.).build()))
    }
}
