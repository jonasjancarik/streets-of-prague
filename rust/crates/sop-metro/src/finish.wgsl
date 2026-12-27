// The station's picture onto the game's: the same film curve, and where the
// street and the station meet, whichever of them is nearer.
struct Seam {
 undo:mat4x4f,        // clip to world
 eye:vec4f,           // xyz, 1 = there is a city behind
 grade:vec4f,         // exposure, openings, fade to black, 1 = encode here
 edge:array<vec4f,32>, // up to four openings of up to eight corners, counter-clockwise from above; w = how many
 look:array<vec4f,3>, // the city's grade: shadows + saturation, lights + contrast, its share + glow
 sun:vec4f,           // way to the sun, how dark its shadows are on the paving
}
@group(0) @binding(0) var<uniform> seam:Seam;
// The sun over the street, and the holes in the pavement it falls through.
struct Sun {
 map:mat4x4f,            // from the station's metres to the city's picture of shadows
 control:vec4f,          // the filter's reach, 1 = there is such a picture, wet, snow
 count:vec4f,            // holes
 mouths:array<vec4f,8>,  // top step + length; way out, half width, height of the walls
}
@group(0) @binding(7) var<uniform> sun:Sun;
@group(0) @binding(8) var sun_depth:texture_depth_2d;
@group(0) @binding(9) var sun_sampler:sampler_comparison;
fn sun_seen(p:vec3f)->f32{
 if(sun.control.y<0.5){return 1.;}
 let q=sun.map*vec4f(p,1.);let uv=vec2f(q.x*0.5+0.5,0.5-q.y*0.5);let z=q.z-0.00015;
 if(any(uv<vec2f(0.))||any(uv>vec2f(1.))||z<0.||z>1.){return 1.;}
 let d=sun.control.x;
 return (textureSampleCompareLevel(sun_depth,sun_sampler,uv,z)+textureSampleCompareLevel(sun_depth,sun_sampler,uv+vec2f(-d,-d),z)+textureSampleCompareLevel(sun_depth,sun_sampler,uv+vec2f(d,-d),z)+textureSampleCompareLevel(sun_depth,sun_sampler,uv+vec2f(-d,d),z)+textureSampleCompareLevel(sun_depth,sun_sampler,uv+vec2f(d,d),z))*0.2;
}
@group(0) @binding(1) var picture:texture_2d<f32>;
@group(0) @binding(2) var depth:texture_depth_multisampled_2d;
@group(0) @binding(3) var city:CITY;
@group(0) @binding(4) var near_:texture_2d<f32>;
@group(0) @binding(5) var wide_:texture_2d<f32>;
@group(0) @binding(6) var smooth_:sampler;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
 return vec4f(f32(i&1u)*4.-1.,f32(i>>1u)*4.-1.,0.,1.);
}
fn curve(c:vec3f,exposure:f32)->vec3f{
 let x=max(c*exposure,vec3f(0.));
 let y=clamp((x*(x*2.51+0.15))/(x*(x*2.43+0.59)+0.14),vec3f(0.),vec3f(1.));
 let keep=0.9*(1.-smoothstep(0.5,1.,max(y.x,max(y.y,y.z)))*0.34);
 let base=clamp(mix(vec3f(dot(y,vec3f(0.2126,0.7152,0.0722))),y,keep),vec3f(0.),vec3f(1.));
 // The same look as over the street (rust/shaders/grade.wgsl).
 let bright=dot(base,vec3f(0.2126,0.7152,0.0722));
 let t=mix(vec3f(bright),base,seam.look[0].w)*mix(seam.look[0].xyz,seam.look[1].xyz,smoothstep(0.02,0.6,bright));
 return mix(base,clamp(mix(t,t*t*(t*(-2.)+vec3f(3.)),seam.look[1].w),vec3f(0.),vec3f(1.)),seam.look[2].x);
}
fn spill(at:vec2f)->vec3f{
 let uv=at/vec2f(textureDimensions(picture));
 let a=1.5/vec2f(textureDimensions(near_));let b=1./vec2f(textureDimensions(wide_));
 var n=vec3f(0.);var w=vec3f(0.);
 for(var i=0u;i<4u;i++){
  let o=vec2f(f32(i&1u)*2.-1.,f32(i>>1u)*2.-1.);
  n+=textureSampleLevel(near_,smooth_,uv+o*a,0.).rgb;w+=textureSampleLevel(wide_,smooth_,uv+o*b*0.6,0.).rgb;
 }
 return n*0.018+w*0.03;
}
fn encode(c:vec3f)->vec3f{return select(pow(c,vec3f(0.41666))*1.055-0.055,c*12.92,c<=vec3f(0.0031308));}
// Does a ray from a place meet a box?
fn meets(q:vec3f,r:vec3f,lo:vec3f,hi:vec3f)->f32{
 let i=1./select(r,vec3f(1e-5),abs(r)<vec3f(1e-5));
 let a=(lo-q)*i;let b=(hi-q)*i;let n=min(a,b);let f=max(a,b);
 return step(max(max(n.x,n.y),max(n.z,0.)),min(f.x,min(f.y,f.z)));
}
// The shadow of the walls about the stairs on the street, and the dark along their foot.
fn fallen(p:vec3f,at:vec2f)->f32{
 var dark=0.;
 for(var k=0u;k<u32(sun.count.x);k++){
  let a=sun.mouths[k*2u];let b=sun.mouths[k*2u+1u];
  let o=p-a.xyz;let q=vec3f(dot(o.xy,b.xy),dot(o.xy,vec2f(-b.y,b.x)),o.z);
  if(abs(q.z)>2.5||abs(q.y)>b.z+9.||q.x>9.||q.x< -a.w-9.){continue;}
  let t=0.42;let y=abs(q.y);
  let off=max(vec2f(max(q.x-0.35,-a.w-t-q.x),y-b.z-t),vec2f(0.));
  if(!(q.x>0.35&&y<b.z)){dark=max(dark,0.42*exp(-length(off)*4.5)*step(-0.4,q.z));}
  let d=seam.sun.xyz;
  if(d.z>0.05&&seam.sun.w>0.){
   var s=0.;
   let r=normalize(vec3f(dot(d.xy,b.xy),dot(d.xy,vec2f(-b.y,b.x)),d.z));
   for(var i=0u;i<4u;i++){
    let turn=(fract(52.9829189*fract(dot(floor(at),vec2f(0.06711056,0.00583715))))+f32(i))*1.5708;
    let g=normalize(r+vec3f(cos(turn),sin(turn),0.)*0.006);let w=q+vec3f(0.,0.,0.02);
    s+=max(meets(w,g,vec3f(-a.w-t,b.z,-1.),vec3f(0.35,b.z+t,b.w)),max(meets(w,g,vec3f(-a.w-t,-b.z-t,-1.),vec3f(0.35,-b.z,b.w)),meets(w,g,vec3f(-a.w-t,-b.z-t,-1.),vec3f(-a.w,b.z+t,b.w))));
   }
   if(s>0.){let k2=seam.sun.w*s*0.25*sun_seen(p+vec3f(0.,0.,0.15));dark=1.-(1.-dark)*(1.-k2);}
  }
 }
 return dark;
}
@fragment fn fs(@builtin(position) at:vec4f)->@location(0) vec4f{
 let ij=vec2i(at.xy);
 let s=textureLoad(picture,ij,0);
 var show=clamp(s.a,0.,1.);
 var rgb=s.rgb/max(show,1e-3);
 if(seam.look[2].y>0.5){rgb+=spill(at.xy);}
 if(seam.eye.w>0.5){
  let size=vec2f(textureDimensions(picture));
  let ndc=vec2f(at.x/size.x*2.-1.,1.-at.y/size.y*2.);
  let own=textureLoad(depth,ij,0);
  let there=textureLoad(city,vec2i(at.xy*vec2f(textureDimensions(city))/size),0);
  let q=seam.undo*vec4f(ndc,0.5,1.);
  let ray=q.xyz/q.w-seam.eye.xyz;
  var through=false;
  var beside=false;
  var below=true;
  let mine=seam.undo*vec4f(ndc,own,1.);
  let place=mine.xyz/mine.w;
  let w=seam.undo*vec4f(ndc,there,1.);
  let wall=length(w.xyz/w.w-seam.eye.xyz);
  for(var k=0u;k<u32(seam.grade.y);k++){
   let a=seam.edge[k*8u].xyz;let count=u32(seam.edge[k*8u].w);
   let n=normalize(cross(seam.edge[k*8u+1u].xyz-a,seam.edge[k*8u+2u].xyz-a));
   let t=dot(a-seam.eye.xyz,n)/dot(ray,n);
   let h=seam.eye.xyz+ray*t;
   // How far inside the hole the ray crosses the pavement, and where the thing itself stands.
   var hit=9.;var stand=9.;
   for(var i=0u;i<count;i++){
    let b=seam.edge[k*8u+i].xyz;let e=normalize(seam.edge[k*8u+(i+1u)%count].xyz-b);
    hit=min(hit,dot(cross(e,h-b),n));
    stand=min(stand,dot(cross(e,place-b),n));
   }
   // Unless the city stands in front of the hole.
   if(t>0.&&hit>-0.0005&&wall>t*length(ray)-0.35){through=true;}
   // Lamps, plans and paving stand farther off, but never under the street.
   if(stand>-0.42||stand>-5.&&dot(place-a,n)> -0.3-0.06*max(-stand,0.)){beside=true;}
   if(dot(seam.eye.xyz-a,n)>=0.){below=false;}
  }
  // From above: what is seen down the holes, and the parapets that stand about them.
  if(!below && !through && !(beside&&own<there)){
   show=0.;
   if(there<1.){
    // Only the city shows here: it takes the shadow of the walls.
    return vec4f(0.,0.,0.,fallen(w.xyz/w.w,at.xy)*(1.-seam.grade.z));
   }
  }
 }
 var c=curve(rgb,seam.grade.x)*(1.-seam.grade.z);
 if(seam.grade.w>0.5){c=encode(c);}
 return vec4f(c*show,show);
}
