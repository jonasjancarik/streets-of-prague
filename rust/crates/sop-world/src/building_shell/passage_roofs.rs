//! The authenticated passage owns the cut; the roof packet owns its shading.
//! Source applies openPassages after IPR roof attributes, interpolating both.
use super::*;

pub(super) struct Cuts {
    pub vertices:Vec<Vertex>,
    pub attrs:Vec<[f32;4]>,
    pub owners:Vec<u32>,
    pub artifact:Option<[u8;32]>,
    /// Walls follow the roofs in `vertices`: where they begin, and their original parents.
    pub walls_from:usize,
    pub walls:Vec<u32>,
    wall_parents:Vec<u32>,
}
type Weights=[f64;3];
/// What of a cut triangle lies on one piece of its wall, as weights of the piece's corners.
fn on_piece(piece:&[Vertex],cut:&[[f64;5]],whole:bool)->Vec<Weights>{
    if whole{return cut.iter().map(|v|[1.-v[3]-v[4],v[3],v[4]]).collect();}
    let side=if piece[0].normal[0].abs()>piece[0].normal[2].abs(){2}else{0};
    let flat=|p:[f64;3]|[p[side],p[1]];
    let [a,b,c]=std::array::from_fn(|i|flat(piece[i].position.map(f64::from)));
    let twice=|a:[f64;2],b:[f64;2],c:[f64;2]|(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
    let area=twice(a,b,c);
    if area.abs()<1e-9{return Vec::new();}
    let mut poly:Vec<Weights>=cut.iter().map(|v|{let p=flat([v[0],v[2],-v[1]]);[twice(p,b,c)/area,twice(a,p,c)/area,twice(a,b,p)/area]}).collect();
    for k in 0..3{
        let mut next=Vec::with_capacity(poly.len()+1);
        for (i,&p) in poly.iter().enumerate(){
            let q=poly[(i+1)%poly.len()];
            if p[k]>=0.{next.push(p);}
            if (p[k]>=0.)!=(q[k]>=0.){let t=p[k]/(p[k]-q[k]);next.push(std::array::from_fn(|j|if j==k{0.}else{p[j]+t*(q[j]-p[j])}));}
        }
        poly=next;
    }
    let size=|p:Weights,q:Weights,r:Weights|(twice([p[0],p[1]],[q[0],q[1]],[r[0],r[1]])*area).abs();
    (2..poly.len()).map(|i|[poly[0],poly[i-1],poly[i]]).filter(|t|size(t[0],t[1],t[2])>1e-6).flatten().collect()
}
impl Cuts {
    pub fn prepare(world:&World,faces:&[Vertex],attrs:&[[f32;4]],parents:&[u32],excluded:&[u32],stats:&mut Stats)->Result<Self>{
        let mut out=Self{vertices:Vec::new(),attrs:Vec::new(),owners:Vec::new(),artifact:None,walls_from:0,walls:Vec::new(),wall_parents:Vec::new()};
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
        if owners==0{return out.walls(passages,faces,attrs,parents,excluded,world,stats);}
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
        out.walls(passages,faces,attrs,parents,excluded,world,stats)
    }
    /// The street side of a wall with a passage through it: the same facade, less the opening.
    #[allow(clippy::too_many_arguments)]
    fn walls(mut self,passages:&crate::passages::Prepared,faces:&[Vertex],attrs:&[[f32;4]],parents:&[u32],excluded:&[u32],world:&World,stats:&mut Stats)->Result<Self>{
        self.walls_from=self.vertices.len();
        let mut found=Vec::<(usize,Weights)>::new();let mut owners=Vec::new();let mut triangle_parents=Vec::new();
        for edit in &passages.edits{
            charge(&mut stats.work,usize::BITS as u64+1)?;
            let from=parents.partition_point(|id|*id<edit.parent);let to=parents.partition_point(|id|*id<=edit.parent);
            if from==to||excluded.binary_search(&edit.parent).is_err()||world.landmarks.excludes(edit.parent){continue;}
            let a=attrs[from*3];
            if faces[from*3].normal[1]>0.15||a[2]<=0.||!drawn(a[3]){continue;}
            owners.push(edit.parent);
            for t in from..to{for cut in edit.vertices.as_chunks::<3>().0{
                charge(&mut stats.work,48)?;
                let part=on_piece(&faces[t*3..t*3+3],cut,to-from==1);
                triangle_parents.extend(std::iter::repeat_n(edit.parent,part.len()/3));
                found.extend(part.into_iter().map(|w|(t,w)));
            }}
        }
        // Sky, typed output, indices and headers, as for the roofs above. A tile without
        // room for them keeps these walls plain instead of losing every facade.
        let extra=crate::streaming::checked_bytes([found.len().checked_mul(640).context("passage wall phase bytes")?,owners.len()*1024])?;
        let peak=stats.preparation_bound.checked_add(extra).context("passage wall same worker peak")?;
        if owners.is_empty()||peak>stats.preparation_limit{return Ok(self);}
        stats.preparation_bound=peak;
        self.vertices.try_reserve_exact(found.len())?;self.attrs.try_reserve_exact(found.len())?;
        for (t,w) in found{
            let v=&faces[t*3..t*3+3];let a=&attrs[t*3..t*3+3];
            let mix=|p:[f32;3]|(0..3).map(|i|w[i]*f64::from(p[i])).sum::<f64>()as f32;
            let of=|f:fn(&Vertex)->[f32;3]|std::array::from_fn(|k|mix([f(&v[0])[k],f(&v[1])[k],f(&v[2])[k]]));
            self.vertices.push(Vertex{position:of(|v|v.position),normal:v[0].normal,color:of(|v|v.color),uv:[0.;2]});
            // The width, the style and the row's code are one for the whole piece.
            self.attrs.push([mix([a[0][0],a[1][0],a[2][0]]),mix([a[0][1],a[1][1],a[2][1]]),a[0][2],a[0][3]]);
        }
        self.artifact=Some(passages.artifact());self.wall_parents=triangle_parents;
        stats.passage_wall_parents=owners.len();self.walls=owners;
        Ok(self)
    }
    pub fn wall_chunks(&self,sky:&[f32],mapped:&[u32],work:&mut u64)->Result<Vec<StoneChunk>>{
        let mut groups=BTreeMap::<(i32,i32),StoneChunk>::new();
        for (n,&parent) in self.wall_parents.iter().enumerate(){
            charge(work,3)?;
            let first=self.walls_from+n*3;let p=self.vertices[first].position;
            let detail=[-1.,1.,1.,if mapped.binary_search(&parent).is_ok(){-1.}else{0.}];
            let c=groups.entry(((p[0]/64.).floor()as i32,(p[2]/64.).floor()as i32)).or_insert_with(||StoneChunk{vertices:Vec::new(),attributes:Vec::new(),indices:Vec::new(),
                bounds:[[f32::INFINITY;3],[f32::NEG_INFINITY;3]],visibility:crate::Visibility{street_only:true,..Default::default()}});
            for i in first..first+3{
                let v=self.vertices[i];
                for k in 0..3{c.bounds[0][k]=c.bounds[0][k].min(v.position[k]);c.bounds[1][k]=c.bounds[1][k].max(v.position[k]);}
                c.indices.push(c.vertices.len()as u32);c.vertices.push(v);
                c.attributes.push(FacadeVertex{facade:self.attrs[i],detail,sky:sky[i]});
            }
        }
        Ok(groups.into_values().map(|mut c|{c.vertices.shrink_to_fit();c.attributes.shrink_to_fit();c.indices.shrink_to_fit();c}).collect())
    }
    pub fn chunks(&self,sky:&[f32],work:&mut u64)->Result<Vec<StoneChunk>>{
        ensure!(sky.len()==self.vertices.len(),"passage roof same sky rows");
        let mut groups=BTreeMap::<(i32,i32),Vec<usize>>::new();
        for (t,tri) in self.vertices[..self.walls_from].as_chunks::<3>().0.iter().enumerate(){charge(work,1)?;let p=tri[0].position;groups.entry(((p[0]/64.).floor()as i32,(p[2]/64.).floor()as i32)).or_default().push(t);}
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
#[cfg(test)]
#[test]
fn a_wall_with_a_passage_keeps_its_facade_around_the_opening(){
    let v=|x:f32,y:f32|Vertex{position:[x,y,5.],normal:[0.,0.,1.],color:[1.;3],uv:[0.;2]};
    // A wall of 8 by 6 m, its lower triangle, as one piece and split at x = 3.
    let whole=[v(0.,0.),v(8.,0.),v(8.,6.)];
    let at=|x:f64,y:f64|[x,-5.,y,0.,0.];
    let cut=[at(1.,0.),at(7.,0.),at(7.,5.)];
    let area=|p:&[Vertex],w:&[Weights]|w.as_chunks::<3>().0.iter().map(|t|{
        let q=t.map(|w|[0,1].map(|k|(0..3).map(|i|w[i]*f64::from(p[i].position[k])).sum::<f64>()));
        ((q[1][0]-q[0][0])*(q[2][1]-q[0][1])-(q[1][1]-q[0][1])*(q[2][0]-q[0][0])).abs()/2.}).sum::<f64>();
    let pieces=[[v(0.,0.),v(3.,0.),v(3.,2.25)],[v(3.,0.),v(8.,0.),v(8.,6.)],[v(3.,0.),v(8.,6.),v(3.,2.25)]];
    let sum:f64=pieces.iter().map(|p|area(p,&on_piece(p,&cut,false))).sum();
    let one=area(&whole,&on_piece(&whole,&cut,false));
    assert!((sum-one).abs()<1e-6&&one>10.,"{sum} {one}");
    assert!(pieces.iter().all(|p|on_piece(p,&cut,false).iter().flatten().all(|w|(-1e-9..=1.+1e-9).contains(w))));
    assert!(on_piece(&pieces[0],&[at(5.,0.),at(6.,0.),at(6.,1.)],false).is_empty());
}
