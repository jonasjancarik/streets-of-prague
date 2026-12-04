// Source beacons.ts Police BARS, strobe rows and unchanged service LED/corona recipe.
struct PoliceBeacon{pose:u32,left:f32,right:f32,pad:u32};
@group(1) @binding(3) var<storage,read> police_beacons:array<PoliceBeacon>;
const POLICE_BARS:array<vec3<f32>,4>=array<vec3<f32>,4>(vec3(-.25,-.64,.163),vec3(-.25,-.42,.163),vec3(-.25,.42,.163),vec3(-.25,.64,.163));
struct PoliceLampOutput{@builtin(position)clip:vec4<f32>,@location(0)uv:vec2<f32>,@location(1)colour:vec3<f32>,@location(2)depth:f32,@location(3)@interpolate(flat)on:f32};
fn police_lamp(i:u32)->vec4<f32>{let bar=POLICE_BARS[i%4u];let pose=cars[police_beacons[i/4u].pose];return pose.model*vec4(bar.x,1.5+bar.z,-bar.y*.92,1.);}
fn police_lamp_output(i:u32,p:vec4<f32>,uv:vec2<f32>,halo:bool)->PoliceLampOutput{
 let bar=POLICE_BARS[i%4u];let pose=cars[police_beacons[i/4u].pose];let red=false;let core=select(vec3(1.1,2.8,8.),vec3(8.,1.3,.78),red);
 // #2176ff / #ff2331 converted from sRGB, matching Source Three.Color.
 let corona=select(vec3(.015208514,.181164244,1.),vec3(1.,.016807376,.030713444),red);
 var o:PoliceLampOutput;o.clip=camera.view_projection*p;o.depth=o.clip.w;o.uv=uv;o.colour=select(core,corona,halo);o.on=select(police_beacons[i/4u].right,police_beacons[i/4u].left,bar.y>0.);return o;
}
@vertex fn vs_police_led(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->PoliceLampOutput{
 let corners=array<vec3<f32>,8>(vec3(-1.,-1.,-1.),vec3(1.,-1.,-1.),vec3(1.,1.,-1.),vec3(-1.,1.,-1.),vec3(-1.,-1.,1.),vec3(1.,-1.,1.),vec3(1.,1.,1.),vec3(-1.,1.,1.));
 let indices=array<u32,36>(0u,2u,1u,0u,3u,2u,4u,5u,6u,4u,6u,7u,0u,1u,5u,0u,5u,4u,3u,7u,6u,3u,6u,2u,0u,4u,7u,0u,7u,3u,1u,2u,6u,1u,6u,5u);
 let bar=POLICE_BARS[i%4u];let scale=select(vec3(1.25,.41,.69),vec3(.09,.29,.45),bar.z< -1.);let offset=corners[indices[v]]*vec3(.13,.07,.15)*scale;
 let local=vec3(bar.x,1.5+bar.z,-bar.y*.92)+offset;return police_lamp_output(i,cars[police_beacons[i/4u].pose].model*vec4(local,1.),vec2(0.),false);
}
@fragment fn fs_police_led(i:PoliceLampOutput)->@location(0)vec4<f32>{if i.on<.5{discard;}return police_fog(vec4(i.colour,1.),i.depth);}
@vertex fn vs_police_halo(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->PoliceLampOutput{
 let corners=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(.5,-.5),vec2(.5,.5),vec2(-.5,-.5),vec2(.5,.5),vec2(-.5,.5));let q=corners[v];let bar=POLICE_BARS[i%4u];let size=select(1.05,.58,bar.z< -1.);
 // Normalised projection rows are exactly the shared camera's view right/up,
 // including overhead roll: no approximate world-up or extra camera owner.
 let m=camera.view_projection;let right=normalize(vec3(m[0][0],m[1][0],m[2][0]));let up=normalize(vec3(m[0][1],m[1][1],m[2][1]));let centre=police_lamp(i);let p=vec4(centre.xyz+(right*q.x+up*q.y)*size,1.);return police_lamp_output(i,p,q*2.,true);
}
@fragment fn fs_police_halo(i:PoliceLampOutput)->@location(0)vec4<f32>{
 if i.on<.5{discard;}let r=length(i.uv);if r>=1.{discard;}var a=0.;
 if r<.15{a=mix(.98,.87,r/.15);}else if r<.30{a=mix(.87,.49,(r-.15)/.15);}else if r<.54{a=mix(.49,.18,(r-.30)/.24);}else if r<.78{a=mix(.18,.045,(r-.54)/.24);}else{a=mix(.045,0.,(r-.78)/.22);}
 return police_fog(vec4(i.colour,a),i.depth);
}
