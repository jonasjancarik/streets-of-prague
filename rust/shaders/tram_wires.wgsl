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
 let c=pole_wear(material.pole.rgb,in.world,in.wear_h);
 return wire_fog(vec4(wire_lambert(c,normalize(in.normal),in.world),1.),in.depth);
}

// The sole rigid body's delta transforms exact Source rest vertices.
@vertex fn vs_pole_actor(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) wear_h:f32,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>)->PoleOut{
 let m=mat4x4(a,b,c,d);let w=(m*vec4(position,1.)).xyz;var out:PoleOut;out.clip=camera.view_projection*vec4(w,1.);out.normal=(m*vec4(normal,0.)).xyz;out.world=w;out.wear_h=wear_h;out.depth=out.clip.w;return out;
}
