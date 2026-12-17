// Inactive source street facade surface2..4 math. Sampled inputs are explicit;
// the future resource path MUST guard source noise fetches by dirt/y/footprint.
// Never substitute Standard/F0 or attach this to unsupported surface families.
struct StoneFrame { cut:vec4<f32>, parameters:vec4<f32> }
fn stone_noise_uv(p:vec2<f32>)->vec2<f32>{let i=floor(p);let f=p-i;return (i-floor(i/256.)*256.+f*f*(f*(-2.)+vec2<f32>(3.))+vec2<f32>(.5))/256.;}
fn stone_fbm2(a:f32,b:f32)->f32{return (a*2.+b)/3.;}
fn stone_fade(width:f32,cell:f32)->f32{return 1.-smoothstep(cell*.2,cell*.7,width);}
// noise=(broad fbm2, streak vnoise, foot-edge fbm2, mottle vnoise), grain=vnoise.
fn stone_grime(c0:vec3<f32>,f:vec4<f32>,width:f32,noise:vec4<f32>,grain:f32,spill:f32)->vec3<f32>{
 let c=c0*(noise.x*.34+.76)*(1.-smoothstep(.55,.8,noise.y)*smoothstep(.35,.75,spill)*.3*stone_fade(width,.25))*mix(.66,1.,smoothstep(0.,1.4,f.y));
 let edge=noise.z*.55+.16;let splash=(1.-smoothstep(edge*.35,edge,f.y))*stone_fade(width,.5);
 let foot=mix(c,c*vec3<f32>(.74,.71,.66),splash*.75)*mix(.6,1.,smoothstep(0.,.14,f.y));let local=select(c,foot,f.y<.75);
 let mottle=(noise.w-.5)*.2*stone_fade(width,.12);let speckle=(grain-.5)*.09*stone_fade(width,.04);
 return select(local,local*(1.+mottle+speckle),width<.085);
}
fn stone_color(base:vec3<f32>,f:vec4<f32>,info:vec4<f32>,width:f32,wet:f32,dirt:f32,plaster_r:f32,noise:vec4<f32>,grain:f32,spill:f32)->vec4<f32>{
 let kind=floor(info.z+.5);let original=base*.79;let stone=mix(original,vec3<f32>(dot(original,vec3<f32>(.299,.587,.114))),select(.10,.30,kind==4.));
 let two=floor(fract(f.w)*2048.);let dressed=mix(stone,vec3<f32>(.67,.61,.50),(two-floor(two/2.)*2.)*.24);
 let wall=select(stone*select(1.,.76,kind==4.),dressed*1.10,kind==3.);
 let dirty=mix(wall,stone_grime(wall,f,width,noise,grain,spill),mix(.90,.40,smoothstep(.2,1.6,f.y)));let surface=select(wall,dirty,dirt>.5)*((plaster_r-.5)*.52+1.);
 let contact=select(1.,clamp(info.w*1.25+1.,.60,1.),kind==2.);
 return vec4<f32>(surface*(info.y*contact*mix(1.,.84,wet)),1.);
}
fn stone_normal(n:vec3<f32>,plaster_gb:vec2<f32>)->vec3<f32>{let slope=(plaster_gb-vec2<f32>(.5))*.41;let tangent=vec3<f32>(n.z,0.,-n.x);return normalize(n+tangent*slope.x+cross(tangent,n)*slope.y);}
fn stone_plaster_uv(f:vec4<f32>,info:vec4<f32>)->vec2<f32>{return (f.xy+vec2<f32>(.71,.83)*info.w)*.5;}
fn stone_sky_ao(sky:f32)->f32{return sky*.7+.3;}
fn stone_cut_mask(world:vec3<f32>,cut:vec4<f32>)->bool{return select(true,!(length(world.xz-cut.xz)<cut.w),world.y>cut.y);}
fn stone_emissive()->vec3<f32>{return vec3<f32>(0.);}
