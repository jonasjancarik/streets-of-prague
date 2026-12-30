// The cube doesn't draw lamp halos. The three heads already selected for
// street shadows supply their finite highlights on glass and clear coat.
// As on the wet road use a squared lobe, broadened by the apparent size of
// the fitting. Only rays near a highlight need to check the shadow atlas.
fn probe_lamps(r:vec3<f32>,world:vec3<f32>,spread:f32)->vec3<f32>{
 if lamp_frame.control.y<.005 || r.y<=.01 {return vec3(0.);}
 var sum=vec3(0.);
 for(var i=0u;i<3u;i++){
  let lamp=lamp_frame.close[i];
  if lamp.dir.w<=0. {continue;}
  let ray=lamp.head.xyz-world;
  if ray.y<=0. {continue;}
  let d2=max(dot(ray,ray),.01);
  let inv=inverseSqrt(d2);
  let width=spread+.18*inv;
  let slope=1.-clamp(dot(r,ray*inv),0.,1.);
  let k=width*width;
  if slope>12.*k {continue;}
  let lobe=k/(k+slope);
  let shown=source_lamp_gloss(i,world,ray,0.)*(1.-smoothstep(7.*k,12.*k,slope));
  sum+=lamp.colour.rgb*(lamp.dir.w*shown*lobe*lobe/(1.+d2*.006));
 }
 return sum*(lamp_frame.control.y*9.);
}
