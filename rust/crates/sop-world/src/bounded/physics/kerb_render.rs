//! Source surfaceRibbon attribute interpolation. Geometry is never inferred
//! from a rendered mesh, and this table never changes a physical callback.
use super::*;
// Full current+growth at the existing source input limit, plus every original
// 4096 top UV triple. Both Vec allocations are covered before construction.
pub(super) const BYTES:usize=3*TRIANGLES*std::mem::size_of::<u16>()+4096*24+3*std::mem::size_of::<Vec<u16>>()+std::mem::size_of::<crate::MaterialRange>();
pub(super) fn origin_push(out:&mut Vec<u16>,origin:usize)->Result<()>{
    ensure!(out.len()<TRIANGLES&&origin<4096,"kerb source attribute count");
    if out.len()==out.capacity(){let cap=(out.capacity().max(64)*2).min(TRIANGLES);out.try_reserve_exact(cap-out.len())?;ensure!(out.capacity()<=TRIANGLES,"kerb origin capacity");}
    out.push(u16::try_from(origin)?);Ok(())
}
/// Source line distance is a linear triangle attribute. Use the same original
/// face through every split, not a nearest segment or world-axis replacement.
pub(super) fn along(top:[[f64;3];3],uv:[f64;3],p:[f64;3])->Result<f64>{
    let xy=top.map(|p|[p[0],p[1]]);let at=[p[0],p[1]];
    let den=cross(xy[0],xy[1],xy[2]);
    let value=if den!=0.{let b=cross(xy[0],at,xy[2])/den;let c=cross(xy[0],xy[1],at)/den;uv[0]+b*(uv[1]-uv[0])+c*(uv[2]-uv[0])}
    else if let Some(i)=xy.iter().position(|q|*q==at){uv[i]}
    else{
        // A truly zero-area Source face has no visible interior. Retain its
        // actual linear edge attribute without changing/omitting that face.
        let (a,b)=[(0,1),(1,2),(2,0)].into_iter().max_by(|&(a,b),&(c,d)|{let n=|a:usize,b:usize|(xy[b][0]-xy[a][0]).powi(2)+(xy[b][1]-xy[a][1]).powi(2);n(a,b).total_cmp(&n(c,d))}).unwrap();
        let d=[xy[b][0]-xy[a][0],xy[b][1]-xy[a][1]];let n=d[0]*d[0]+d[1]*d[1];
        if n==0.{uv[a]}else{let t=((at[0]-xy[a][0])*d[0]+(at[1]-xy[a][1])*d[1])/n;uv[a]+(uv[b]-uv[a])*t}
    };
    ensure!(value.is_finite()&&(value as f32).is_finite(),"kerb Source along conversion");Ok(value)
}
