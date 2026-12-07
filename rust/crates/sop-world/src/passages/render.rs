use super::*;
use crate::{Mesh,Vertex,Visibility,VisibilityRange,MaterialRange,MaterialFamily,canvas_lines::{self,Cap,Draw,Paint},raster::Geo};
impl Prepared {
    pub(crate) fn open_raster(&self,cells:&mut[u8],width:usize,height:usize,bounds:[f64;4])->Result<()>{
        ensure!(bounds==self.r#box&&cells.len()==width*height,"passage raster owner/frame");
        let geo=Geo{size:[bounds[2]-bounds[0],bounds[3]-bounds[1]],origin:[-bounds[0],-bounds[1]]};
        ensure!(geo.dimensions()==[width,height],"passage Source raster dimensions");
        let lines=self.raw_passages.iter().map(|p|vec![p.pts.iter().map(|p|geo.px(p[0],p[1]).map(|v|v as f32)).collect::<Vec<_>>()]).collect::<Vec<_>>();
        let draws=self.raw_passages.iter().zip(&lines).map(|(p,lines)|Draw::Stroke{lines,width:(p.w*2.)as f32,cap:Cap::Square,paint:Paint::White}).collect::<Vec<_>>();
        let image=canvas_lines::render_opaque(width,height,&draws,Default::default())?;
        for row in 0..height{for col in 0..width{
            // Source black over white blocks only red>100. This complementary
            // stroke mask opens the SAME coverage, then later steps/trunks win.
            if image.red[(height-1-row)*width+col]>=155{cells[row*width+col]=0;}
        }}Ok(())
    }
    pub(crate) fn render_bound(&self)->usize{
        (self.edits.iter().map(|e|e.vertices.len()).sum::<usize>()+self.lining.as_ref().map_or(0,|l|(l.position.len()+l.portal_position.len())/3))*size_of::<Vertex>()+2*self.edits.len()*size_of::<VisibilityRange>()
            +self.lining.as_ref().map_or(0,|l|(l.position.len()+l.portal_position.len())/9)*size_of::<MaterialRange>()+size_of::<VisibilityRange>()+size_of::<std::ops::Range<usize>>()
    }
    pub(crate) fn render_preparation_bound(&self,mesh:&Mesh)->Result<usize>{
        // Existing live mesh capacities remain charged while an exact-reserve
        // destination allocation and the temporary attributed stream coexist.
        crate::streaming::checked_bytes([self.render_bound(),self.render_bound(),
            mesh.vertices.len()*size_of::<Vertex>(),mesh.visibility.len()*size_of::<VisibilityRange>(),
            mesh.materials.len()*size_of::<MaterialRange>(),mesh.double_sided.len()*size_of::<std::ops::Range<usize>>()])
    }
    pub(crate) fn apply_render(&self,mesh:&mut Mesh,start:usize,roof_owner:Option<&crate::building_shell::Receipt>)->Result<()>{
        let roof_parents=roof_owner.map(|o|o.passage_roof_parents(self)).transpose()?.unwrap_or(&[]);
        ensure!(start+self.ipr_triangles*3<=mesh.vertices.len()&&self.render_bound()<=32*1024*1024,"passage original parent/render credit");
        let mut added=Mesh::default();added.vertices.try_reserve_exact(self.edits.iter().map(|e|e.vertices.len()).sum::<usize>()+self.lining.as_ref().map_or(0,|l|(l.position.len()+l.portal_position.len())/3))?;
        added.materials.try_reserve_exact(self.lining.as_ref().map_or(0,|l|(l.position.len()+l.portal_position.len())/9))?;
        added.visibility.try_reserve_exact(self.edits.len()+1)?;added.double_sided.try_reserve_exact(1)?;
        let mut hides=Vec::with_capacity(self.edits.len());
        for e in &self.edits{
            let at=start+e.parent as usize*3;let old:[Vertex;3]=mesh.vertices[at..at+3].try_into()?;
            ensure!(!mesh.visibility.iter().any(|r|r.vertices.start<at+3&&r.vertices.end>at),"passage parent also owned by a fine replacement");
            hides.push(VisibilityRange{vertices:at..at+3,policy:Visibility{above_only:true,street_only:true,..Default::default()}});
            let beginning=added.vertices.len();
            for v in &e.vertices{
                let mix=|a:f32,b:f32,c:f32|(f64::from(a)+v[3]*(f64::from(b)-f64::from(a))+v[4]*(f64::from(c)-f64::from(a)))as f32;
                added.vertices.push(Vertex{position:[v[0]as f32,v[2]as f32,-v[1]as f32],normal:std::array::from_fn(|k|mix(old[0].normal[k],old[1].normal[k],old[2].normal[k])),color:std::array::from_fn(|k|mix(old[0].color[k],old[1].color[k],old[2].color[k])),uv:std::array::from_fn(|k|mix(old[0].uv[k],old[1].uv[k],old[2].uv[k]))});
            }
            if roof_parents.binary_search(&e.parent).is_ok()&&added.vertices.len()>beginning{added.visibility.push(VisibilityRange{vertices:beginning..added.vertices.len(),policy:Visibility{above_only:true,street_only:true,..Default::default()}});}
        }
        if let Some(l)=&self.lining{
            let beginning=added.vertices.len();
            for(i,t)in l.position.as_chunks::<9>().0.iter().enumerate(){
                let a=glam::DVec3::from_slice(&t[..3]);let b=glam::DVec3::from_slice(&t[3..6]);let c=glam::DVec3::from_slice(&t[6..]);let n=(b-a).cross(c-a).normalize_or_zero().as_vec3().to_array();
                let first=added.vertices.len();for v in 0..3{let at=i*3+v;added.vertices.push(Vertex{position:[t[v*3]as f32,t[v*3+1]as f32,t[v*3+2]as f32],normal:n,color:std::array::from_fn(|k|l.color[at*3+k]as f32),uv:[l.uv[at*2]as f32,l.uv[at*2+1]as f32]});}
                added.materials.push(MaterialRange{vertices:first..first+3,family:MaterialFamily::Passage(l.finish[i*3]as u8)});
            }
            for(i,t)in l.portal_position.as_chunks::<9>().0.iter().enumerate(){
                let a=glam::DVec3::from_slice(&t[..3]);let b=glam::DVec3::from_slice(&t[3..6]);let c=glam::DVec3::from_slice(&t[6..]);let n=(b-a).cross(c-a).normalize_or_zero().as_vec3().to_array();let first=added.vertices.len();
                for v in 0..3{let at=i*3+v;added.vertices.push(Vertex{position:[t[v*3]as f32,t[v*3+1]as f32,t[v*3+2]as f32],normal:n,color:std::array::from_fn(|k|l.portal_color[at*3+k]as f32),uv:[0.;2]});}
                added.materials.push(MaterialRange{vertices:first..first+3,family:MaterialFamily::Passage(9)});
            }
            if added.vertices.len()>beginning{
                added.double_sided.push(beginning..added.vertices.len());
                added.visibility.push(VisibilityRange{vertices:beginning..added.vertices.len(),policy:Visibility{street_only:true,..Default::default()}});
            }
        }
        added.validate_materials()?;
        mesh.vertices.try_reserve_exact(added.vertices.len())?;mesh.visibility.try_reserve_exact(hides.len()+added.visibility.len())?;mesh.materials.try_reserve_exact(added.materials.len())?;mesh.double_sided.try_reserve_exact(added.double_sided.len())?;
        mesh.visibility.extend(hides);mesh.visibility.sort_by_key(|r|r.vertices.start);mesh.append(added);Ok(())
    }
}
