//! The authenticated passage owns the cut; the roof packet owns its shading.
//! Source applies openPassages after IPR roof attributes, interpolating both.
use super::*;

pub(super) struct Cuts {
    pub vertices:Vec<Vertex>,
    pub attrs:Vec<[f32;4]>,
    pub owners:Vec<u32>,
    pub artifact:Option<[u8;32]>,
}
impl Cuts {
    pub fn prepare(world:&World,faces:&[Vertex],attrs:&[[f32;4]],parents:&[u32],excluded:&[u32],stats:&mut Stats)->Result<Self>{
        let mut out=Self{vertices:Vec::new(),attrs:Vec::new(),owners:Vec::new(),artifact:None};
        let Some(passages)=&world.passages.prepared else{return Ok(out);};
        charge(&mut stats.work,parents.len() as u64)?;
        ensure!(parents.windows(2).all(|p|p[0]<=p[1]),"passage roof original parent order");
        let face=|p:u32|->Result<Option<usize>>{
            let t=parents.partition_point(|id|*id<p);
            if parents.get(t)!=Some(&p)||faces[t*3].normal[1]<=0.15||excluded.binary_search(&p).is_err()||world.landmarks.excludes(p){return Ok(None);}
            ensure!(parents.get(t+1)!=Some(&p),"passage roof source parent was split before cut");
            Ok(Some(t))
        };
        let mut count=0usize;let mut owners=0usize;
        for edit in &passages.edits{
            charge(&mut stats.work,usize::BITS as u64+1)?;
            if face(edit.parent)?.is_some(){count=count.checked_add(edit.vertices.len()).context("passage roof cut vertices")?;owners+=1;}
        }
        if owners==0{return Ok(out);}
        // Old placed faces/attributes stay live. The child covers cut input,
        // sky, spatial grouping (including tree nodes/Vec growth), typed output,
        // indices, exact parent receipts and old/new chunk headers together.
        let extra=crate::streaming::checked_bytes([count.checked_mul(512).context("passage roof phase bytes")?,owners.checked_mul(1024).context("passage roof owner bytes")?,std::mem::size_of::<Self>()])?;
        let peak=stats.preparation_bound.checked_add(extra).context("passage roof same worker peak")?;
        ensure!(peak<=stats.preparation_limit,"passage roof same actual preparation envelope");
        stats.preparation_bound=peak;
        out.vertices.try_reserve_exact(count)?;out.attrs.try_reserve_exact(count)?;out.owners.try_reserve_exact(owners)?;
        for edit in &passages.edits{
            charge(&mut stats.work,usize::BITS as u64+1)?;
            let Some(t)=face(edit.parent)?else{continue;};
            out.owners.push(edit.parent);
            let old=&faces[t*3..t*3+3];let a=&attrs[t*3..t*3+3];
            for v in &edit.vertices{
                charge(&mut stats.work,24)?;
                // Identical f64 barycentric rule and f32 display conversion to
                // passages::apply_render; physical Source cuts are untouched.
                let mix=|a:f32,b:f32,c:f32|(f64::from(a)+v[3]*(f64::from(b)-f64::from(a))+v[4]*(f64::from(c)-f64::from(a)))as f32;
                out.vertices.push(Vertex{position:[v[0]as f32,v[2]as f32,-v[1]as f32],normal:std::array::from_fn(|k|mix(old[0].normal[k],old[1].normal[k],old[2].normal[k])),color:std::array::from_fn(|k|mix(old[0].color[k],old[1].color[k],old[2].color[k])),uv:std::array::from_fn(|k|mix(old[0].uv[k],old[1].uv[k],old[2].uv[k]))});
                out.attrs.push(std::array::from_fn(|k|mix(a[0][k],a[1][k],a[2][k])));
            }
        }
        ensure!(out.vertices.len()==count&&out.attrs.len()==count&&out.owners.len()==owners&&out.vertices.capacity()==count&&out.attrs.capacity()==count&&out.owners.capacity()==owners,"passage roof exact paid arrays");
        out.artifact=Some(passages.artifact());
        stats.passage_roof_parents=owners;stats.passage_roof_triangles=count/3;
        Ok(out)
    }
    pub fn chunks(&self,sky:&[f32],work:&mut u64)->Result<Vec<StoneChunk>>{
        ensure!(sky.len()==self.vertices.len(),"passage roof same sky rows");
        let mut groups=BTreeMap::<(i32,i32),Vec<usize>>::new();
        for (t,tri) in self.vertices.as_chunks::<3>().0.iter().enumerate(){charge(work,1)?;let p=tri[0].position;groups.entry(((p[0]/64.).floor()as i32,(p[2]/64.).floor()as i32)).or_default().push(t);}
        let mut out=Vec::new();
        out.try_reserve_exact(groups.values().map(|g|g.len().div_ceil(8192)).sum())?;
        for tris in groups.values(){for batch in tris.chunks(8192){
            let mut vertices=Vec::new();let mut attributes=Vec::new();let mut indices=Vec::new();
            vertices.try_reserve_exact(batch.len()*3)?;attributes.try_reserve_exact(batch.len()*3)?;indices.try_reserve_exact(batch.len()*3)?;
            let mut bounds=[[f32::INFINITY;3],[f32::NEG_INFINITY;3]];
            for &t in batch{for i in t*3..t*3+3{charge(work,1)?;let v=self.vertices[i];for k in 0..3{bounds[0][k]=bounds[0][k].min(v.position[k]);bounds[1][k]=bounds[1][k].max(v.position[k]);}indices.push(vertices.len()as u32);vertices.push(v);attributes.push(FacadeVertex{facade:self.attrs[i],detail:super::roof_coverings::detail(&v),sky:sky[i]});}}
            out.push(StoneChunk{vertices,attributes,indices,bounds,visibility:Default::default()});
        }}Ok(out)
    }
}
