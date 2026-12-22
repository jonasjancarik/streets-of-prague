// Scanned substances every close street material can use: plaster, stone, wood and metal,
// each with its own brightness, relief and roughness at its real size. The layers are made
// by assets/wall-materials/pack.py and bound as wall_scans and wall_scan_sampler (repeating).
const LIME=0;const RENDER=1;const STUCCO=2;const SANDSTONE=3;const GRANITE=4;const PAINTED_WOOD=5;const OAK=6;const METAL=7;
// Metres across one tile (as scanned where the source says so), the relief layer each borrows, its size against its own, and its depth.
const SUBSTANCE=array<vec4<f32>,8>(
 vec4(2.1,10.,1.,.72),vec4(1.8,11.,1.,1.),vec4(2.,10.,.55,.34),vec4(1.,12.,1.,1.),
 vec4(.55,11.,.7,.42),vec4(.76,13.,1.,1.),vec4(1.5,13.,.3,.12),vec4(.8,11.,.35,.16));
// tone: brightness against the mean. slope: to the right and upwards. last: roughness, or for
// painted wood the paint that is left, or for metal the rust.
struct Scan {tone:f32,slope:vec2<f32>,last:f32};
// p is in metres on the surface, x to the right and y up; dx and dy its screen derivatives.
fn wall_scan(what:i32,p:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->Scan{
 let s=SUBSTANCE[what];let k=vec2(1.,-1.)/s.x;let r=k/s.z;
 let body=textureSampleGrad(wall_scans,wall_scan_sampler,p*k,what+2,dx*k,dy*k);
 let relief=textureSampleGrad(wall_scans,wall_scan_sampler,p*r,i32(s.y),dx*r,dy*r);
 return Scan(body.g*2.,(vec2(relief.g,relief.a)-vec2(.5))*2.*s.w,body.a);
}
// For broad walls: a second sample, turned and shifted, takes over in clouds a metre or two
// across, so that no tile can be counted. Where one sample rules, only one is read.
fn wall_scan_broad(what:i32,p:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,seed:f32)->Scan{
 let m=smoothstep(.44,.56,vnoise(p*.62+vec2(seed*.37,seed*.71)));let shift=vec2(fract(seed*.137),fract(seed*.311))*7.;
 var a=Scan(1.,vec2(0.),.8);var b=a;
 if(m<1.){a=wall_scan(what,p+shift,dx,dy);}
 if(m>0.){b=wall_scan(what,vec2(p.y,-p.x)+shift.yx+vec2(3.3,1.7),vec2(dx.y,-dx.x),vec2(dy.y,-dy.x));b.slope=vec2(-b.slope.y,b.slope.x);}
 return Scan(mix(a.tone,b.tone,m),mix(a.slope,b.slope,m),mix(a.last,b.last,m));
}
