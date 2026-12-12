//! The same positive-area clipping query, with endpoint distances computed once.
//! Contained/rejected polygons need no temporary polygon or vertex rewrites.
/// A separating line through a Source edge excludes both representations
/// of a receiver. The authenticated pre-cast vertices round to these same
/// XYZ words (up to permutation). Allow more than a full f32 spacing per
/// coordinate plus arithmetic error. Uncertain orientations fall through.
pub(super) struct Query {
    pub(super) points: [[f64;2];3],
    lines: [[f64;5];3],
}
impl Query {
    pub(super) fn new(points:[[f64;2];3])->Self {
        let lines=std::array::from_fn(|i|{
            let [a,b,c]=[points[i],points[(i+1)%3],points[(i+2)%3]];
            let x=b[0]-a[0];let y=b[1]-a[1];
            let norm=x.abs()+y.abs();
            let scale=1_f64.max(a[0].abs()).max(a[1].abs()).max(c[0].abs()).max(c[1].abs());
            let side=x*(c[1]-a[1])-y*(c[0]-a[0]);
            if !side.is_finite() || side.abs()<=128.*f64::EPSILON*norm*scale {return [0.;5];}
            [a[0],a[1],x*side.signum(),y*side.signum(),8.*f64::from(f32::EPSILON)*norm]
        });
        Self{points,lines}
    }
    pub(super) fn separated<E>(&self,q:[[f64;3];3],tick:&mut impl FnMut(u64)->Result<(),E>)->Result<bool,E>{
        for [a,b,x,y,r] in self.lines {
            let mut outside=true;
            for [u,_,v] in q {
                tick(1)?;
                let guard=r*1_f64.max(a.abs()).max(b.abs()).max(u.abs()).max(v.abs());
                let d=x*(v-b)-y*(u-a);
                if !d.is_finite() || d >= -guard {outside=false;break;}
            }
            if outside{return Ok(true);}
        }
        Ok(false)
    }
}
struct Polygon {
    points: [std::mem::MaybeUninit<[f64; 2]>; 8],
    len: usize,
}
impl Polygon {
    fn new() -> Self { Self { points: [std::mem::MaybeUninit::uninit(); 8], len: 0 } }
    fn push(&mut self, p: [f64; 2]) {
        // The same eight-slot checked indexing as the original scratch bank.
        self.points[self.len].write(p);
        self.len += 1;
    }
    fn slice(&self) -> &[[f64; 2]] {
        // SAFETY: len starts at zero; push writes before extending it. Reset
        // only shortens the initialized prefix. The private bank never exposes
        // its unwritten suffix, and its elements have no destructor.
        unsafe { std::slice::from_raw_parts(self.points.as_ptr().cast(), self.len) }
    }
}
fn area(p:&[[f64;2]])->f64{
    if p.len()<3{return 0.;}
    let a=p[0];
    (1..p.len()-1).map(|i|(p[i][0]-a[0])*(p[i+1][1]-a[1])-(p[i][1]-a[1])*(p[i+1][0]-a[0])).sum::<f64>()*0.5
}
fn distances(points:&[[f64;2]],origin:[f64;2],end:[f64;2],sign:f64,out:&mut[f64;8])->(bool,bool){
    let mut inside=true;let mut outside=true;
    for (i,p) in points.iter().enumerate(){
        let d=((end[0]-origin[0])*(p[1]-origin[1])-(end[1]-origin[1])*(p[0]-origin[0]))*sign;
        out[i]=d;inside&=d>=0.;outside&=d<0.;
    }
    (inside,outside)
}
pub(crate) fn intersects<E>(p:[[f64;2];3],q:[[f64;2];3],tick:&mut impl FnMut(u64)->Result<(),E>)->Result<bool,E>{
    tick(1)?;let sign=area(&q).signum();
    let mut ds=[0.;8];let mut first=None;
    for i in 0..3{
        tick(3)?;
        let (inside,outside)=distances(&p,q[i],q[(i+1)%3],sign,&mut ds);
        if outside{return Ok(false);}
        if !inside{first=Some(i);break;}
    }
    let Some(first)=first else{tick(1)?;return Ok(area(&p).abs()>1e-14);};
    // A mixed first cut often lies wholly beyond another receiver edge.
    // Exclude only strict separation of the entire original triangle.
    // Keep near-line arithmetic and all boundary contacts on ordered clipping.
    for i in first+1..3 {
        let a=q[i];let b=q[(i+1)%3];
        let x=(b[0]-a[0])*sign;let y=(b[1]-a[1])*sign;
        let mut separated=true;
        for point in p {
            tick(1)?;
            let d=x*(point[1]-a[1])-y*(point[0]-a[0]);
            if d>=0. {separated=false;break;}
        }
        if separated {
            tick(4)?;
            let scale=p.iter().chain(&q).flatten().fold(1_f64,|m,v|m.max(v.abs()));
            let guard=128.*f64::EPSILON*scale*(x.abs()+y.abs());
            if p.iter().all(|v|x*(v[1]-a[1])-y*(v[0]-a[0]) < -guard){return Ok(false);}
        }
    }
    // The first mixed edge can borrow the original triangle directly.
    // Only the clipped suffix ever needs the two polygon scratch banks.
    let mut a=Polygon::new();let mut b=Polygon::new();
    let mut current=&mut a;let mut scratch=&mut b;
    for i in first..3{
        let input=if i==first{&p[..]}else{current.slice()};
        if input.len()<3{return Ok(false);}
        if i!=first{
            tick(current.len as u64)?;
            let (inside,outside)=distances(current.slice(),q[i],q[(i+1)%3],sign,&mut ds);
            if outside{return Ok(false);}
            if inside{continue;}
        }
        let old_n=input.len();scratch.len=0;
        for k in 0..old_n{
            let p=input[k];let q=input[(k+1)%old_n];let dp=ds[k];let dq=ds[(k+1)%old_n];
            if dp>=0.{tick(1)?;scratch.push(p);}
            if (dp<0.&&dq>0.)||(dp>0.&&dq<0.){
                tick(1)?;let t=dp/(dp-dq);
                scratch.push([p[0]+(q[0]-p[0])*t,p[1]+(q[1]-p[1])*t]);
            }
        }
        std::mem::swap(&mut current,&mut scratch);
    }
    tick(current.len.saturating_sub(2) as u64)?;
    Ok(current.len>=3&&area(current.slice()).abs()>1e-14)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn source_edge_rejection_keeps_contact_and_precast_neighbours() {
        let p=[[4096.,0.],[4097.,0.],[4096.,1.]];
        for points in [p,[p[1],p[0],p[2]]] {
            let query=Query::new(points);
            for gap in [0.,0.00048828125,0.25] {
                let q=[[4097.+gap,0.,0.],[4098.,0.,0.],[4098.,0.,1.]];
                assert_eq!(query.separated(q,&mut |_|Ok::<_,()>(())),Ok(gap==0.25));
                assert_eq!(query.separated(q,&mut |_|Err(())),Err(()));
            }
        }
    }
    // Independent original clipping implementation retained as the oracle.
    fn legacy(p:[[f64;2];3],q:[[f64;2];3])->bool{
        let mut a=[[0.;2];8];a[..3].copy_from_slice(&p);let mut n=3;let sign=area(&q).signum();
        for i in 0..3{
            if n<3{return false;}
            let origin=q[i];let end=q[(i+1)%3];
            let d=|p:[f64;2]|((end[0]-origin[0])*(p[1]-origin[1])-(end[1]-origin[1])*(p[0]-origin[0]))*sign;
            let old=a;let old_n=n;n=0;
            for k in 0..old_n{let p=old[k];let q=old[(k+1)%old_n];let dp=d(p);let dq=d(q);
                if dp>=0.{a[n]=p;n+=1;}
                if (dp<0.&&dq>0.)||(dp>0.&&dq<0.){let t=dp/(dp-dq);a[n]=[p[0]+(q[0]-p[0])*t,p[1]+(q[1]-p[1])*t];n+=1;}
            }
        }
        n>=3&&area(&a[..n]).abs()>1e-14
    }
    #[test]
    fn identical_query_for_native_thin_faces_windings_contacts_and_small_areas(){
        let inputs=[[[0.,0.],[2.,0.],[0.,2.]],[[0.,0.],[0.,0.],[0.,0.]],
            [[-3738.343505859375,-2321.09716796875],[-3736.192138671875,-2316.31103515625],[-3736.126220703125,-2316.339599609375]]];
        for p in inputs{for scale in [0.,1e-8,0.25,4.]{for offset in [[0.,0.],[-1.,0.],[1.,1.],[16.,-16.]]{
            let q=p.map(|v|[p[0][0]+(v[0]-p[0][0])*scale+offset[0],p[0][1]+(v[1]-p[0][1])*scale+offset[1]]);
            for q in [q,[q[0],q[2],q[1]]]{let mut work=0;let got=intersects(p,q,&mut|n|{work+=n;Ok::<_,()>(())}).unwrap();assert_eq!(got,legacy(p,q),"p={p:?} q={q:?}");assert!(work<=80);}
        }}}
    }
    #[test]
    fn clipped_queries_only_initialize_written_prefixes(){
        let p=[[0.,0.],[1.,0.],[0.,1.]];
        let q=[[2.,-0.5],[2.,2.],[0.8,0.8]];
        let mut work=0;
        assert_eq!(intersects(p,q,&mut|n|{work+=n;Ok::<_,()>(())}).unwrap(),legacy(p,q));
        assert!(!legacy(p,q));assert!(work<30,"unused scratch must not be initialized: {work}");
        // A touching/near-touching receiver retains the complete old predicate.
        for corner in [0.5,0.5+f64::EPSILON,0.5-f64::EPSILON]{
            let q=[[2.,-0.5],[2.,2.],[corner,corner]];
            assert_eq!(intersects(p,q,&mut|_|Ok::<_,()>(())).unwrap(),legacy(p,q));
        }
    }
    #[test]
    fn contained_and_rejected_queries_do_not_materialize_polygons_and_obey_work_stop(){
        let p=[[0.,0.],[1.,0.],[0.,1.]];
        for q in [p,[[4.,4.],[5.,4.],[4.,5.]]]{let mut work=0;assert_eq!(intersects(p,q,&mut|n|{work+=n;Ok::<_,()>(())}).unwrap(),legacy(p,q));assert!(work<19);}
        let mut work=0;let result=intersects(p,p,&mut|n|{if work+n>3{return Err(());}work+=n;Ok(())});assert_eq!(result,Err(()));assert_eq!(work,1);
    }
}
