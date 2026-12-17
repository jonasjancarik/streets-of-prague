// Native Source/receiver clipping. CPU admission retains every original input,
// proves complete coverage and owns exact meshes for seam/numeric fallbacks.
struct TramProjectionHeader { offsets:vec4<u32>, counts:vec4<u32> };
@group(2) @binding(6) var<storage,read> tram_projection:array<u32>;
@group(2) @binding(7) var<uniform> tram_projection_header:TramProjectionHeader;

fn projection_load(at:u32)->vec4<f32>{
 return bitcast<vec4<f32>>(vec4(tram_projection[at],tram_projection[at+1u],tram_projection[at+2u],tram_projection[at+3u]));
}
fn projection_piece(id:u32)->vec4<u32>{
 let at=tram_projection_header.offsets.z+id*4u;
 return vec4(tram_projection[at],tram_projection[at+1u],tram_projection[at+2u],tram_projection[at+3u]);
}
fn projection_pair(id:u32)->vec2<u32>{
 let at=tram_projection_header.offsets.w+id*2u;
 return vec2(tram_projection[at],tram_projection[at+1u]);
}
fn projection_ground(id:u32)->array<vec3<f32>,3>{
 let at=tram_projection_header.offsets.y+id*12u;
 return array<vec3<f32>,3>(projection_load(at).xyz,projection_load(at+4u).xyz,projection_load(at+8u).xyz);
}
fn projection_cross(a:vec2<f32>,b:vec2<f32>)->f32{return a.x*b.y-a.y*b.x;}
// The mask excludes the sign bit. Applying abs before asuint can emit an
// invalid integer operand modifier in optimized DX12 FXC bytecode.
fn projection_exponent(value:f32)->u32{return (bitcast<u32>(value)>>23u)&255u;}
fn projection_coordinate(point:vec2<f32>,source:array<vec4<f32>,3>)->f32{
 let u=source[1].xz-source[0].xz;let v=source[2].xz-source[0].xz;let p=point-source[0].xz;
 let d=projection_cross(u,v);let b=projection_cross(p,v)/d;let c=projection_cross(u,p)/d;
 return source[0].w+b*(source[1].w-source[0].w)+c*(source[2].w-source[0].w);
}
fn projection_slopes(g:array<vec3<f32>,3>)->vec2<f32>{
 let u=g[1]-g[0];let v=g[2]-g[0];let d=projection_cross(u.xz,v.xz);
 return vec2((u.y*v.z-v.y*u.z)/d,(u.x*v.y-v.x*u.y)/d);
}
fn projection_source(piece:vec4<u32>)->array<vec4<f32>,3>{
 let at=tram_projection_header.offsets.x+piece.x*12u;
 let a=projection_load(at);let b=projection_load(at+4u);let c=projection_load(at+8u);
 // Relative XZ keeps the authored thin rail bands precise. Source Y remains
 // retained input; actual receiver geometry supplies every rendered height.
 var t=array<vec4<f32>,3>(vec4(0.,0.,0.,a.w),vec4(b.x-a.x,0.,b.z-a.z,b.w),vec4(c.x-a.x,0.,c.z-a.z,c.w));
 let depth=piece.y>>24u;
 for(var level=0u;level<depth;level++){
  let step=(piece.y>>(level*3u))&7u;let i=step/2u;let j=(i+1u)%3u;let k=(i+2u)%3u;
  let middle=t[i]*.5+t[j]*.5;
  if((step&1u)==0u){t=array<vec4<f32>,3>(t[i],middle,t[k]);}
  else{t=array<vec4<f32>,3>(middle,t[j],t[k]);}
 }
 return t;
}
@vertex fn vs_tram_projected(@builtin(vertex_index) vertex:u32,@builtin(instance_index) reference:u32)->Output{
 let pair=projection_pair(reference);let piece=projection_piece(pair.y);let source=projection_source(piece);
 let origin=projection_load(tram_projection_header.offsets.x+piece.x*12u).xz;
 let g=projection_ground(pair.x);let slopes=projection_slopes(g);
 let receiver_precision=max(max(projection_exponent(g[0].y),projection_exponent(g[1].y)),projection_exponent(g[2].y));
 var ground_primitive=false;
 for(var corner=0u;corner<3u;corner++){
  let height=g[0].y+dot(slopes,source[corner].xz+(origin-g[0].xz));
  ground_primitive=ground_primitive||projection_exponent(height)>receiver_precision;
 }
 var local=source[vertex].xz;var coordinate=source[vertex].w;
 var world=vec3(origin.x+local.x,g[0].y+dot(slopes,local+(origin-g[0].xz)),origin.y+local.y);
 // Steep extrapolation must not coarsen the actual receiver's height words.
 // Draw that original triangle instead, then clip to Source in the fragment.
 // Both primitives describe the same Source/receiver intersection.
 if(ground_primitive){
  let source_winding=projection_cross(source[1].xz-source[0].xz,source[2].xz-source[0].xz);
  let ground_winding=projection_cross(g[1].xz-g[0].xz,g[2].xz-g[0].xz);
  var corner=vertex;
  if(vertex>0u&&source_winding*ground_winding<0.){corner=3u-vertex;}
  world=g[corner];local=world.xz-origin;coordinate=projection_coordinate(local,source);
 }
 let first=projection_ground(projection_pair(piece.z).x);
 var out=tram_output(world,coordinate,1u);
 out.projection=vec3(pair.y,reference,u32(ground_primitive));
 out.projection_local=vec3(local.x,world.y-first[0].y,local.y);
 return out;
}
fn projection_contains(g:array<vec3<f32>,3>,origin:vec2<f32>,point:vec2<f32>)->bool{
 let u=g[1].xz-g[0].xz;let v=g[2].xz-g[0].xz;let p=point+(origin-g[0].xz);
 let orientation=sign(projection_cross(u,v));
 return projection_cross(u,p)*orientation>=0.&&projection_cross(v-u,p-u)*orientation>=0.&&projection_cross(-v,p-v)*orientation>=0.;
}
fn projection_visible(input:Output)->bool{
 let piece=projection_piece(input.projection.x);
 let origin=projection_load(tram_projection_header.offsets.x+piece.x*12u).xz;
 let point=input.projection_local.xz;
 if(input.projection.z!=0u){
  let source=projection_source(piece);
  let u=source[1].xz-source[0].xz;let v=source[2].xz-source[0].xz;let p=point-source[0].xz;
  let orientation=sign(projection_cross(u,v));
  if(projection_cross(u,p)*orientation<0.||projection_cross(v-u,p-u)*orientation<0.||projection_cross(-v,p-v)*orientation<0.){return false;}
 }
 let own=projection_ground(projection_pair(input.projection.y).x);
 if(!projection_contains(own,origin,point)){return false;}
 let first=projection_ground(projection_pair(piece.z).x);let base=first[0].y;
 var winner=0xffffffffu;var highest=-3.4e38;
 // References preserve original receiver order, including equal-height ties.
 for(var n=0u;n<piece.w;n++){
  let reference=piece.z+n;let g=projection_ground(projection_pair(reference).x);
  if(projection_contains(g,origin,point)){
   let height=(g[0].y-base)+dot(projection_slopes(g),point+(origin-g[0].xz));
   if(winner==0xffffffffu||height>highest+1e-8){highest=height;winner=reference;}
  }
 }
 return winner==input.projection.y;
}
@fragment fn fs_tram_projected_rail(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 // Evaluate derivative-dependent material work before the nonuniform discard.
 let colour=raster_material_rail(input,front);
 if(!projection_visible(input)){discard;}
 return colour;
}
@fragment fn fs_tram_projected_gravel(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let colour=raster_material_gravel(input,front);
 if(!projection_visible(input)){discard;}
 return colour;
}
