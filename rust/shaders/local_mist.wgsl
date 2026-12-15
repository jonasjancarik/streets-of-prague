// Source localmist.ts + webgpu/localmist.ts; native stored-depth adaptation.
struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame {view:mat4x4<f32>,fog:vec4<f32>,shape:vec4<f32>,control:vec4<f32>,projection:vec4<f32>};
@group(1) @binding(0) var<uniform> f:Frame;
@group(1) @binding(1) var lattice:texture_3d<f32>;
@group(1) @binding(2) var lattice_sampler:sampler;
// DEPTH_DECL
struct Vertex { @location(0) position:vec3<f32>,@location(1) centre:vec3<f32>,@location(2) half:vec3<f32>,@location(3) slope:vec3<f32>,@location(4) water:f32 };
struct Out { @builtin(position) position:vec4<f32>,@location(0) world:vec3<f32>,@location(1) centre:vec3<f32>,@location(2) half:vec3<f32>,@location(3) slope:vec3<f32>,@location(4) water:f32 };
@vertex fn volume_vertex(v:Vertex)->Out{var o:Out;o.position=camera.view_projection*vec4(v.position,1.);o.world=v.position;o.centre=v.centre;o.half=v.half;o.slope=v.slope;o.water=v.water;return o;}
fn display_to_scene(d:vec3<f32>)->vec3<f32>{
 let s=min(select(pow((d+.055)/1.055,vec3(2.4)),d/12.92,d<=vec3(.04045)),vec3(.7));
 if f.fog.w<0.{return s/max(-f.fog.w,.001);}let l=dot(s,vec3(.2126,.7152,.0722));let y=clamp((s-l)/.9+l,vec3(0.),vec3(.999));let a=2.51-2.43*y;let b=.15-.59*y;return(-b+sqrt(b*b+4.*a*.14*y))/(2.*a)/max(f.fog.w,.001);
}
@fragment fn volume_fragment(i:Out)->@location(0) vec4<f32>{
 let origin=camera.eye.xyz-i.centre;let ray=normalize(i.world-camera.eye.xyz);
 let view_ray=-(f.view*vec4(ray,0.)).z;
 if(view_ray<=0.){return vec4(0.);}
 let inv=vec3(1.)/((step(vec3(0.),ray)*2.-1.)*max(abs(ray),vec3(.00001)));
 let a=(-i.half-origin)*inv;let b=(i.half-origin)*inv;let lo=min(a,b);let hi=max(a,b);
 let enter=max(max(lo.x,max(lo.y,lo.z)),f.control.z/view_ray);
 let depth=textureLoad(opaque_depth,vec2<i32>(i.position.xy),0);
 // Actual perspective_rh zero-to-one projection, original near/far preserved.
 let distance=f.projection.y/(depth+f.projection.x)/view_ray;
 let leave=min(min(hi.x,min(hi.y,hi.z)),distance);
 if(leave<=enter){return vec4(0.);}
 let stride=(leave-enter)/f.control.y;var optical=0.;let drift=f.control.w*f.shape.w*vec3(1.,0.,.4);
 for(var j=0u;j<16u;j++){if(f32(j)>=f.control.y){break;}
  let p=camera.eye.xyz+ray*(enter+(f32(j)+.5)*stride);let local=p-i.centre;
  let h=(local.y-local.x*i.slope.x-local.z*i.slope.y)/i.slope.z;
  let q=(p-drift)*f.shape.z/32.;
  let n=textureSampleLevel(lattice,lattice_sampler,q,0.).r*.7+textureSampleLevel(lattice,lattice_sampler,q*2.03+vec3(.17,.31,.53),0.).r*.3;
  let edge=smoothstep(0.,f.shape.y,1.-abs(local.x)/i.half.x)*smoothstep(0.,f.shape.y,1.-abs(local.z)/i.half.z)*smoothstep(-1.,-.7,h)*(1.-smoothstep(-.2,1.,h));
  optical+=smoothstep(.3,.7,n)*edge*stride;
 }
 if optical==0. {return vec4(0.);}
 let mid=camera.eye.xyz+ray*((enter+leave)*.5);
 let colour=display_to_scene(f.fog.rgb+(1.-exp(source_lamp_particle(mid)*(-.5)))*.6);
 return vec4(colour,1.-exp(-optical*f.shape.x*f.control.x*(1.+i.water*2.)));
}
