//! Source map/iprRoofs.ts over the same post-placement Float32 IPR faces.
//! Stream independent sites in their authored Map order; no physical emitter.
use super::*;
const CELL:f64=0.5;
const MAX_CELLS:usize=360;
fn rounded(v:f64)->i64{(v+0.5).floor() as i64}
fn root(parent:&mut[usize],mut i:usize,out:&mut Out<'_>)->Result<usize>{
    let start=i;
    while parent[i]!=i{out.charge(1)?;i=parent[i];}
    let mut at=start;
    while parent[at]!=at{out.charge(1)?;let next=parent[at];parent[at]=i;at=next;}
    Ok(i)
}
fn xy(vertices:&[Vertex],t:usize)->[[f64;3];3]{
    std::array::from_fn(|i|{let p=vertices[t*3+i].position;[f64::from(p[0]),-f64::from(p[2]),f64::from(p[1])]})
}
fn cell(v:f64,origin:f64)->i64{((v-origin)/CELL).floor() as i64}
#[allow(clippy::too_many_arguments,reason="Exact Source mask extent, sample origin and charged raster context")]
fn block(mask:&mut[u8],w:usize,h:usize,x:f64,y:f64,x0:f64,y0:f64,out:&mut Out<'_>)->Result<()>{
    let gx=cell(x,x0);let gy=cell(y,y0);
    for dy in -1..=1{for dx in -1..=1{out.charge(1)?;let x=gx+dx;let y=gy+dy;if x>=0&&y>=0&&(x as usize)<w&&(y as usize)<h{mask[y as usize*w+x as usize]=0;}}}
    Ok(())
}
pub(super) fn append(out:&mut Out<'_>,vertices:&[Vertex],codes:&[u8],hidden:&[u32],size:[f64;2],origin:[f64;2],fitted:bool)->Result<()>{
    let n=codes.len();
    // The existing2048B/input+2MiB roof category pays all roots/corner/group/
    // Float32 triangle boxes plus one360² mask and edge table at a time.
    let scratch=n.checked_mul(1536).and_then(|b|b.checked_add(512*1024)).context("IPR flat roof metadata quote")?;
    ensure!(scratch<=out.base&&out.base<=out.limit,"IPR flat roof funded metadata before allocation");
    let kept=|t:usize|hidden.binary_search(&(t as u32)).is_err();
    let mut flat=Vec::new();flat.try_reserve_exact(n)?;
    let mut boxes=Vec::<[f32;5]>::new();boxes.try_reserve_exact(n)?;
    for t in 0..n{
        out.charge(1)?;
        let p=xy(vertices,t);
        // Source stores these five values in Float32Array, including top.
        boxes.push([p.iter().map(|p|p[0]).fold(f64::INFINITY,f64::min)as f32,p.iter().map(|p|p[1]).fold(f64::INFINITY,f64::min)as f32,
            p.iter().map(|p|p[0]).fold(f64::NEG_INFINITY,f64::max)as f32,p.iter().map(|p|p[1]).fold(f64::NEG_INFINITY,f64::max)as f32,p.iter().map(|p|p[2]).fold(f64::NEG_INFINITY,f64::max)as f32]);
        if !kept(t)||!matches!(codes[t]&15,5..=7){continue;}
        let a=vertices[t*3].position.map(f64::from);let b=vertices[t*3+1].position.map(f64::from);let c=vertices[t*3+2].position.map(f64::from);
        let normal=cross(sub(b,a),sub(c,a));
        if normal[1]>0.985*len(normal){flat.push(t);}
    }
    if flat.is_empty(){return Ok(());}
    let mut parent=(0..flat.len()).collect::<Vec<_>>();
    let mut corners=HashMap::<[i64;3],usize>::with_capacity(flat.len()*3);
    for (f,&t) in flat.iter().enumerate(){for v in &vertices[t*3..t*3+3]{
        out.charge(1)?;let key=v.position.map(|p|rounded(f64::from(p)*100.));
        if let Some(&at)=corners.get(&key){let f=root(&mut parent,f,out)?;let at=root(&mut parent,at,out)?;parent[f]=at;}else{corners.insert(key,f);}
    }}
    let mut groups=Vec::<Vec<usize>>::new();groups.try_reserve_exact(flat.len())?;
    let mut group_at=HashMap::<usize,usize>::with_capacity(flat.len());
    for (f,&t) in flat.iter().enumerate(){out.charge(1)?;let key=root(&mut parent,f,out)?;let at=if let Some(&at)=group_at.get(&key){at}else{let at=groups.len();groups.push(Vec::new());group_at.insert(key,at);at};groups[at].push(t);}
    for tris in &groups{
        let(mut area,mut z_sum,mut z_min,mut z_max,mut cx,mut cy)=(0.,0.,f64::INFINITY,f64::NEG_INFINITY,0.,0.);
        let(mut x0,mut y0,mut x1,mut y1)=(f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY);
        for &t in tris{out.charge(1)?;let p=xy(vertices,t);let a=((p[1][0]-p[0][0])*(p[2][1]-p[0][1])-(p[2][0]-p[0][0])*(p[1][1]-p[0][1])).abs()/2.;area+=a;
            for p in p{z_sum+=p[2]*a/3.;z_min=z_min.min(p[2]);z_max=z_max.max(p[2]);cx+=p[0]*a/3.;cy+=p[1]*a/3.;x0=x0.min(p[0]);y0=y0.min(p[1]);x1=x1.max(p[0]);y1=y1.max(p[1]);}
        }
        if area<60.||z_max-z_min>0.5{continue;} // Source PARAPET_MIN_AREA.
        let w=((x1-x0)/CELL).ceil()as usize+1;let h=((y1-y0)/CELL).ceil()as usize+1;
        if w>MAX_CELLS||h>MAX_CELLS{continue;}
        let mut mask=vec![0u8;w*h];
        // Keep insertion order even after an edge is deleted and reinserted.
        let mut edges=Vec::<Option<[f64;4]>>::new();edges.try_reserve_exact(tris.len()*3)?;
        let mut edge_at=HashMap::<[i64;4],usize>::with_capacity(tris.len()*3);
        for &t in tris{out.charge(1)?;let p=xy(vertices,t);let [[ax,ay,_],[bx,by,_],[qx,qy,_]]=p;
            let d=(bx-ax)*(qy-ay)-(qx-ax)*(by-ay);if d.abs()<1e-9{continue;}
            let gx0=cell(ax.min(bx).min(qx),x0).max(0);let gx1=(((ax.max(bx).max(qx)-x0)/CELL).ceil()as i64).min(w as i64-1);
            let gy0=cell(ay.min(by).min(qy),y0).max(0);let gy1=(((ay.max(by).max(qy)-y0)/CELL).ceil()as i64).min(h as i64-1);
            for gy in gy0..=gy1{for gx in gx0..=gx1{out.charge(1)?;let x=x0+(gx as f64+0.5)*CELL;let y=y0+(gy as f64+0.5)*CELL;
                let l1=((x-ax)*(qy-ay)-(qx-ax)*(y-ay))/d;let l2=((bx-ax)*(y-ay)-(x-ax)*(by-ay))/d;
                if l1>=0.&&l2>=0.&&l1+l2<=1.{mask[gy as usize*w+gx as usize]=1;}
            }}
            for v in 0..3{out.charge(1)?;let [ex,ey,_]=p[v];let [fx,fy,_]=p[(v+1)%3];let a=[rounded(ex*100.),rounded(ey*100.)];let b=[rounded(fx*100.),rounded(fy*100.)];
                let key=if a<b{[a[0],a[1],b[0],b[1]]}else{[b[0],b[1],a[0],a[1]]};
                if let Some(at)=edge_at.remove(&key){edges[at]=None;}else{edge_at.insert(key,edges.len());edges.push(Some([ex,ey,fx,fy]));}
            }
        }
        for (t,b) in boxes.iter().enumerate(){out.charge(1)?;
            if !kept(t)||f64::from(b[4])<=z_min+0.6||f64::from(b[2])<x0-1.||f64::from(b[0])>x1+1.||f64::from(b[3])<y0-1.||f64::from(b[1])>y1+1.{continue;}
            let p=xy(vertices,t);let ux=p[1][0]-p[0][0];let uy=p[1][1]-p[0][1];let uz=p[1][2]-p[0][2];let vx=p[2][0]-p[0][0];let vy=p[2][1]-p[0][1];let vz=p[2][2]-p[0][2];let nz=ux*vy-uy*vx;let nl=(uy*vz-uz*vy).hypot(uz*vx-ux*vz).hypot(nz);
            if nz.abs()>0.3*nl{
                let gx0=cell(f64::from(b[0]),x0).max(0);let gx1=(((f64::from(b[2])-x0)/CELL).ceil()as i64).min(w as i64-1);
                let gy0=cell(f64::from(b[1]),y0).max(0);let gy1=(((f64::from(b[3])-y0)/CELL).ceil()as i64).min(h as i64-1);
                for gy in gy0..=gy1{for gx in gx0..=gx1{out.charge(1)?;let x=x0+(gx as f64+0.5)*CELL-p[0][0];let y=y0+(gy as f64+0.5)*CELL-p[0][1];let l1=(x*vy-vx*y)/nz;let l2=(ux*y-x*uy)/nz;if l1>=-0.1&&l2>=-0.1&&l1+l2<=1.1{mask[gy as usize*w+gx as usize]=0;}}}
            }
            for v in 0..3{let [ax,ay,_]=p[v];let [bx,by,_]=p[(v+1)%3];let steps=((bx-ax).hypot(by-ay)/(CELL/2.)).ceil().max(1.)as usize;
                for t in 0..=steps{out.charge(1)?;block(&mut mask,w,h,ax+(bx-ax)*t as f64/steps as f64,ay+(by-ay)*t as f64/steps as f64,x0,y0,out)?;}
            }
        }
        let(mut sx,mut sy)=(0.,0.);
        for [ax,ay,bx,by] in edges.into_iter().flatten(){out.charge(1)?;let length=(bx-ax).hypot(by-ay);let a=4.*(by-ay).atan2(bx-ax);sx+=length*a.cos();sy+=length*a.sin();}
        let axis=if sx!=0.||sy!=0.{sy.atan2(sx)/4.}else{0.};let mx=cx/area;let my=cy/area;let z=z_min-0.05;
        let id=format!("i{}_{}",rounded(mx*2.),rounded(my*2.));
        let contains=|x,y|{let gx=cell(x,x0);let gy=cell(y,y0);gx>=0&&gy>=0&&(gx as usize)<w&&(gy as usize)<h&&mask[gy as usize*w+gx as usize]==1};
        let ground=out.ground;let height=z_sum/area-ground(mx,my);ensure!(height.is_finite(),"IPR roof actual Source ground");
        // Nobody puts air conditioning, hatches or railings on garages.
        if height<3.6{continue;}
        let live=out.base+out.vertices.capacity()*44+out.attrs.capacity()*16;
        let available=out.limit.checked_sub(live).context("IPR flat parts same roof allowance")?;
        let mut pieces=Vec::new();
        let parts=crate::osm_buildings::flat_details(crate::osm_buildings::FlatDetailSite{id:&id,z,height,area,bounds:[x0,y0,x1,y1],axis,contains:&contains},ground,size,origin,available,20_000_000-out.work,out.cancel,&mut |p|if fitted{pieces.push(p)})?;
        let roof=fittings::Flat{foot:z,height,middle:[mx,my],own:hash(mx,my,80.)};
        for p in &pieces{fittings::on_flat(p,&roof,&mut |f|out.fittings.push(f));}
        out.stats.preparation_bytes=out.stats.preparation_bytes.max(live+parts.peak);
        out.charge(usize::try_from(parts.work)?)?;
        let next=out.vertices.len().checked_add(parts.vertices.len()).context("IPR flat output count")?;
        let overlap=out.base+parts.vertices.capacity()*44+parts.attrs.capacity()*16+next.max(4)*4*60+4096;
        ensure!(overlap<=out.limit,"IPR flat complete output growth before allocation");out.stats.preparation_bytes=out.stats.preparation_bytes.max(overlap);
        out.vertices.try_reserve_exact(parts.vertices.len())?;out.attrs.try_reserve_exact(parts.attrs.len())?;
        out.vertices.extend(parts.vertices);out.attrs.extend(parts.attrs);out.stats.flat_sites+=1;out.stats.flat_parts+=parts.count;
    }
    out.stats.flat_triangles=out.vertices.len()/3;
    Ok(())
}
