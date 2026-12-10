//! The same positive-area clipping query, with endpoint distances computed once.
//! Contained/rejected polygons need no temporary polygon or vertex rewrites.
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
    // Keep the original eight-slot stack banks and every ordered clipping
    // operation, but initialize only the prefix actually written/read. Sixteen
    // unused zero-point stores no longer happen; all three real input copies
    // and every subsequent emitted vertex remain paid and cancellable.
    tick(3)?;
    let mut a=Polygon::new();let mut b=Polygon::new();for v in p {a.push(v);}
    let mut current=&mut a;let mut scratch=&mut b;
    for i in first..3{
        if current.len<3{return Ok(false);}
        if i!=first{
            tick(current.len as u64)?;
            let (inside,outside)=distances(current.slice(),q[i],q[(i+1)%3],sign,&mut ds);
            if outside{return Ok(false);}
            if inside{continue;}
        }
        let old_n=current.len;scratch.len=0;
        for k in 0..old_n{
            let p=current.slice()[k];let q=current.slice()[(k+1)%old_n];let dp=ds[k];let dq=ds[(k+1)%old_n];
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
