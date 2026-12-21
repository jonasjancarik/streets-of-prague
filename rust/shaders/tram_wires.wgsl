// Source src/wires.ts materials. Wires: MeshBasicMaterial #202223, both sides,
// unlit (fogged). Poles and rosettes: MeshLambertMaterial GALVANISED with
// POLE_WEAR read from each vertex's wearH. The wear functions spliced in below
// are the existing webgpu/wear.ts POLE_WEAR port of the stop-sign poles.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
// wire/pole: linear rgb; control.z: wear.ts WEAR.value (0..1).
struct Material {wire:vec4<f32>,pole:vec4<f32>,control:vec4<f32>};
@group(1) @binding(0) var<uniform> material:Material;
fn wire_lambert(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>)->vec3<f32>{LAMBERT_BODY}
fn wire_fog(c:vec4<f32>,depth:f32)->vec4<f32>{FOG_BODY}
WEAR_FUNCTIONS
struct WireOut {@builtin(position) clip:vec4<f32>,@location(0) depth:f32};
@vertex fn vs_wire(@location(0) position:vec3<f32>)->WireOut{
 var out:WireOut;out.clip=camera.view_projection*vec4(position,1.);out.depth=out.clip.w;return out;
}
@fragment fn fs_wire(in:WireOut)->@location(0) vec4<f32>{return wire_fog(vec4(material.wire.rgb,1.),in.depth);}
struct PoleOut {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) world:vec3<f32>,@location(2) wear_h:f32,@location(3) depth:f32};
@vertex fn vs_pole(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) wear_h:f32)->PoleOut{
 // Tile geometry is already in world space (the tile group never moves).
 var out:PoleOut;out.clip=camera.view_projection*vec4(position,1.);out.normal=normal;out.world=position;out.wear_h=wear_h;out.depth=out.clip.w;return out;
}
@fragment fn fs_pole(in:PoleOut)->@location(0) vec4<f32>{
 // Negative wear heights identify the span lamp's painted shell, seam and diffuser.
 if in.wear_h < -.5 {
  let lens=in.wear_h < -2.5;
  let base=select(vec3(.24,.255,.26),vec3(.034,.038,.042),in.wear_h < -1.5);
  let normal=normalize(in.normal);
  let view=camera.eye.xyz-in.world;
  let near=1.-smoothstep(12.,32.,length(view));
  let cloudy=wear_noise((in.world.xz+in.world.y*vec2(.4,.8))*13.);
  let film=near*material.control.z*(cloudy-.5);
  let rim=1.-clamp(dot(normal,normalize(view)),0.,1.);
  let opal=vec3(.41,.405,.38)*(1.+film*.42)+vec3(.13,.15,.17)*rim*rim;
  let paint=select(base*(1.+film*.28),opal,lens);
  // The rolled edges receive less light from the recessed lamp than the centre.
  let transmission=(.42+.58*max(-normal.y,0.))*(1.+film*.13);
  let glow=select(vec3(0.),vec3(3.4,1.94,.57)*material.control.x*transmission,lens);
  return wire_fog(vec4(wire_lambert(paint,normal,in.world)+glow,1.),in.depth);
 }
 let c=pole_wear(material.pole.rgb,in.world,in.wear_h);
 return wire_fog(vec4(wire_lambert(c,normalize(in.normal),in.world),1.),in.depth);
}

// The sole rigid body's delta transforms exact Source rest vertices.
@vertex fn vs_pole_actor(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) wear_h:f32,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>)->PoleOut{
 let m=mat4x4(a,b,c,d);let w=(m*vec4(position,1.)).xyz;var out:PoleOut;out.clip=camera.view_projection*vec4(w,1.);out.normal=(m*vec4(normal,0.)).xyz;out.world=w;out.wear_h=wear_h;out.depth=out.clip.w;return out;
}

// Source christmasLights.ts. Per segment, six vertices make the 24 mm
// ribbon and 24 make the octahedron suspended under its starting point.
// No bulb at either wall. Both materials are unlit and receive normal fog.
struct GarlandOut {
 @builtin(position) clip:vec4<f32>,
 @location(0) depth:f32,
 @location(1) @interpolate(flat) colour:vec3<f32>,
};
@vertex fn vs_garland(@location(0) a:vec3<f32>, @location(1) b:vec3<f32>,
 @location(2) bulb:f32, @builtin(vertex_index) v:u32)->GarlandOut {
 var out:GarlandOut;
 var p=a;
 if v<6u {
   let d=b-a;
   let offset=vec3(d.z,0.,-d.x)*(0.012/max(length(d.xz),0.000001));
   let plus=v==0u || v==2u || v==3u;
   p=select(a,b,v==2u || v==3u || v==5u)+select(-offset,offset,plus);
   out.colour=vec3(0.012983032,0.012983032,0.011612245);
 } else {
   let x=vec3(1.,0.,0.);let y=vec3(0.,1.,0.);let z=vec3(0.,0.,1.);
   let oct=array<vec3<f32>,24>(y,z,x, z,-y,x, -y,-z,x, -z,y,x, y,-z,-x, -z,-y,-x, -y,z,-x, z,y,-x);
   p=a-y*0.09+oct[v-6u]*(0.045*bulb);
   out.colour=mix(vec3(0.68668531,0.59720179,0.45641102),vec3(2.4,1.54675124,0.60996503),material.control.x);
 }
 out.clip=camera.view_projection*vec4(p,1.);
 out.depth=out.clip.w;
 return out;
}
@fragment fn fs_garland(in:GarlandOut)->@location(0) vec4<f32>{
 return wire_fog(vec4(in.colour,1.),in.depth);
}
