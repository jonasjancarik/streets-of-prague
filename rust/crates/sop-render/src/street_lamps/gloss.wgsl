// A bilinear depth comparison for narrow glints on wet surfaces and
// clearcoat. Bound the four taps to their own 2048-pixel shadow tile.
// Use explicit comparisons here so GLES can share the depth image with
// the larger diffuse filter without pairing it with a second sampler.
fn source_lamp_pcf(slot:u32,ndc:vec3f)->f32{
 let at=vec2f(ndc.x*.5+.5,.5-ndc.y*.5)*2048.-.5;
 let first=vec2i(floor(at));
 let f=fract(at);
 var shown=0.;
 for(var y=0;y<2;y++){
  let wy=select(1.-f.y,f.y,y==1);
  for(var x=0;x<2;x++){
   let wx=select(1.-f.x,f.x,x==1);
   let c=clamp(first+vec2i(x,y),vec2i(0),vec2i(2047));
   let depth=textureLoad(lamp_close,vec2(c.x+i32(slot)*2048,c.y),0);
   shown+=step(ndc.z,depth)*wx*wy;
  }
 }
 return shown;
}
// The near-field camera follows the observer. Return gradually to the
// coarse light field before a receiver crosses the shadow map border.
fn source_lamp_coverage(ndc:vec3f)->f32{
 return (1.-smoothstep(.76,1.,max(abs(ndc.x),abs(ndc.y))))*(1.-smoothstep(.998,1.,ndc.z));
}
fn source_lamp_gloss(slot:u32,w:vec3f,toward:vec3f,outside:f32)->f32{
 let s=lamp_frame.close[slot];
 let p=s.matrix*vec4f(w+toward*(s.head.w+.04/max(.01,length(toward))),1.);
 if p.w<=0. {return outside;}
 let ndc=p.xyz/p.w;
 let coverage=source_lamp_coverage(ndc);
 if coverage<=0. || ndc.z<0. {return outside;}
 return mix(outside,source_lamp_pcf(slot,ndc),coverage);
}
