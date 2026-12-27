struct LampClose {matrix:mat4x4<f32>,pool:vec4<f32>,dir:vec4<f32>,colour:vec4<f32>,head:vec4<f32>};
struct LampFrame {box_xz:vec4<f32>,control:vec4<f32>,shadow:vec4<f32>,near:vec4<f32>,close:array<LampClose,3>,roi:vec4<f32>,selected:vec4<i32>};
@group(3) @binding(8) var<uniform> lamp_frame:LampFrame;
@group(3) @binding(9) var lamp_map:texture_2d<f32>;
@group(3) @binding(10) var lamp_high:texture_2d<f32>;
@group(3) @binding(11) var lamp_sampler:sampler;
@group(3) @binding(15) var lamp_open:texture_2d<f32>;
@group(3) @binding(16) var lamp_near:texture_2d<f32>;

@group(3) @binding(17) var lamp_close:texture_depth_2d;
// Exact Source4x4 manually weighted PCF; every tap stays in its own2048 slot.
fn source_lamp_posed(w:vec3<f32>,n:vec3<f32>,has_normal:bool)->vec3<f32>{
 var lost=vec3(0.);
 for(var slot=0u;slot<3u;slot++){
  let s=lamp_frame.close[slot];if(s.dir.w<=0.){continue;}
  let o=w.xz-s.pool.xy;let q=vec2(dot(o,s.dir.xy)/s.pool.z,dot(o,vec2(-s.dir.y,s.dir.x))/s.pool.w);
  let d=dot(q,q);let e=d*s.dir.z*s.dir.z+1.;let f=inverseSqrt(e)/e*(1.-smoothstep(.5,1.,d))*1.8;
  if(f<=.002){continue;}
  let toward=s.head.xyz-w;let length=max(length(toward),.000001);let texel=length*s.head.w;
  let p=s.matrix*vec4(w+select(vec3(0.),n*.06,has_normal)+toward/length*(texel+.02),1.);
  let ndc=p.xyz/p.w;if(p.w<=0.||abs(ndc.x)>=1.||abs(ndc.y)>=1.||ndc.z>=1.){continue;}
  let at=vec2(ndc.x*.5+.5,.5-ndc.y*.5)*2048.-.5;let i0=floor(at);let fr=fract(at);
  let wx=array<f32,4>(1.-fr.x,1.,1.,fr.x);let wy=array<f32,4>(1.-fr.y,1.,1.,fr.y);var shown=0.;
  for(var y=-1;y<=2;y++){for(var x=-1;x<=2;x++){
   let c=vec2<i32>(clamp(i0+vec2(f32(x),f32(y)),vec2(0.),vec2(2047.)));
   let depth=textureLoad(lamp_close,vec2(c.x+i32(slot)*2048,c.y),0);
   shown+=step(ndc.z,depth)*wx[u32(x+1)]*wy[u32(y+1)];
  }}
  lost+=s.colour.rgb*f*(1.-shown/9.)*s.dir.w;
 }
 return lost;
}

fn source_lamp_near_sample(w:vec3<f32>,l:vec4<f32>)->vec4<f32>{
 if(lamp_frame.near.w<.5){return l;}let q=(w.xz-lamp_frame.near.xy)*lamp_frame.near.z;
 let k=1.-smoothstep(.8,1.,max(abs(q.x),abs(q.y)));
 if(k<=0.){return l;}return mix(l,textureSampleLevel(lamp_near,lamp_sampler,vec2(q.x*.25+.25,.5-q.y*.5),0.),k);
}
struct SourceLampLow {light:vec4<f32>,reference:vec4<f32>};
fn source_lamp_low(w:vec3<f32>,at:vec2<f32>,n:vec3<f32>,has_normal:bool)->SourceLampLow{
 var l=source_lamp_near_sample(w,textureSampleLevel(lamp_map,lamp_sampler,at,0.));var reference=l;var opened=0.;
 if(lamp_frame.shadow.z>.5){let o=textureSampleLevel(lamp_open,lamp_sampler,at,0.);let oy=w.y-(o.a/max(dot(o.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);opened=smoothstep(2.2,3.4,oy);l=vec4(mix(l.rgb,o.rgb,opened),l.a);reference=o;}
 if(lamp_frame.roi.w>.5){let inside=1.-smoothstep(lamp_frame.roi.z*.75,lamp_frame.roi.z,length(w.xz-lamp_frame.roi.xy));if(inside>0.){let q=(w.xz-lamp_frame.near.xy)*lamp_frame.near.z;let back=textureSampleLevel(lamp_near,lamp_sampler,vec2(q.x*.25+.75,.5-q.y*.5),0.).rgb;let gone=source_lamp_posed(w,n,has_normal);l=vec4(l.rgb+(back*(1.-opened)-gone)*inside,l.a);}}
 // Source lampLight clamps the posed subtraction before height and wall rolloff.
 return SourceLampLow(vec4(max(l.rgb,vec3(0.)),l.a),reference);
}
// webgpu/lamps.ts TALL. Only the surveyed landmark material opts in.
const source_lamp_tall = false;
fn source_lamp_from(l:vec4<f32>,reference:vec4<f32>,world_y:f32,normal_y:f32,roofs:bool,low:vec2<f32>)->vec3<f32>{
 let dy=world_y-(reference.a/max(dot(reference.rgb,vec3(.3,.59,.11)),.0001)+lamp_frame.control.x);
 if source_lamp_tall {return l.rgb*(1.-smoothstep(10.,62.,dy))*smoothstep(low.x,low.y,dy);}
 let facing=select(vec2(.5,.8),vec2(.34,.57),roofs);let over=select(vec2(3.5,5.5),vec2(1.2,2.2),roofs);
 let k=(1.-smoothstep(3.,11.,dy))*smoothstep(low.x,low.y,dy)*(1.-smoothstep(facing.x,facing.y,normal_y)*smoothstep(over.x,over.y,dy));return l.rgb*k;
}
// Approximate the first diffuse reflection from the pavement. The existing
// shadowed light map contains lamps, headlight beams, trams and shop spills.
// Alpha is ground height relative to the map origin, weighted by luminance.
fn pavement_sample(uv:vec2<f32>,y:f32)->vec3<f32>{
 let s=textureSampleLevel(lamp_map,lamp_sampler,uv,0.);
 let luma=dot(s.rgb,vec3(.3,.59,.11));
 let height=y-(lamp_frame.control.x+s.a/max(luma,.0001));
 // Ground below a bridge or on another level should contribute very little.
 let reach=smoothstep(-.4,.65,height)*(1.-smoothstep(2.5,8.,height));
 return s.rgb*(reach/(1.+.22*luma));
}
fn pavement_bounce(w:vec3<f32>,n:vec3<f32>,at:vec2<f32>)->vec3<f32>{
 // Sample the hemisphere in front of the receiver. Surfaces facing up
 // already get the direct light. Keep the work close to street level.
 let fade=1.-smoothstep(28.,45.,distance(w.xz,lamp_frame.box_xz.xy));
 let side=dot(n.xz,n.xz);
 if fade<=0. || side<.10 || n.y>.55 {return vec3(0.);}
 let axis=vec2(n.x,-n.z)*inverseSqrt(side);
 let across=vec2(-axis.y,axis.x);
 let scale=lamp_frame.box_xz.zw*.5;
 let centre=at+axis*scale*3.4;
 let edge=across*scale*1.65;
 let near=pavement_sample(at+axis*scale*1.4,w.y);
 let far=pavement_sample(centre-edge,w.y)+pavement_sample(centre+edge,w.y);
 // Cosine-weighted lower hemisphere, with pale paving beside darker asphalt.
 let response=clamp(.5*sqrt(side)-.35*n.y,0.,.75);
 return (.46*near+.27*far)*(.27*response*fade);
}
// The optional second level of the open lamp texture stores sixteen 32 m
// horizontal slices. Clamp inside each tile before interpolating vertically.
fn voxel_spill(w:vec3f,n:vec3f)->vec3f{
 let center=floor(vec3f(lamp_frame.box_xz.x,lamp_frame.control.x,lamp_frame.box_xz.y)*.25+.5)*4.;
 let q=w-center+n*.55;
 let fade=(1.-smoothstep(10.,15.,length(q.xz)))*smoothstep(-4.,-2.,q.y)*(1.-smoothstep(9.,12.,q.y));
 if fade<=0. {return vec3f(0.);}
 let p=clamp(q.xz+16.,vec2f(.5),vec2f(31.5));
 let y=clamp(q.y+3.5,0.,15.);
 let a=min(u32(y),14u);let b=a+1u;
 let scale=1./vec2f(textureDimensions(lamp_open,1));
 let lo=textureSampleLevel(lamp_open,lamp_sampler,(p+32.*vec2f(f32(a%4u),f32(a/4u)))*scale,1.);
 let hi=textureSampleLevel(lamp_open,lamp_sampler,(p+32.*vec2f(f32(b%4u),f32(b/4u)))*scale,1.);
 return mix(lo.rgb,hi.rgb,y-f32(a))*fade;
}
// The lower atlas holds incident window light, decal coverage and the
// flux-weighted local floor height. Fade to the old treatment at range.
fn window_ground(w:vec3f)->vec2f{
 if lamp_frame.selected.w<28 {return vec2f(0.);}
 let center=floor(vec3f(lamp_frame.box_xz.x,lamp_frame.control.x,lamp_frame.box_xz.y)*.25+.5)*4.;
 let q=w-center;
 let fade=1.-smoothstep(10.,15.,length(q.xz));
 if fade<=0. {return vec2f(0.);}
 let uv=(q.xz*4.+vec2f(64.,192.))/vec2f(textureDimensions(lamp_open,1));
 let field=textureSampleLevel(lamp_open,lamp_sampler,uv,1.);
 let height=abs(q.y+4.-field.z/max(field.x,.00001));
 var visible=1.;
 if lamp_frame.selected.w>=60 && field.x>.00001 && all(abs(q.xz)<vec2f(5.3)) {
  let coord=clamp(q.xz*vec2f(12.,24.)+vec2f(192.,128.),vec2f(128.5,.5),vec2f(255.5));
  visible-=textureSampleLevel(lamp_open,lamp_sampler,coord/vec2f(textureDimensions(lamp_open,1)),1.).r;
 }
 return vec2f(field.x*visible*(1.-smoothstep(.25,.8,height)),field.y)*fade;
}
fn source_lamp_field(w:vec3<f32>,n:vec3<f32>,has_normal:bool,roofs:bool,include_voxels:bool)->vec3<f32>{
 if lamp_frame.control.y<=.005 {
  // Daylight uses the first 32x32 texels of the idle open map. Each texel
  // covers two metres. Look out from the receiving side of the surface.
  if (lamp_frame.selected.w!=2 && lamp_frame.selected.w!=3) || !has_normal {return vec3(0.);}
  let delta=w.xz-lamp_frame.roi.xy;
  let fade=1.-smoothstep(20.,29.,length(delta));
  if fade<=0. {return vec3(0.);}
  let texel=vec2(16.)+(delta+n.xz*1.6)*.5;
  if lamp_frame.selected.w==3 {
   let altitude=w.y-lamp_frame.roi.z;
   let level=clamp(altitude*.2,0.,2.);
   let layer=min(floor(level),1.);
   let at=clamp(texel,vec2(.5),vec2(31.5))+vec2(0.,32.*layer);
   let scale=1./vec2<f32>(textureDimensions(lamp_open));
   let t=level-layer;
   let flux=mix(textureSampleLevel(lamp_open,lamp_sampler,at*scale,0.).rgb,
                textureSampleLevel(lamp_open,lamp_sampler,(at+vec2(0.,32.))*scale,0.).rgb,t);
   let moment=mix(textureSampleLevel(lamp_open,lamp_sampler,(at+vec2(32.,0.))*scale,0.).rgb,
                  textureSampleLevel(lamp_open,lamp_sampler,(at+vec2(32.,32.))*scale,0.).rgb,t);
   let direction=moment/max(dot(flux,vec3(.3,.59,.11)),.0001);
   return flux*fade*clamp(1.+dot(n,direction),.08,1.9)*smoothstep(-8.,-3.,altitude)*(1.-smoothstep(10.,17.,altitude));
  }
  let field=textureSampleLevel(lamp_open,lamp_sampler,texel/vec2<f32>(textureDimensions(lamp_open)),0.);
  let height=w.y-field.a/max(dot(field.rgb,vec3(.3,.59,.11)),.0001);
  return field.rgb*fade*(1.-smoothstep(5.,15.,height))*smoothstep(-7.,-3.,height);
 }
 let uv=(w.xz-lamp_frame.box_xz.xy)*lamp_frame.box_xz.zw*.5+vec2(.5);
 if any(uv<vec2(0.))||any(uv>vec2(1.)){return vec3(0.);}
 let at=vec2(uv.x,1.-uv.y);
 let low=source_lamp_low(w,at,n,has_normal);var c=source_lamp_from(low.light,low.reference,w.y,n.y,roofs,vec2(-22.,-16.));
 if lamp_frame.control.w>.5 {let h=textureSampleLevel(lamp_high,lamp_sampler,at,0.);c+=source_lamp_from(h,h,w.y,n.y,roofs,vec2(-5.,-2.5));}
 if lamp_frame.selected.w>0 && (lamp_frame.selected.w & 1)==1 && has_normal && dot(n.xz,n.xz)>.04 && any(c>vec3(.001)) {
  // Estimate the incident direction from the coarse light field.
  // Only modulate the light that survived the existing visibility tests.
  let offset=vec2(n.x,-n.z)*lamp_frame.box_xz.zw*.9;
  let weights=vec3(.3,.59,.11);
  let front=dot(textureSampleLevel(lamp_open,lamp_sampler,at+offset,0.).rgb,weights);
  let back=dot(textureSampleLevel(lamp_open,lamp_sampler,at-offset,0.).rgb,weights);
  c*=1.+.65*(front-back)/(front+back+.04);
 }
 // Façades share the roof rolloff for ledges. Keep their vertical faces lit.
 if lamp_frame.selected.w>=4 && has_normal && (!roofs || abs(n.y)<.34) {c+=pavement_bounce(w,n,at);}
 if include_voxels && lamp_frame.selected.w>=12 && has_normal {c+=voxel_spill(w,n);}
 if include_voxels && lamp_frame.selected.w>=28 && has_normal && !roofs && n.y>.5 {
  c+=vec3f(.52,.36,.19)*window_ground(w).x*smoothstep(.5,.95,n.y);
 }
 return c*lamp_frame.control.y;
}
fn source_lamp_base(w:vec3<f32>,n:vec3<f32>,has_normal:bool,roofs:bool)->vec3<f32>{
 return source_lamp_field(w,n,has_normal,roofs,true);
}
fn source_lamp_particle(w:vec3<f32>)->vec3<f32>{return source_lamp_base(w,vec3(0.,-1.,0.),false,false);}
// webgpu/lamps.ts lampLit applies this only to the diffuse contribution.
// Vehicle clearcoat reads the same lampLight before wall rolloff.
fn source_lamp_diffuse(c:vec3<f32>,n:vec3<f32>)->vec3<f32>{
 if source_lamp_tall {return c/(1.+dot(c,vec3(.3,.59,.11))/1.1);}
 return c/(1.+dot(c,vec3(.3,.59,.11))/.85*(1.-smoothstep(.3,.7,n.y)));
}
fn source_lamp_light(w:vec3<f32>,n:vec3<f32>,roofs:bool)->vec3<f32>{
 return source_lamp_diffuse(source_lamp_base(w,n,true,roofs),n);
}
