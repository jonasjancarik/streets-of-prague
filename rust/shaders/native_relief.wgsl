// Sun shadows and contact shade of the authored façade blocks. Mouldings are far
// finer than the sun map, so every cell carries the boxes its solids fill
// (building_close/geometry/blocks/relief.rs) and the ray to the sun is tested
// against them here, in wall metres: x from the middle of the bay, y from the
// floor of the storey, z out of the wall.
struct ReliefBank {values:array<vec4<u32>,4000>};
@group(1) @binding(16) var<uniform> relief_bank:ReliefBank;
fn relief_pair(v:u32)->vec2<f32>{return vec2(f32(v&65535u),f32(v>>16u))/65535.*16.-vec2(8.);}
fn relief_edge(d:f32,w:f32)->f32{return smoothstep(-w,w,d);}
// How far the interval a..b runs into c..d.
fn relief_overlap(a:vec2<f32>,c:vec2<f32>)->f32{return min(max(a.x,a.y)-c.x,c.y-min(a.x,a.y));}
fn relief_modulo(a:f32,b:f32)->f32{return a-b*floor(a/b);}
// The point within its cell, and the storey's height.
fn relief_cell(f:vec4<f32>)->vec3<f32>{
 let style=i32(min(floor(f.w),4.));let ground=array(4.4,4.,3.6,2.9,3.);let floors=array(3.7,3.4,3.1,2.85,2.9);let pitches=array(2.9,3.1,2.6,3.6,2.8);
 let fit=f32(u32(fract(f.w)*1024.)%32u);let h=floors[style]*(fit*(.45/31.)+.8);
 let look=u32(fract(f.w)*32768.)%16u;let pitch=select(pitches[style],3.8,look==13u);
 let bay=f.z/max(floor(f.z/pitch+.5),1.);let x=(fract(f.x/bay)-.5)*bay;
 if(f.y<ground[style]){return vec3(x,f.y,ground[style]);}
 return vec3(x,relief_modulo(f.y-ground[style],h),h);
}
// The window of a cell: left, bottom, right, top; empty when right is not beyond left.
fn relief_opening(list:u32,h:f32)->vec4<f32>{
 let head=relief_bank.values[list-1u];let side=relief_pair(head.y);let part=vec2(f32(head.z&65535u),f32(head.z>>16u))/65535.;
 return vec4(side.x,part.x*h,side.y,part.y*h);
}
// x: sunlight that arrives; y: sky light that does.
fn relief_light(list:u32,at:vec3<f32>,h:f32,sun_world:vec3<f32>,azimuth:f32,width:f32)->vec2<f32>{
 let near=1.-smoothstep(.026,.048,width);
 // With the sun behind the wall its grain catches no light either.
 let front=smoothstep(-.005,.035,dot(sun_world,vec3(sin(azimuth),0.,cos(azimuth))));if(list==0u||near<=0.){return vec2(front,1.);}
 let head=relief_bank.values[list-1u];let start=head.x&4095u;let count=(head.x>>12u)&15u;let dh=h-f32(head.x>>16u)/65535.*8.;
 let side=relief_pair(head.y);let part=vec2(f32(head.z&65535u),f32(head.z>>16u))/65535.;let depth=relief_pair(head.w);
 let n=vec3(sin(azimuth),0.,cos(azimuth));let along=vec3(n.z,0.,-n.x);
 let sun=vec3(dot(sun_world,along),sun_world.y,dot(sun_world,n));
 var p=at;if(p.z<-50.){p.z=depth.y;}
 let blur=max(width*.75,.0025);var lit=1.;var sky=1.;
 let open=vec4(side.x,part.x*h,side.y,part.y*h);let inside=p.z<-.004;
 let a=sun.xy/max(sun.z,.03);
 if(inside&&side.y>side.x){
  // Sun reaches a recess only through its opening.
  let e=p.xy+a*(depth.x-p.z);
  lit=relief_edge(min(e.x-open.x,open.z-e.x),blur)*relief_edge(min(e.y-open.y,open.w-e.y),blur);
  let deep=-p.z+depth.x;let gap=max(min(min(p.x-open.x,open.z-p.x),open.w-p.y),0.);
  // Its sides face the open air at the front and get less of it further in.
  let out_=clamp((p.z-depth.y)/max(depth.x-depth.y,.01),0.,1.);sky=mix(mix(.50,.74,out_),1.,smoothstep(0.,deep*1.5,gap+.012));
 }
 for(var i=0u;i<count;i++){
  let v=relief_bank.values[start+i];let q=relief_pair(v.w);let reach=q.x-p.z;
  if(reach<.004){continue;}
  let x=relief_pair(v.x);let grade=q.y;
  let y=relief_pair(v.y)+vec2(f32(v.z&255u),f32((v.z>>8u)&255u))/127.*dh;
  let o=vec2(p.x,p.y-grade*p.x);
  let d=vec2(max(max(x.x-o.x,o.x-x.y),0.),max(max(y.x-o.y,o.y-y.y),0.));
  let away=length(d);if(away<.0015){continue;}
  // Contact shade: soot, dust and less sky in the corner a solid makes.
  let corner=reach/(reach+away*select(1.25,2.6,o.y>y.y));sky=sky*(1.-corner*corner*select(.62,.34,o.y>y.y));
  if(sun.z<=.0||lit<=.001){continue;}
  let s=vec2(a.x,a.y-grade*a.x);
  // Depths at which the ray is level with the box.
  var from_=0.;var to=reach;
  if(abs(s.y)>1e-4){let u=(y-vec2(o.y))/s.y;from_=max(0.,min(u.x,u.y));to=min(reach,max(u.x,u.y));}
  let cy=relief_overlap(vec2(o.y,o.y+s.y*reach),y);
  let cx=relief_overlap(vec2(o.x+s.x*from_,o.x+s.x*max(to,from_)),x);
  let soft=blur+reach*.006;
  lit=lit*(1.-relief_edge(cy,soft)*relief_edge(cx,soft));
 }
 return mix(vec2(1.),vec2(lit,sky),near)*vec2(front,1.);
}
// Sunlight thrown back by the pavement and the houses across the street, close up only:
// further off the shared shading of whole walls takes over.
fn street_bounce(n:vec3<f32>,away:f32)->vec3<f32>{
 return light.radiance.rgb*vec3(.120,.104,.084)*(max(sun_way().y,0.)*(1.-light.cloud.z*.5)*(.5-.32*n.y)*(1.-smoothstep(24.,40.,away)));
}
// In the shade grain still shows: more sky reaches what leans up and out to one side.
fn shade_grain(rough:vec3<f32>,flat_:vec3<f32>)->f32{
 let d=rough-flat_;return clamp(1.+d.y*.95+dot(d,vec3(flat_.z,0.,-flat_.x))*.40,.55,1.4);
}
// Lists and wall directions as geometry.rs packs them. Interpolated, a whole number can come
// out a hair low; without the quarter that hair would name the last list of the wall next to it.
fn relief_code(v:f32)->vec2<f32>{let a=floor((v+.25)/512.);return vec2(max(v-a*512.,0.),a/1024.*6.283185307179586);}
// Towards the sun, or the moon at night.
fn sun_way()->vec3<f32>{return normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);}
