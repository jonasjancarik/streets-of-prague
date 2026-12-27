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
  let clip=lamp.matrix*vec4(world+ray*(lamp.head.w+.04*inv),1.);
  if clip.w<=0. {continue;}
  let ndc=clip.xyz/clip.w;
  if max(abs(ndc.x),abs(ndc.y))>=1. || ndc.z>=1. {continue;}
  let uv=ndc.xy*vec2(.5,-.5)+vec2(.5);
  let at=vec2<i32>(clamp(uv*2048.,vec2(0.),vec2(2047.)));
  let depth=textureLoad(lamp_close,at+vec2(i32(i)*2048,0),0);
  let lobe=k/(k+slope);
  sum+=lamp.colour.rgb*(lamp.dir.w*step(ndc.z,depth)*lobe*lobe/(1.+d2*.006));
 }
 return sum*(lamp_frame.control.y*9.);
}
